//! Commands about the saved conversations, and what saves an answer while a
//! model writes it.

use std::sync::{Arc, mpsc};

use dbee_ai::{ChatEnd, ChatEvent, ChatMessage};
use dbee_core::{ChangeState, ChartTheme, Error, PageRequest, Result, Usage};
use dbee_storage::{
    AnswerEnd, AnswerPart, Change, ConnectionId, Conversation, Message, MessageContent, Store,
};
use tauri::{State, async_runtime::JoinHandle};

use crate::{
    commands::{blocking, with_store},
    state::AppState,
};

#[tauri::command]
pub(crate) async fn list_conversations(
    state: State<'_, AppState>,
    connection: Option<ConnectionId>,
    search: String,
    page: PageRequest,
) -> Result<Vec<Conversation>> {
    with_store(&state, move |store| {
        store.conversations(connection.as_ref(), &search, page)
    })
    .await
}

/// The messages of a conversation, newest first.
#[tauri::command]
pub(crate) async fn list_messages(
    state: State<'_, AppState>,
    conversation: i64,
    page: PageRequest,
) -> Result<Vec<Message>> {
    with_store(&state, move |store| store.messages(conversation, page)).await
}

#[tauri::command]
pub(crate) async fn rename_conversation(
    state: State<'_, AppState>,
    conversation: i64,
    title: String,
) -> Result<()> {
    with_store(&state, move |store| {
        store.rename_conversation(conversation, &title)
    })
    .await
}

/// Changes the look of a chart of a saved answer.
#[tauri::command]
pub(crate) async fn set_chart_theme(
    state: State<'_, AppState>,
    answer: i64,
    part: usize,
    theme: ChartTheme,
) -> Result<()> {
    with_store(&state, move |store| {
        store.set_chart_theme(answer, part, theme)
    })
    .await
}

#[tauri::command]
pub(crate) async fn delete_conversation(
    state: State<'_, AppState>,
    conversation: i64,
) -> Result<()> {
    with_store(&state, move |store| store.delete_conversation(conversation)).await
}

/// Deletes the conversations of a connection, or all of them without one.
#[tauri::command]
pub(crate) async fn clear_conversations(
    state: State<'_, AppState>,
    connection: Option<ConnectionId>,
) -> Result<()> {
    with_store(&state, move |store| {
        store.clear_conversations(connection.as_ref())
    })
    .await
}

/// What a model is told of `messages`, which come newest first and end with
/// the `answer` that it is about to write. `question` is the last message as the
/// user wrote it, since the saved one can be redacted. Without `analysis` the
/// answers written in that mode are withheld, with their statements, because
/// they can repeat what the model read.
pub(crate) fn told(
    messages: Vec<Message>,
    answer: i64,
    question: Option<String>,
    analysis: bool,
) -> Vec<ChatMessage> {
    let mut told: Vec<_> = messages
        .into_iter()
        .filter(|message| message.id < answer)
        .map(|message| match message.content {
            MessageContent::Assistant { .. } if message.analysis && !analysis => {
                ChatMessage::Withheld
            }
            MessageContent::User { text } => ChatMessage::User { text },
            MessageContent::Assistant { parts, .. } => {
                let (mut texts, mut queries, mut changes) = (Vec::new(), Vec::new(), Vec::new());
                for part in parts {
                    match part {
                        AnswerPart::Text { text } => texts.push(text),
                        AnswerPart::Query {
                            sql, worked: true, ..
                        } => queries.push(sql),
                        AnswerPart::Query { worked: false, .. } => {}
                        AnswerPart::Change { change } => {
                            changes.push((change.proposal.sql, change.state));
                        }
                    }
                }
                ChatMessage::Assistant {
                    text: texts.join("\n\n"),
                    queries,
                    changes,
                }
            }
        })
        .collect();
    told.reverse();
    if let (Some(question), Some(ChatMessage::User { text })) = (question, told.last_mut()) {
        *text = question;
    }
    told
}

/// Saves an answer as it advances, away from the thread that receives it.
pub(crate) struct Recorder {
    store: Arc<Store>,
    answer: i64,
    parts: Vec<AnswerPart>,
    // Where each query is among the parts.
    queries: Vec<usize>,
    usage: Usage,
    pending: mpsc::Sender<(Vec<AnswerPart>, Usage)>,
    writer: JoinHandle<()>,
}

impl Recorder {
    pub(crate) fn new(store: Arc<Store>, answer: i64) -> Self {
        let (pending, received) = mpsc::channel::<(Vec<AnswerPart>, Usage)>();
        let target = store.clone();
        let writer = tauri::async_runtime::spawn_blocking(move || {
            for (parts, usage) in received {
                // The last save tells whether the answer can be written.
                let _ = target.save_answer(answer, &parts, None, usage);
            }
        });
        Self {
            store,
            answer,
            parts: Vec::new(),
            queries: Vec::new(),
            usage: Usage::NONE,
            pending,
            writer,
        }
    }

    /// Adds what happened. Only the text and the statements are kept, with
    /// whether the model read their rows.
    pub(crate) fn add(&mut self, event: &ChatEvent) {
        match event {
            ChatEvent::Text(more) => {
                if let Some(AnswerPart::Text { text }) = self.parts.last_mut() {
                    text.push_str(more);
                } else if !more.trim().is_empty() {
                    self.parts.push(AnswerPart::Text { text: more.clone() });
                }
                // Too often to save it each time.
                return;
            }
            ChatEvent::Schema(_) | ChatEvent::Waiting(_) => {}
            ChatEvent::Query { sql, .. } => {
                self.queries.push(self.parts.len());
                self.parts.push(AnswerPart::Query {
                    sql: sql.clone(),
                    worked: false,
                    view: None,
                    sent: false,
                });
            }
            ChatEvent::Result { query, .. } => {
                let part = self.queries.get(*query).copied();
                if let Some(AnswerPart::Query { worked, .. }) =
                    part.and_then(|part| self.parts.get_mut(part))
                {
                    *worked = true;
                }
            }
            ChatEvent::Reviewed {
                query,
                sent: decided,
            } => {
                let part = self.queries.get(*query).copied();
                if let Some(AnswerPart::Query { sent, .. }) =
                    part.and_then(|part| self.parts.get_mut(part))
                {
                    *sent = *decided;
                }
            }
            ChatEvent::View {
                query,
                view: chosen,
            } => {
                let part = self.queries.get(*query).copied();
                if let Some(AnswerPart::Query { view, .. }) =
                    part.and_then(|part| self.parts.get_mut(part))
                {
                    *view = Some(chosen.clone());
                }
            }
            ChatEvent::Change { number, proposal } => self.parts.push(AnswerPart::Change {
                change: Change {
                    number: *number,
                    proposal: proposal.clone(),
                    state: ChangeState::Pending,
                    rows: None,
                },
            }),
            ChatEvent::Failed { .. } => {}
            ChatEvent::Usage(usage) => self.usage = *usage,
        }
        // It only fails if the writer ended, and then the last save tells why.
        let _ = self.pending.send((self.parts.clone(), self.usage));
    }

    /// Saves the whole answer with how it ended.
    pub(crate) async fn finish(self, outcome: &Result<ChatEnd>) -> Result<()> {
        let end = match outcome {
            Ok(ChatEnd::Finished) => AnswerEnd::Finished,
            Ok(ChatEnd::Length) => AnswerEnd::Length,
            Ok(ChatEnd::Refused) => AnswerEnd::Refused,
            Ok(ChatEnd::Steps) => AnswerEnd::Steps,
            Err(Error::Cancelled) => AnswerEnd::Cancelled,
            Err(_) => AnswerEnd::Failed,
        };
        let Self {
            store,
            answer,
            parts,
            usage,
            pending,
            writer,
            ..
        } = self;
        // So that nothing older is written afterwards.
        drop(pending);
        let _ = writer.await;
        blocking(move || store.save_answer(answer, &parts, Some(end), usage)).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dbee_ai::{ChatEvent, ChatMessage};
    use dbee_core::{AiProvider, Error, PageRequest, ResultPage, ResultView, Usage, Value};
    use dbee_storage::{
        AiChoice, AnswerEnd, AnswerPart, ConnectionId, MessageContent, NewQuestion, Store,
    };

    use super::{Recorder, told};

    #[tokio::test]
    async fn an_answer_is_saved_without_what_its_queries_returned() {
        let path = std::env::temp_dir().join(format!("dbee-answer-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Arc::new(Store::open(&path).unwrap());
        let connection = ConnectionId("1".into());
        let choice = AiChoice {
            provider: AiProvider::Openai,
            model: "m".into(),
        };
        let ask = |conversation, text| {
            let question = NewQuestion {
                connection: &connection,
                conversation,
                text: Some(text),
                choice: &choice,
                analysis: true,
            };
            store.begin_answer(question).unwrap()
        };
        let (conversation, answer) = ask(None, "Who?");
        let mut recorder = Recorder::new(store.clone(), answer);
        let query = |query, sql: &str| ChatEvent::Query {
            query,
            sql: sql.into(),
        };
        let view = ResultView::Table {
            title: Some("Names".into()),
            columns: Vec::new(),
        };
        for event in [
            ChatEvent::Schema(Vec::new()),
            ChatEvent::Text("Let me".into()),
            ChatEvent::Text(" look.".into()),
            query(0, "SELECT bad"),
            ChatEvent::Failed {
                query: 0,
                error: Error::Query {
                    message: "invalid input: secret".into(),
                    code: None,
                },
            },
            query(1, "SELECT name"),
            ChatEvent::Result {
                query: 1,
                page: ResultPage {
                    rows: vec![vec![Value::Text("secret".into())]],
                    ..ResultPage::default()
                },
            },
            ChatEvent::Reviewed {
                query: 1,
                sent: true,
            },
            ChatEvent::View {
                query: 1,
                view: view.clone(),
            },
            ChatEvent::Text("\n\n".into()),
            ChatEvent::Text("They are".into()),
            ChatEvent::Usage(Usage::UNKNOWN),
        ] {
            recorder.add(&event);
        }
        recorder.finish(&Err(Error::Cancelled)).await.unwrap();

        let page = PageRequest::default();
        let saved = store.messages(conversation.id, page).unwrap();
        let text = |text: &str| AnswerPart::Text { text: text.into() };
        let part = |sql: &str, worked, view| AnswerPart::Query {
            sql: sql.into(),
            worked,
            view,
            sent: worked,
        };
        // It was cancelled before the provider reported any.
        assert_eq!(saved[0].usage, Some(Usage::UNKNOWN));
        assert_eq!(
            saved[0].content,
            MessageContent::Assistant {
                parts: vec![
                    text("Let me look."),
                    part("SELECT bad", false, None),
                    part("SELECT name", true, Some(view)),
                    text("They are"),
                ],
                end: Some(AnswerEnd::Cancelled),
            }
        );

        let (_, next) = ask(Some(conversation.id), "And?");
        let messages = store.messages(conversation.id, page).unwrap();
        let user = |text: &str| ChatMessage::User { text: text.into() };
        // The model could have written what it read.
        assert_eq!(
            told(messages.clone(), next, None, false),
            [user("Who?"), ChatMessage::Withheld, user("And?")]
        );
        assert_eq!(
            told(messages, next, Some("And then?".into()), true),
            [
                user("Who?"),
                ChatMessage::Assistant {
                    text: "Let me look.\n\nThey are".into(),
                    queries: vec!["SELECT name".into()],
                    changes: Vec::new(),
                },
                user("And then?"),
            ]
        );

        drop(store);
        let written = std::fs::read(&path).unwrap();
        let holds = |text: &str| written.windows(text.len()).any(|w| w == text.as_bytes());
        assert!(holds("SELECT name"));
        assert!(!holds("secret"));
        std::fs::remove_file(path).unwrap();
    }
}
