//! Conversations with AI models, each about one connection.
//!
//! The text and the queries are saved, never the rows of a query nor the error
//! of a failed one, which can quote a value.

use dbee_core::{
    AiProvider, ChangeState, ChartTheme, Error, PageRequest, Proposal, Result, ResultView, Usage,
};
use rusqlite::{Connection as Database, OptionalExtension, Row, params, types::Type};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    AiChoice, ConnectionId, Store,
    changes::{add_change, refresh},
    redact::{redact, redact_blocks},
    store::{now, storage_error},
};

// A name is typed, so a longer one is refused rather than cut.
const MAX_TITLE: usize = 200;
// The first message names the conversation, and only its start is shown.
const MAX_FIRST_TITLE: usize = 80;
const MAX_TEXT: usize = 100_000;

const COLUMNS: &str = "id, connection_id, title, provider, model, created_at, updated_at";

/// A saved conversation, without its messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    /// Identifier.
    pub id: i64,
    /// The connection it is about.
    pub connection: ConnectionId,
    /// Its name: the start of the first message until the user changes it.
    pub title: String,
    /// The model that answered last.
    pub choice: AiChoice,
    /// When it started, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// When its last message was written, in milliseconds since the Unix epoch.
    pub updated_at: i64,
    /// The tokens of all its answers, also of the ones that were replaced.
    pub usage: Usage,
}

/// A piece of an answer, in the order the model wrote them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AnswerPart {
    /// Markdown.
    Text {
        /// The text.
        text: String,
    },
    /// A query that ran. Its rows are not saved.
    Query {
        /// The statement, redacted if it carried credentials.
        sql: String,
        /// Whether the database accepted it.
        worked: bool,
        /// How its rows are shown, or `None` for a plain table.
        #[serde(default)]
        view: Option<ResultView>,
        /// Whether the model received its rows, which are not saved.
        #[serde(default)]
        sent: bool,
    },
    /// A change that the model proposed.
    Change {
        /// The change and where it stands.
        change: Change,
    },
}

/// A proposed change of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Its position among the changes of the answer.
    pub number: u32,
    /// The statement and what to warn about.
    pub proposal: Proposal,
    /// Where it stands.
    pub state: ChangeState,
    /// Rows it affected once applied, if the database tells.
    pub rows: Option<u64>,
}

/// How a saved answer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AnswerEnd {
    /// The model said everything.
    Finished,
    /// It was cut because it is too long.
    Length,
    /// The model or its provider refused to answer.
    Refused,
    /// The model used its tools too many times.
    Steps,
    /// The user stopped it.
    Cancelled,
    /// Something failed.
    Failed,
}

/// Who wrote a message, and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "role", rename_all = "camelCase")]
pub enum MessageContent {
    /// What the user wrote.
    User {
        /// The message.
        text: String,
    },
    /// What the model answered.
    Assistant {
        /// The answer.
        parts: Vec<AnswerPart>,
        /// How it ended. `None` while it is written, or if dbee closed then.
        end: Option<AnswerEnd>,
    },
}

/// A saved message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// Identifier, increasing with time.
    pub id: i64,
    /// Who wrote it, and what.
    pub content: MessageContent,
    /// When it was written, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// Whether it was written in analysis mode, so that it can repeat values
    /// of the database.
    pub analysis: bool,
    /// The tokens of an answer. `None` if it asked for nothing, or was written
    /// before dbee counted them.
    pub usage: Option<Usage>,
}

/// What starts an answer.
#[derive(Debug, Clone, Copy)]
pub struct NewQuestion<'a> {
    /// The connection it is about.
    pub connection: &'a ConnectionId,
    /// The conversation that goes on, or `None` to start one.
    pub conversation: Option<i64>,
    /// The message of the user, or `None` to answer the last one again.
    pub text: Option<&'a str>,
    /// The model that will answer.
    pub choice: &'a AiChoice,
    /// Whether it is answered in analysis mode.
    pub analysis: bool,
}

impl Store {
    /// Saves a question and an empty answer to it, and returns its conversation
    /// and the identifier of the answer. Answering again replaces the last one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the message is blank or too long, the
    /// connection has no such conversation, or there is nothing to answer again,
    /// and [`Error::Storage`] if it cannot be written.
    pub fn begin_answer(&self, question: NewQuestion<'_>) -> Result<(Conversation, i64)> {
        let NewQuestion {
            connection, choice, ..
        } = question;
        let text = question.text.map(|text| {
            if text.trim().is_empty() {
                return Err(invalid("the message is empty"));
            }
            if text.chars().count() > MAX_TEXT {
                return Err(invalid("the message is too long"));
            }
            Ok(redact_blocks(text))
        });
        let text = text.transpose()?;
        let now = now();
        let provider = serde_json::to_string(&choice.provider).map_err(storage_error)?;
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        let conversation = match (question.conversation, &text) {
            (Some(id), _) => {
                let changed = transaction
                    .execute(
                        "UPDATE conversations SET provider = ?3, model = ?4, updated_at = ?5
                         WHERE id = ?1 AND connection_id = ?2",
                        params![id, connection.0, provider, choice.model, now],
                    )
                    .map_err(storage_error)?;
                if changed == 0 {
                    return Err(missing());
                }
                id
            }
            (None, Some(text)) => {
                let title = first_title(text);
                transaction
                    .execute(
                        "INSERT INTO conversations
                         (connection_id, title, lower_title, provider, model, created_at,
                          updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                        params![
                            connection.0,
                            title,
                            title.to_lowercase(),
                            provider,
                            choice.model,
                            now
                        ],
                    )
                    .map_err(storage_error)?;
                transaction.last_insert_rowid()
            }
            (None, None) => return Err(invalid("there is nothing to answer again")),
        };
        let insert = |text: Option<&str>| {
            transaction
                .execute(
                    "INSERT INTO messages (conversation_id, question, parts, created_at, analysis)
                     VALUES (?1, ?2, '[]', ?3, ?4)",
                    params![conversation, text, now, text.is_none() && question.analysis],
                )
                .map_err(storage_error)
        };
        match &text {
            Some(text) => {
                insert(Some(text))?;
            }
            None => {
                transaction
                    .execute(
                        "DELETE FROM messages WHERE question IS NULL AND id =
                         (SELECT max(id) FROM messages WHERE conversation_id = ?1)",
                        [conversation],
                    )
                    .map_err(storage_error)?;
            }
        }
        insert(None)?;
        let answer = transaction.last_insert_rowid();
        transaction
            .execute(
                "INSERT INTO answer_usage (message_id, conversation_id, input, output, complete)
                 VALUES (?1, ?2, 0, 0, TRUE)",
                [answer, conversation],
            )
            .map_err(storage_error)?;
        let found = conversation_of(&transaction, conversation)?.ok_or_else(missing)?;
        transaction.commit().map_err(storage_error)?;
        Ok((found, answer))
    }

    /// Replaces what is saved of an answer. `end` is `None` while the model
    /// writes. If the answer was deleted meanwhile, only its `usage` is saved, as
    /// long as the conversation is there. A change that was already saved keeps
    /// its state, whatever `parts` says.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if it cannot be written.
    pub fn save_answer(
        &self,
        answer: i64,
        parts: &[AnswerPart],
        end: Option<AnswerEnd>,
        usage: Usage,
    ) -> Result<()> {
        let parts: Vec<_> = parts
            .iter()
            .map(|part| match part {
                AnswerPart::Text { text } => AnswerPart::Text {
                    text: redact_blocks(text),
                },
                AnswerPart::Query {
                    sql,
                    worked,
                    view,
                    sent,
                } => AnswerPart::Query {
                    sql: redact(sql),
                    worked: *worked,
                    view: view.clone(),
                    sent: *sent,
                },
                // A proposal carries no credentials.
                AnswerPart::Change { .. } => part.clone(),
            })
            .collect();
        let written = serde_json::to_string(&parts).map_err(storage_error)?;
        let end = end.map(|end| serde_json::to_string(&end)).transpose();
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        let changed = transaction
            .execute(
                "UPDATE messages SET parts = ?2, ended = ?3 WHERE id = ?1 AND question IS NULL",
                params![answer, written, end.map_err(storage_error)?],
            )
            .map_err(storage_error)?;
        transaction
            .execute(
                "UPDATE answer_usage SET input = ?2, cached = ?3, output = ?4, complete = ?5
                 WHERE message_id = ?1",
                params![
                    answer,
                    tokens(usage.input),
                    usage.cached.map(tokens),
                    tokens(usage.output),
                    usage.complete
                ],
            )
            .map_err(storage_error)?;
        if changed > 0 {
            for part in &parts {
                if let AnswerPart::Change { change } = part {
                    add_change(&transaction, answer, change)?;
                }
            }
        }
        transaction.commit().map_err(storage_error)
    }

    /// Changes the look of a chart, which is the part `part` of an answer.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if there is no such chart, and
    /// [`Error::Storage`] if it cannot be written.
    pub fn set_chart_theme(&self, answer: i64, part: usize, theme: ChartTheme) -> Result<()> {
        let missing = || invalid("the chart does not exist");
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        let mut parts: Vec<AnswerPart> = transaction
            .query_row(
                "SELECT parts FROM messages WHERE id = ?1 AND question IS NULL",
                [answer],
                |row| json(0, &row.get::<_, String>(0)?),
            )
            .optional()
            .map_err(storage_error)?
            .ok_or_else(missing)?;
        let Some(AnswerPart::Query {
            view: Some(ResultView::Chart { theme: chosen, .. }),
            ..
        }) = parts.get_mut(part)
        else {
            return Err(missing());
        };
        *chosen = Some(theme);
        transaction
            .execute(
                "UPDATE messages SET parts = ?2 WHERE id = ?1",
                params![
                    answer,
                    serde_json::to_string(&parts).map_err(storage_error)?
                ],
            )
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)
    }

    /// Lists the conversations whose title contains `search`, the latest used
    /// first, of one connection or of all of them with `None`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn conversations(
        &self,
        connection: Option<&ConnectionId>,
        search: &str,
        page: PageRequest,
    ) -> Result<Vec<Conversation>> {
        let database = self.database();
        // Lowercased here, because SQLite only knows ASCII letters.
        let mut statement = database
            .prepare(&format!(
                "SELECT {COLUMNS} FROM conversations
                 WHERE (?1 IS NULL OR connection_id = ?1) AND instr(lower_title, ?2) > 0
                 ORDER BY updated_at DESC, id DESC LIMIT ?3 OFFSET ?4"
            ))
            .map_err(storage_error)?;
        let rows = statement
            .query_map(
                params![
                    connection.map(|id| &id.0),
                    search.trim().to_lowercase(),
                    page.limit(),
                    offset(page)
                ],
                |row| conversation(&database, row),
            )
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }

    /// Reads the messages of a conversation, newest first.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn messages(&self, conversation: i64, page: PageRequest) -> Result<Vec<Message>> {
        let database = self.database();
        let mut statement = database
            .prepare(
                "SELECT id, question, parts, ended, created_at, analysis, input, cached, output,
                 complete FROM messages LEFT JOIN answer_usage ON message_id = id
                 WHERE messages.conversation_id = ?1 ORDER BY id DESC LIMIT ?2 OFFSET ?3",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![conversation, page.limit(), offset(page)], |row| {
                let content = match row.get::<_, Option<String>>(1)? {
                    Some(text) => MessageContent::User { text },
                    None => MessageContent::Assistant {
                        parts: json(2, &row.get::<_, String>(2)?)?,
                        end: row
                            .get::<_, Option<String>>(3)?
                            .map(|end| json(3, &end))
                            .transpose()?,
                    },
                };
                let counted = row.get::<_, Option<i64>>(6)?.is_some();
                let usage = counted.then(|| usage(row, 6)).transpose()?;
                Ok(Message {
                    id: row.get(0)?,
                    content,
                    created_at: row.get(4)?,
                    analysis: row.get(5)?,
                    usage: usage.filter(|usage| *usage != Usage::NONE),
                })
            })
            .map_err(storage_error)?;
        let mut messages: Vec<Message> = rows
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_error)?;
        for Message { id, content, .. } in &mut messages {
            let MessageContent::Assistant { parts, .. } = content else {
                continue;
            };
            for part in parts {
                if let AnswerPart::Change { change } = part {
                    refresh(&database, *id, change)?;
                }
            }
        }
        Ok(messages)
    }

    /// Changes the title of a conversation.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the title is blank or too long or
    /// there is no such conversation, and [`Error::Storage`] if it cannot be
    /// written.
    pub fn rename_conversation(&self, conversation: i64, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(invalid("a conversation needs a title"));
        }
        if title.chars().count() > MAX_TITLE {
            return Err(invalid("the title of a conversation is too long"));
        }
        let changed = self
            .database()
            .execute(
                "UPDATE conversations SET title = ?2, lower_title = ?3 WHERE id = ?1",
                params![conversation, title, title.to_lowercase()],
            )
            .map_err(storage_error)?;
        if changed == 0 {
            return Err(missing());
        }
        Ok(())
    }

    /// Deletes a conversation with its messages. Succeeds if there is none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if it cannot be deleted.
    pub fn delete_conversation(&self, conversation: i64) -> Result<()> {
        self.delete_conversations("id = ?1", params![conversation])
    }

    /// Deletes the conversations of one connection, or all of them with `None`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be deleted.
    pub fn clear_conversations(&self, connection: Option<&ConnectionId>) -> Result<()> {
        match connection {
            Some(id) => self.delete_conversations("connection_id = ?1", params![id.0]),
            None => self.delete_conversations("TRUE", params![]),
        }
    }

    fn delete_conversations(&self, which: &str, params: &[&dyn rusqlite::ToSql]) -> Result<()> {
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        for sql in [
            format!(
                "DELETE FROM messages WHERE conversation_id IN
                 (SELECT id FROM conversations WHERE {which})"
            ),
            format!("DELETE FROM conversations WHERE {which}"),
        ] {
            transaction.execute(&sql, params).map_err(storage_error)?;
        }
        transaction.commit().map_err(storage_error)
    }
}

fn conversation_of(database: &Database, id: i64) -> Result<Option<Conversation>> {
    let sql = format!("SELECT {COLUMNS} FROM conversations WHERE id = ?1");
    database
        .query_row(&sql, [id], |row| conversation(database, row))
        .optional()
        .map_err(storage_error)
}

fn conversation(database: &Database, row: &Row<'_>) -> rusqlite::Result<Conversation> {
    let provider: AiProvider = json(3, &row.get::<_, String>(3)?)?;
    Ok(Conversation {
        id: row.get(0)?,
        connection: ConnectionId(row.get(1)?),
        title: row.get(2)?,
        choice: AiChoice {
            provider,
            model: row.get(4)?,
        },
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        usage: total(database, row.get(0)?)?,
    })
}

fn total(database: &Database, conversation: i64) -> rusqlite::Result<Usage> {
    let sql = "SELECT coalesce(sum(input), 0), sum(cached), coalesce(sum(output), 0),
               coalesce(min(complete), TRUE) FROM answer_usage WHERE conversation_id = ?1";
    database
        .prepare_cached(sql)?
        .query_row([conversation], |row| usage(row, 0))
}

fn usage(row: &Row<'_>, first: usize) -> rusqlite::Result<Usage> {
    let count = |column| -> rusqlite::Result<_> {
        let saved = row.get::<_, Option<i64>>(column)?;
        Ok(saved.map(i64::unsigned_abs))
    };
    Ok(Usage {
        input: count(first)?.unwrap_or(0),
        cached: count(first + 1)?,
        output: count(first + 2)?.unwrap_or(0),
        complete: row.get(first + 3)?,
    })
}

fn tokens(count: u64) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

pub(crate) fn json<'a, T: Deserialize<'a>>(column: usize, text: &'a str) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
    })
}

fn first_title(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("```"))
        .unwrap_or("SQL");
    if line.chars().count() <= MAX_FIRST_TITLE {
        return line.to_owned();
    }
    let start: String = line.chars().take(MAX_FIRST_TITLE - 1).collect();
    format!("{}…", start.trim_end())
}

fn offset(page: PageRequest) -> i64 {
    i64::try_from(page.offset()).unwrap_or(i64::MAX)
}

fn missing() -> Error {
    invalid("the conversation does not exist")
}

pub(crate) fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(model: &str) -> AiChoice {
        AiChoice {
            provider: AiProvider::Groq,
            model: model.into(),
        }
    }

    fn ask(
        store: &Store,
        connection: &str,
        conversation: Option<i64>,
        text: Option<&str>,
    ) -> Result<(Conversation, i64)> {
        store.begin_answer(NewQuestion {
            connection: &ConnectionId(connection.into()),
            conversation,
            text,
            choice: &choice("m"),
            analysis: false,
        })
    }

    fn read(store: &Store, conversation: i64) -> Vec<MessageContent> {
        let page = PageRequest::default();
        let found = store.messages(conversation, page).unwrap();
        found.into_iter().map(|message| message.content).collect()
    }

    fn user(text: &str) -> MessageContent {
        MessageContent::User { text: text.into() }
    }

    fn text(text: &str) -> AnswerPart {
        AnswerPart::Text { text: text.into() }
    }

    #[test]
    fn a_conversation_goes_on_and_answers_again() {
        let store = Store::open_in_memory().unwrap();
        let (started, answer) = ask(&store, "a", None, Some("\n Who? \nNow")).unwrap();
        assert_eq!(started.title, "Who?");
        assert_eq!(started.connection, ConnectionId("a".into()));
        assert_eq!(started.choice, choice("m"));
        let empty = |end| MessageContent::Assistant { parts: vec![], end };
        assert_eq!(
            read(&store, started.id),
            [empty(None), user("\n Who? \nNow")]
        );
        let view = ResultView::Table {
            title: Some("One".into()),
            columns: Vec::new(),
        };
        let parts = vec![
            text("Look:"),
            AnswerPart::Query {
                sql: "SELECT 1".into(),
                worked: true,
                view: Some(view),
                sent: false,
            },
        ];
        store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        let end = Some(AnswerEnd::Cancelled);
        store.save_answer(answer, &parts, end, Usage::NONE).unwrap();
        let saved = MessageContent::Assistant { parts, end };
        assert_eq!(read(&store, started.id)[0], saved);

        let (again, second) = store
            .begin_answer(NewQuestion {
                connection: &started.connection,
                conversation: Some(started.id),
                text: None,
                choice: &choice("other"),
                analysis: true,
            })
            .unwrap();
        assert_eq!(again.choice, choice("other"));
        assert_ne!(second, answer);
        // The one that was replaced can still be writing.
        store
            .save_answer(answer, &[text("late")], end, Usage::NONE)
            .unwrap();
        assert_eq!(read(&store, started.id).len(), 2);
        assert_eq!(read(&store, started.id)[0], empty(None));
        let modes = store.messages(started.id, PageRequest::default()).unwrap();
        assert_eq!([modes[0].analysis, modes[1].analysis], [true, false]);

        ask(&store, "a", Some(started.id), Some("And?")).unwrap();
        let messages = read(&store, started.id);
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[1], user("And?"));
        let last = store.messages(started.id, PageRequest::new(1, 1)).unwrap();
        assert_eq!(last[0].content, user("And?"));
    }

    #[test]
    fn tokens_are_added_up_and_replaced_answers_still_count() {
        let store = Store::open_in_memory().unwrap();
        let used = |input, cached, complete| Usage {
            input,
            cached,
            output: 5,
            complete,
        };
        let total = || {
            let found = store.conversations(None, "", PageRequest::default());
            found.unwrap()[0].usage
        };
        let saved = |conversation| {
            let found = store.messages(conversation, PageRequest::default());
            let usages = found.unwrap().into_iter().map(|message| message.usage);
            usages.collect::<Vec<_>>()
        };
        let (started, first) = ask(&store, "a", None, Some("Hi")).unwrap();
        assert_eq!(started.usage, Usage::NONE);
        assert_eq!(saved(started.id), [None, None]);
        let end = Some(AnswerEnd::Finished);
        store
            .save_answer(first, &[], end, used(100, Some(30), true))
            .unwrap();
        // Answered again, after which the first one still ends.
        let (again, second) = ask(&store, "a", Some(started.id), None).unwrap();
        assert_eq!(again.usage, used(100, Some(30), true));
        store
            .save_answer(first, &[], end, used(110, Some(30), true))
            .unwrap();
        let cut = used(20, None, false);
        store.save_answer(second, &[], end, cut).unwrap();
        assert_eq!(saved(started.id), [Some(cut), None]);
        assert_eq!(total(), used(110, Some(30), true).plus(cut));

        store.delete_conversation(started.id).unwrap();
        store.save_answer(second, &[], end, cut).unwrap();
        let sql = "SELECT count(*) FROM answer_usage";
        let left: i64 = store
            .database()
            .query_row(sql, [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn answers_saved_without_views_are_still_read() {
        let old = r#"[{"type":"query","sql":"SELECT 1","worked":true}]"#;
        let expected = AnswerPart::Query {
            sql: "SELECT 1".into(),
            worked: true,
            view: None,
            sent: false,
        };
        assert_eq!(json::<Vec<AnswerPart>>(2, old).unwrap(), [expected]);
    }

    #[test]
    fn the_theme_of_a_chart_changes_and_old_charts_have_none() {
        let store = Store::open_in_memory().unwrap();
        let (started, answer) = ask(&store, "a", None, Some("Draw")).unwrap();
        let old = r#"[{"type":"text","text":"Look"},{"type":"query","sql":"SELECT 1","worked":true,
            "view":{"type":"chart","title":null,"kind":"bar","x":{"name":"a","header":null},
            "series":[{"name":"b","header":null}],"split":null}}]"#;
        let mut parts: Vec<AnswerPart> = json(2, old).unwrap();
        store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        store
            .set_chart_theme(answer, 1, ChartTheme::Economist)
            .unwrap();
        let Some(AnswerPart::Query {
            view: Some(ResultView::Chart { theme, .. }),
            ..
        }) = parts.get_mut(1)
        else {
            panic!("the chart was not read");
        };
        assert_eq!(*theme, None);
        *theme = Some(ChartTheme::Economist);
        let saved = MessageContent::Assistant { parts, end: None };
        assert_eq!(read(&store, started.id)[0], saved);
        for (answer, part) in [(answer, 0), (answer, 2), (answer - 1, 1), (answer + 1, 1)] {
            let refused = store.set_chart_theme(answer, part, ChartTheme::Pop);
            assert!(matches!(refused, Err(Error::InvalidInput { .. })));
        }
    }

    #[test]
    fn a_refused_question_leaves_nothing() {
        let store = Store::open_in_memory().unwrap();
        let (started, _) = ask(&store, "a", None, Some("Hi")).unwrap();
        let long = "x".repeat(MAX_TEXT + 1);
        for (connection, conversation, text) in [
            ("a", None, Some(" ")),
            ("a", None, Some(long.as_str())),
            ("a", None, None),
            ("a", Some(started.id + 1), Some("Hi")),
            // It is about another database.
            ("b", Some(started.id), Some("Hi")),
        ] {
            let refused = ask(&store, connection, conversation, text);
            assert!(matches!(refused, Err(Error::InvalidInput { .. })));
        }
        let page = PageRequest::default();
        assert_eq!(store.conversations(None, "", page).unwrap().len(), 1);
        assert_eq!(read(&store, started.id).len(), 2);
    }

    #[test]
    fn lists_searches_and_renames() {
        let store = Store::open_in_memory().unwrap();
        let start = |connection, text| ask(&store, connection, None, Some(text)).unwrap().0.id;
        let first = start("a", "ÁREAS 100%");
        let second = start("b", "Ventas_del mes");
        let third = start("a", &"é".repeat(100));
        let list = |connection: Option<&str>, search: &str, page| {
            let connection = connection.map(|id| ConnectionId(id.into()));
            let found = store.conversations(connection.as_ref(), search, page);
            found.unwrap().iter().map(|c| c.id).collect::<Vec<_>>()
        };
        let all = PageRequest::default();
        assert_eq!(list(None, "", all), [third, second, first]);
        assert_eq!(list(None, "", PageRequest::new(1, 1)), [second]);
        assert_eq!(list(Some("a"), "", all), [third, first]);
        assert_eq!(list(None, " áreas ", all), [first]);
        // They are not wildcards.
        assert_eq!(list(None, "%", all), [first]);
        assert_eq!(list(None, "_", all), [second]);
        let titles = store.conversations(None, "é", all).unwrap();
        assert_eq!(titles[0].title.chars().count(), MAX_FIRST_TITLE);

        store.rename_conversation(first, " Ñandú ").unwrap();
        assert_eq!(list(None, "ñANDÚ", all), [first]);
        assert!(list(None, "áreas", all).is_empty());
        assert!(store.rename_conversation(first, " ").is_err());
        let long = "x".repeat(MAX_TITLE + 1);
        assert!(store.rename_conversation(first, &long).is_err());
        assert!(store.rename_conversation(99, "x").is_err());

        // The clock may not have moved, so time is set by hand.
        let sql = "UPDATE conversations SET updated_at = updated_at + 5 WHERE id = ?1";
        store.database().execute(sql, [first]).unwrap();
        assert_eq!(list(None, "", all), [first, third, second]);
    }

    #[test]
    fn deleting_leaves_no_message() {
        let store = Store::open_in_memory().unwrap();
        let start = |connection| ask(&store, connection, None, Some("Hi")).unwrap();
        let count = || {
            let sql = "SELECT (SELECT count(*) FROM conversations) || ' ' ||
                       (SELECT count(*) FROM messages)";
            let database = store.database();
            let row = database.query_row(sql, [], |row| row.get::<_, String>(0));
            row.unwrap()
        };
        let (first, answer) = start("a");
        start("a");
        start("b");
        store.delete_conversation(first.id).unwrap();
        store.delete_conversation(first.id).unwrap();
        // Its answer may end afterwards.
        let end = Some(AnswerEnd::Finished);
        store
            .save_answer(answer, &[text("late")], end, Usage::NONE)
            .unwrap();
        assert_eq!(count(), "2 4");
        let a = ConnectionId("a".into());
        store.clear_conversations(Some(&a)).unwrap();
        assert_eq!(count(), "1 2");
        store.clear_conversations(None).unwrap();
        assert_eq!(count(), "0 0");
    }

    #[test]
    fn credentials_in_statements_are_not_saved() {
        let store = Store::open_in_memory().unwrap();
        let block = "```sql\nALTER ROLE ana PASSWORD 'hunter2';\n```";
        let question = format!("{block}\nWhy does the password of 'ana' fail?");
        let (started, answer) = ask(&store, "a", None, Some(&question)).unwrap();
        assert_eq!(started.title, "ALTER [redacted: contains credentials]");
        let parts = [
            text(&format!("Try:\n{block}")),
            // Cut in the middle of the block.
            text("```\nSET PASSWORD = 'hunter2'"),
            AnswerPart::Query {
                sql: "SELECT dblink('password=hunter2')".into(),
                worked: false,
                view: None,
                sent: false,
            },
        ];
        store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        let saved = format!("{:?}", read(&store, started.id));
        assert!(!saved.contains("hunter2"), "{saved}");
        // The rest is saved as it was written.
        assert!(saved.contains("Why does the password of 'ana' fail?"));
        assert!(saved.contains("Try:"));
    }
}
