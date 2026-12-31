//! Where each change proposed in a conversation stands.
//!
//! This is what keeps a change from running twice. It is apart from the text of
//! its answer, which is written again while the model answers.

use dbee_core::{ChangeState, Error, Result};
use rusqlite::{Connection as Database, OptionalExtension, params};

use crate::{
    Change, ConnectionId, Store,
    conversations::{invalid, json},
    store::storage_error,
};

/// Which change, as the user saw it.
#[derive(Debug, Clone)]
pub struct ChangeId {
    /// The connection it is about.
    pub connection: ConnectionId,
    /// The answer that proposed it.
    pub answer: i64,
    /// Its position among the changes of the answer.
    pub number: u32,
    /// The statement that the user saw.
    pub approved: String,
}

impl Store {
    /// Checks that a change can still run and is the one the user saw.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it is not, and [`Error::Storage`] if
    /// it cannot be read.
    pub fn check_change(&self, change: &ChangeId) -> Result<()> {
        open_state(&self.database(), change).map(|_| ())
    }

    /// Marks a change as started, which only one caller can do. Whoever does it
    /// must call [`Store::end_change`] once it knows how it ended.
    ///
    /// # Errors
    ///
    /// See [`Store::check_change`].
    pub fn start_change(&self, change: &ChangeId) -> Result<()> {
        self.decide(change, ChangeState::Started)
    }

    /// Rejects a change, which cannot run afterwards.
    ///
    /// # Errors
    ///
    /// See [`Store::check_change`].
    pub fn reject_change(&self, change: &ChangeId) -> Result<()> {
        self.decide(change, ChangeState::Rejected)
    }

    /// Saves how a started change ended, with the rows it affected. Does
    /// nothing if it was deleted meanwhile.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if it cannot be written.
    pub fn end_change(
        &self,
        change: &ChangeId,
        state: ChangeState,
        rows: Option<u64>,
    ) -> Result<()> {
        self.database()
            .execute(
                "UPDATE changes SET state = ?3, affected = ?4
                 WHERE message_id = ?1 AND number = ?2 AND state = ?5",
                params![
                    change.answer,
                    change.number,
                    text(state)?,
                    rows.and_then(|rows| i64::try_from(rows).ok()),
                    text(ChangeState::Started)?
                ],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    fn decide(&self, change: &ChangeId, state: ChangeState) -> Result<()> {
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        open_state(&transaction, change)?;
        transaction
            .execute(
                "UPDATE changes SET state = ?3 WHERE message_id = ?1 AND number = ?2",
                params![change.answer, change.number, text(state)?],
            )
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)
    }
}

/// Adds a change of an answer, unless it is already there.
pub(crate) fn add_change(database: &Database, answer: i64, change: &Change) -> Result<()> {
    database
        .execute(
            "INSERT OR IGNORE INTO changes (message_id, number, statement, state)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                answer,
                change.number,
                change.proposal.sql,
                text(ChangeState::Pending)?
            ],
        )
        .map_err(storage_error)?;
    Ok(())
}

/// Tells `change` where it stands now.
pub(crate) fn refresh(database: &Database, answer: i64, change: &mut Change) -> Result<()> {
    let found = database
        .query_row(
            "SELECT state, affected FROM changes WHERE message_id = ?1 AND number = ?2",
            params![answer, change.number],
            |row| {
                let state: ChangeState = json(0, &row.get::<_, String>(0)?)?;
                Ok((state, row.get::<_, Option<i64>>(1)?))
            },
        )
        .optional()
        .map_err(storage_error)?;
    if let Some((state, rows)) = found {
        change.state = state;
        change.rows = rows.and_then(|rows| u64::try_from(rows).ok());
    }
    Ok(())
}

// The state of a change that can still be decided.
fn open_state(database: &Database, change: &ChangeId) -> Result<ChangeState> {
    let (statement, state) = database
        .query_row(
            "SELECT c.statement, c.state FROM changes c
             JOIN messages m ON m.id = c.message_id
             JOIN conversations v ON v.id = m.conversation_id
             WHERE c.message_id = ?1 AND c.number = ?2 AND v.connection_id = ?3",
            params![change.answer, change.number, change.connection.0],
            |row| {
                let state: ChangeState = json(1, &row.get::<_, String>(1)?)?;
                Ok((row.get::<_, String>(0)?, state))
            },
        )
        .optional()
        .map_err(storage_error)?
        .ok_or_else(|| invalid("the change does not exist"))?;
    if statement != change.approved {
        return Err(invalid("the change is not the one that was shown"));
    }
    match state {
        ChangeState::Pending | ChangeState::Failed => Ok(state),
        ChangeState::Started | ChangeState::Applied => {
            Err(invalid("the change already ran, so it cannot run again"))
        }
        ChangeState::Rejected => Err(invalid("the change was rejected")),
    }
}

fn text(state: ChangeState) -> Result<String> {
    serde_json::to_string(&state).map_err(|error| Error::Storage {
        message: error.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use dbee_core::{AiProvider, PageRequest, SqlDialect, Usage};

    use super::*;
    use crate::{AiChoice, AnswerPart, MessageContent, NewQuestion};

    #[test]
    fn a_change_is_decided_once_and_ends_with_its_answer() {
        let store = Store::open_in_memory().unwrap();
        let connection = ConnectionId("a".into());
        let (conversation, answer) = store
            .begin_answer(NewQuestion {
                connection: &connection,
                conversation: None,
                text: Some("Do it"),
                choice: &AiChoice {
                    provider: AiProvider::Groq,
                    model: "m".into(),
                },
                analysis: false,
            })
            .unwrap();
        let sql = "DELETE FROM t WHERE id = 1";
        let parts: Vec<_> = (0..2)
            .map(|number| AnswerPart::Change {
                change: Change {
                    number,
                    proposal: SqlDialect::Postgres.propose(sql).unwrap(),
                    state: ChangeState::Pending,
                    rows: None,
                },
            })
            .collect();
        let id = |number| ChangeId {
            connection: connection.clone(),
            answer,
            number,
            approved: sql.into(),
        };
        assert!(store.start_change(&id(0)).is_err());
        store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        let states = || {
            let page = PageRequest::default();
            let found = store.messages(conversation.id, page).unwrap();
            let MessageContent::Assistant { parts, .. } = &found[0].content else {
                panic!("the answer is not the last message");
            };
            let states = parts.iter().map(|part| match part {
                AnswerPart::Change { change } => (change.state, change.rows),
                _ => panic!("it is not a change"),
            });
            states.collect::<Vec<_>>()
        };
        let pending = (ChangeState::Pending, None);
        assert_eq!(states(), [pending, pending]);

        let other = ChangeId {
            approved: "DELETE FROM t".into(),
            ..id(0)
        };
        let elsewhere = ChangeId {
            connection: ConnectionId("b".into()),
            ..id(0)
        };
        for refused in [other, elsewhere, id(2)] {
            assert!(store.start_change(&refused).is_err());
        }

        store.start_change(&id(0)).unwrap();
        assert!(store.start_change(&id(0)).is_err());
        store.end_change(&id(0), ChangeState::Failed, None).unwrap();
        // It changed nothing, so it can be tried again.
        store.start_change(&id(0)).unwrap();
        store
            .end_change(&id(0), ChangeState::Applied, Some(1))
            .unwrap();
        assert!(store.start_change(&id(0)).is_err());
        assert!(store.reject_change(&id(0)).is_err());
        store.reject_change(&id(1)).unwrap();
        assert!(store.start_change(&id(1)).is_err());
        // The model was still writing, and saves what it knew.
        store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        assert_eq!(
            states(),
            [
                (ChangeState::Applied, Some(1)),
                (ChangeState::Rejected, None)
            ]
        );

        store.delete_conversation(conversation.id).unwrap();
        store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        let count = "SELECT count(*) FROM changes";
        let database = store.database();
        let left: i64 = database.query_row(count, [], |row| row.get(0)).unwrap();
        assert_eq!(left, 0);
    }
}
