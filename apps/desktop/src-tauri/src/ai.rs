//! Commands about the AI providers. Keys go in and never come out.

use std::time::{Duration, Instant};

use dbee_ai::{AiModel, Analysis, ChatEnd, ChatEvent, Client, MAX_MESSAGES, Question, SharedRows};
use dbee_core::{
    AiProvider, ChangeState, Error, ExecutionContext, PageRequest, Result, ResultView, TableRef,
    Usage,
};
use dbee_storage::{AiChoice, Change, Conversation, NewQuestion, SecretString, Store};
use serde::Serialize;
use tauri::{State, ipc::Channel};
use ts_rs::TS;

use crate::{
    analysis::Reviewer,
    commands::{blocking, with_store},
    conversations::{Recorder, told},
    descriptions,
    sql::{ResultEvent, events, milliseconds, undelivered},
    state::AppState,
};

const TIMEOUT: Duration = Duration::from_secs(20);

// Models that reason take minutes, and an answer can run several queries.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// What the user has configured.
#[derive(Serialize, TS)]
pub(crate) struct AiSettings {
    /// Providers with a saved key.
    configured: Vec<AiProvider>,
    /// The model in use.
    choice: Option<AiChoice>,
}

#[tauri::command]
pub(crate) async fn ai_settings(state: State<'_, AppState>) -> Result<AiSettings> {
    let choice = with_store(&state, Store::ai_choice).await?;
    // Without a credential store no key can be saved.
    let Ok(credentials) = state.credentials() else {
        return Ok(AiSettings {
            configured: Vec::new(),
            choice,
        });
    };
    let configured = blocking(move || {
        let mut found = Vec::new();
        for provider in AiProvider::ALL {
            if credentials.ai_key(provider)?.is_some() {
                found.push(provider);
            }
        }
        Ok(found)
    })
    .await?;
    Ok(AiSettings { configured, choice })
}

/// Saves the key only if the provider accepts it, and returns its models.
#[tauri::command]
pub(crate) async fn save_ai_key(
    state: State<'_, AppState>,
    operation: String,
    provider: AiProvider,
    key: String,
) -> Result<Vec<AiModel>> {
    let key = SecretString::from(key.trim());
    // Before asking the provider, so a key that cannot be saved is not sent.
    let credentials = state.credentials()?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let client = Client::new()?;
    let models = client.models(provider, &key, &running.context).await?;
    blocking(move || credentials.set_ai_key(provider, &key)).await?;
    Ok(models)
}

/// Removes the key and, if it was in use, the choice of its model.
#[tauri::command]
pub(crate) async fn delete_ai_key(state: State<'_, AppState>, provider: AiProvider) -> Result<()> {
    let credentials = state.credentials()?;
    blocking(move || credentials.delete_ai_key(provider)).await?;
    with_store(&state, move |store| match store.ai_choice()? {
        Some(choice) if choice.provider == provider => store.set_ai_choice(None),
        _ => Ok(()),
    })
    .await
}

/// The models of a provider, which also tests its saved key.
#[tauri::command]
pub(crate) async fn list_ai_models(
    state: State<'_, AppState>,
    operation: String,
    provider: AiProvider,
) -> Result<Vec<AiModel>> {
    let key = saved_key(&state, provider).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let client = Client::new()?;
    client.models(provider, &key, &running.context).await
}

#[tauri::command]
pub(crate) async fn choose_ai_model(state: State<'_, AppState>, choice: AiChoice) -> Result<()> {
    with_store(&state, move |store| store.set_ai_choice(Some(&choice))).await
}

async fn saved_key(state: &AppState, provider: AiProvider) -> Result<SecretString> {
    let credentials = state.credentials()?;
    blocking(move || credentials.ai_key(provider))
        .await?
        .ok_or_else(|| Error::InvalidInput {
            message: "the provider has no API key".into(),
        })
}

/// What happens while a model answers. `Done` is always the last one.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum AiEvent {
    /// The question was saved in this conversation, which may be a new one,
    /// and the answer will be the message `answer`.
    Started {
        conversation: Conversation,
        answer: i64,
    },
    /// More text of the answer.
    Text {
        text: String,
    },
    /// It reads the structure of these tables, or the list of all of them if
    /// there is none.
    Schema {
        tables: Vec<TableRef>,
    },
    /// The provider reached a limit that passes soon, so the answer goes on
    /// after these seconds.
    Waiting {
        seconds: u32,
    },
    /// A query starts. The others refer to its position.
    Query {
        query: usize,
        sql: String,
    },
    /// A piece of the first page of a query, for the user.
    Result {
        query: usize,
        result: ResultEvent,
    },
    /// The answer waits until `decide_rows` tells whether the model can read
    /// these rows, which are exactly what it would receive.
    Review {
        query: usize,
        rows: SharedRows,
    },
    /// Whether the rows of a query are sent to the model.
    Reviewed {
        query: usize,
        sent: bool,
    },
    /// How to show the rows of a query, in place of any earlier choice.
    View {
        query: usize,
        view: ResultView,
    },
    /// The model proposed a change, which waits for the user.
    Change {
        change: Change,
    },
    /// A query failed, and the model can try another one.
    Failed {
        query: usize,
        error: Error,
    },
    /// The tokens of the answer until now, and of its whole conversation.
    Usage {
        usage: Usage,
        total: Usage,
    },
    Done {
        end: ChatEnd,
    },
}

/// Answers `text` about the database of `session` with the chosen model, and
/// saves both. Without `conversation` it starts one, and without `text` it
/// answers the last message again. It can only read, in a session of its own:
/// the changes it proposes wait for `apply_change`.
#[tauri::command]
pub(crate) async fn ask_ai(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    conversation: Option<i64>,
    text: Option<String>,
    on_event: Channel<AiEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(
        &operation,
        ExecutionContext::with_timeout(Some(ANSWER_TIMEOUT)),
    );
    let choice =
        with_store(&state, Store::ai_choice)
            .await?
            .ok_or_else(|| Error::InvalidInput {
                message: "no model was chosen".into(),
            })?;
    let key = saved_key(&state, choice.provider).await?;
    // Before reading the mode. See `Permissions::begin`.
    let answering = state.analysis.begin(
        &operation,
        &session.connection,
        &running.context.cancellation,
    );
    let opening = ExecutionContext {
        cancellation: running.context.cancellation.clone(),
        ..ExecutionContext::default()
    };
    let descriptions = descriptions::stored(&state, &session).await?;
    let reader = session.reader(&state, &opening).await?;
    let sql = reader.sql()?;
    // Once nothing else can fail before asking, so that no question is left
    // without an answer.
    let client = Client::new()?;
    let connection = session.connection.clone();
    let (choice, conversation, answer, messages, analysis) = with_store(&state, move |store| {
        let saved = store.connection(&connection)?;
        let analysis = saved.is_some_and(|saved| saved.analysis == Some(choice.provider));
        let (conversation, answer) = store.begin_answer(NewQuestion {
            connection: &connection,
            conversation,
            text: text.as_deref(),
            choice: &choice,
            analysis,
        })?;
        // One more for the answer, which is still empty.
        let page = PageRequest::new(0, MAX_MESSAGES as u32 + 1);
        let messages = store.messages(conversation.id, page)?;
        let messages = told(messages, answer, text, analysis);
        Ok((choice, conversation, answer, messages, analysis))
    })
    .await?;
    let send = |event| on_event.send(event).map_err(|error| undelivered(&error));
    let reviewer = Reviewer {
        answering: &answering,
        conversation: conversation.id,
        provider: choice.provider,
        send,
    };
    let question = Question {
        provider: choice.provider,
        model: &choice.model,
        key: &key,
        driver: sql,
        writable: !session.settings.read_only,
        analysis: analysis.then_some(&reviewer as &dyn Analysis),
        descriptions: &descriptions,
        messages: &messages,
        query_timeout: session.settings.query_context().timeout,
    };
    let mut recorder = Recorder::new(state.store.clone(), answer);
    let mut started = Instant::now();
    let before = conversation.usage;
    let mut on_event = |event| {
        recorder.add(&event);
        match event {
            ChatEvent::Text(text) => send(AiEvent::Text { text }),
            ChatEvent::Schema(tables) => send(AiEvent::Schema { tables }),
            ChatEvent::Waiting(seconds) => send(AiEvent::Waiting {
                seconds: u32::try_from(seconds).unwrap_or(u32::MAX),
            }),
            ChatEvent::Query { query, sql } => {
                started = Instant::now();
                send(AiEvent::Query { query, sql })
            }
            ChatEvent::Result { query, page } => events(page, milliseconds(started.elapsed()))
                .try_for_each(|result| send(AiEvent::Result { query, result })),
            ChatEvent::Reviewed { query, sent } => send(AiEvent::Reviewed { query, sent }),
            ChatEvent::View { query, view } => send(AiEvent::View { query, view }),
            ChatEvent::Change { number, proposal } => send(AiEvent::Change {
                change: Change {
                    number,
                    proposal,
                    state: ChangeState::Pending,
                    rows: None,
                },
            }),
            ChatEvent::Failed { query, error } => send(AiEvent::Failed { query, error }),
            ChatEvent::Usage(usage) => send(AiEvent::Usage {
                usage,
                total: before.plus(usage),
            }),
        }
    };
    let outcome = match send(AiEvent::Started {
        conversation,
        answer,
    }) {
        Ok(()) => {
            client
                .answer(&question, &running.context, &mut on_event)
                .await
        }
        Err(error) => Err(error),
    };
    let saved = recorder.finish(&outcome).await;
    session.check_reader(&reader, &outcome).await;
    let end = outcome?;
    saved?;
    send(AiEvent::Done { end })
}
