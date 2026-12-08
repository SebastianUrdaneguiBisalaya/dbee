//! Statements executed on each connection.

use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ts_rs::TS;

use dbee_core::{PageRequest, Result};
use rusqlite::params;
use serde::Serialize;

use crate::{ConnectionId, Store, redact::redact, store::storage_error};

// Oldest entries are dropped beyond this, so the file stays small.
const MAX_PER_CONNECTION: u32 = 1_000;

/// An execution to record.
#[derive(Debug, Clone, Copy)]
pub struct NewHistoryEntry<'a> {
    /// Connection it ran on.
    pub connection: &'a ConnectionId,
    /// Statement or command as typed.
    pub statement: &'a str,
    /// How long it took.
    pub duration: Duration,
    /// Whether the database accepted it.
    pub succeeded: bool,
}

/// A recorded execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    /// Identifier, increasing with time.
    pub id: i64,
    /// Statement, redacted if it carried credentials.
    pub statement: String,
    /// When it ran, in milliseconds since the Unix epoch.
    pub executed_at: i64,
    /// How long it took, in milliseconds.
    pub duration_ms: i64,
    /// Whether the database accepted it.
    pub succeeded: bool,
}

impl Store {
    /// Records an execution, removing credentials from its text.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be written.
    pub fn record_history(&self, entry: NewHistoryEntry<'_>) -> Result<()> {
        let millis = |duration: Duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        // A clock set before 1970 is not worth losing the entry over.
        let executed_at = millis(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default(),
        );
        let database = self.database();
        database
            .execute(
                "INSERT INTO history
                 (connection_id, statement, executed_at, duration_ms, succeeded)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    entry.connection.0,
                    redact(entry.statement),
                    executed_at,
                    millis(entry.duration),
                    entry.succeeded
                ],
            )
            .map_err(storage_error)?;
        database
            .execute(
                "DELETE FROM history WHERE connection_id = ?1 AND id <=
                 (SELECT id FROM history WHERE connection_id = ?1
                  ORDER BY id DESC LIMIT 1 OFFSET ?2)",
                params![entry.connection.0, MAX_PER_CONNECTION],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Lists the executions of a connection, newest first.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if they cannot be read.
    pub fn history(
        &self,
        connection: &ConnectionId,
        page: PageRequest,
    ) -> Result<Vec<HistoryEntry>> {
        let database = self.database();
        let mut statement = database
            .prepare(
                "SELECT id, statement, executed_at, duration_ms, succeeded FROM history
                 WHERE connection_id = ?1 ORDER BY id DESC LIMIT ?2 OFFSET ?3",
            )
            .map_err(storage_error)?;
        let offset = i64::try_from(page.offset()).unwrap_or(i64::MAX);
        let rows = statement
            .query_map(params![connection.0, page.limit(), offset], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    statement: row.get(1)?,
                    executed_at: row.get(2)?,
                    duration_ms: row.get(3)?,
                    succeeded: row.get(4)?,
                })
            })
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }

    /// Clears the history of one connection, or all of it with `None`.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be deleted.
    pub fn clear_history(&self, connection: Option<&ConnectionId>) -> Result<()> {
        let database = self.database();
        match connection {
            Some(id) => database.execute("DELETE FROM history WHERE connection_id = ?1", [&id.0]),
            None => database.execute("DELETE FROM history", []),
        }
        .map_err(storage_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(store: &Store, connection: &ConnectionId, statement: &str) {
        store
            .record_history(NewHistoryEntry {
                connection,
                statement,
                duration: Duration::from_millis(5),
                succeeded: true,
            })
            .unwrap();
    }

    #[test]
    fn history_is_per_connection_redacted_and_bounded() {
        let store = Store::open_in_memory().unwrap();
        let (a, b) = (ConnectionId("a".into()), ConnectionId("b".into()));
        record(&store, &b, "AUTH hunter2");
        for n in 0..=MAX_PER_CONNECTION {
            record(&store, &a, &format!("SELECT {n}"));
        }

        let all = store
            .history(&a, PageRequest::new(0, PageRequest::MAX_LIMIT))
            .unwrap();
        assert_eq!(all.len(), MAX_PER_CONNECTION as usize);
        assert_eq!(all[0].statement, format!("SELECT {MAX_PER_CONNECTION}"));
        assert_eq!(all[all.len() - 1].statement, "SELECT 1");

        let other = store.history(&b, PageRequest::default()).unwrap();
        assert!(!other[0].statement.contains("hunter2"));

        store.clear_history(Some(&a)).unwrap();
        assert!(
            store
                .history(&a, PageRequest::default())
                .unwrap()
                .is_empty()
        );
        assert_eq!(store.history(&b, PageRequest::default()).unwrap(), other);
        store.clear_history(None).unwrap();
        assert!(
            store
                .history(&b, PageRequest::default())
                .unwrap()
                .is_empty()
        );
    }
}
