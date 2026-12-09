//! Statements the user saved under a name, per connection.

use std::time::{SystemTime, UNIX_EPOCH};
use ts_rs::TS;

use dbee_core::{Error, Result};
use rusqlite::params;
use serde::Serialize;

use crate::{ConnectionId, Store, redact::redact, store::storage_error};

/// Saved queries a connection may hold, so listing them stays bounded.
pub const MAX_SAVED_QUERIES: u32 = 1_000;

// A name is typed, so a longer one is refused rather than cut.
const MAX_NAME: usize = 200;

/// A statement saved under a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedQuery {
    /// Identifier.
    pub id: i64,
    /// Name, unique within its connection.
    pub name: String,
    /// Statement as typed. One that seems to carry credentials is refused.
    pub statement: String,
    /// When it was last saved, in milliseconds since the Unix epoch.
    pub saved_at: i64,
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

impl Store {
    /// Saves `statement` under `name`, replacing the query of that name if
    /// there is one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the name is empty or too long, if the
    /// statement seems to carry credentials, or if the connection already holds
    /// [`MAX_SAVED_QUERIES`] other queries, and
    /// [`Error::Storage`] if it cannot be written.
    pub fn save_query(
        &self,
        connection: &ConnectionId,
        name: &str,
        statement: &str,
    ) -> Result<SavedQuery> {
        let name = name.trim();
        if name.is_empty() {
            return Err(invalid("a saved query needs a name"));
        }
        if name.chars().count() > MAX_NAME {
            return Err(invalid("the name of a saved query is too long"));
        }
        // A clock set before 1970 is not worth losing the query over.
        let saved_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or_default();
        // History keeps a redacted entry; a saved query would be useless so.
        if redact(statement) != statement {
            return Err(invalid(
                "this query seems to contain credentials, which are never saved",
            ));
        }
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        let (count, exists): (u32, bool) = transaction
            .query_row(
                "SELECT count(*), coalesce(sum(name = ?2), 0) > 0
                 FROM saved_queries WHERE connection_id = ?1",
                params![connection.0, name],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(storage_error)?;
        if !exists && count >= MAX_SAVED_QUERIES {
            return Err(invalid("this connection holds too many saved queries"));
        }
        let id = transaction
            .query_row(
                "INSERT INTO saved_queries (connection_id, name, statement, saved_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (connection_id, name)
                 DO UPDATE SET statement = excluded.statement, saved_at = excluded.saved_at
                 RETURNING id",
                params![connection.0, name, statement, saved_at],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)?;
        Ok(SavedQuery {
            id,
            name: name.to_owned(),
            statement: statement.to_owned(),
            saved_at,
        })
    }

    /// Lists the saved queries of a connection by name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn saved_queries(&self, connection: &ConnectionId) -> Result<Vec<SavedQuery>> {
        let database = self.database();
        let mut statement = database
            .prepare(
                "SELECT id, name, statement, saved_at FROM saved_queries
                 WHERE connection_id = ?1 ORDER BY name COLLATE NOCASE, id LIMIT ?2",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(params![connection.0, MAX_SAVED_QUERIES], |row| {
                Ok(SavedQuery {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    statement: row.get(2)?,
                    saved_at: row.get(3)?,
                })
            })
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }

    /// Deletes one saved query of a connection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the connection has no such query, or
    /// [`Error::Storage`] if it cannot be deleted.
    pub fn delete_saved_query(&self, connection: &ConnectionId, id: i64) -> Result<()> {
        let changed = self
            .database()
            .execute(
                "DELETE FROM saved_queries WHERE connection_id = ?1 AND id = ?2",
                params![connection.0, id],
            )
            .map_err(storage_error)?;
        if changed == 0 {
            return Err(invalid("the saved query does not exist"));
        }
        Ok(())
    }

    /// Deletes every saved query of a connection.
    pub(crate) fn clear_saved_queries(&self, connection: &ConnectionId) -> Result<()> {
        self.database()
            .execute(
                "DELETE FROM saved_queries WHERE connection_id = ?1",
                [&connection.0],
            )
            .map_err(storage_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_replaces_lists_and_deletes_per_connection() {
        let store = Store::open_in_memory().unwrap();
        let (a, b) = (ConnectionId("a".into()), ConnectionId("b".into()));
        let first = store.save_query(&a, " users ", "SELECT 1").unwrap();
        assert_eq!(first.name, "users");
        store.save_query(&a, "Accounts", "SELECT 2").unwrap();
        store.save_query(&b, "users", "SELECT 3").unwrap();

        // The same name replaces the statement and keeps the query.
        let again = store.save_query(&a, "users", "SELECT 4").unwrap();
        assert_eq!(again.id, first.id);
        let listed = store.saved_queries(&a).unwrap();
        let names: Vec<_> = listed.iter().map(|query| query.name.as_str()).collect();
        assert_eq!(names, ["Accounts", "users"]);
        assert_eq!(listed[1].statement, "SELECT 4");
        assert_eq!(store.saved_queries(&b).unwrap()[0].statement, "SELECT 3");

        // Another connection's query cannot be deleted through this one.
        assert!(store.delete_saved_query(&b, first.id).is_err());
        store.delete_saved_query(&a, first.id).unwrap();
        assert_eq!(store.saved_queries(&a).unwrap().len(), 1);
        store.clear_saved_queries(&a).unwrap();
        assert!(store.saved_queries(&a).unwrap().is_empty());
        assert_eq!(store.saved_queries(&b).unwrap().len(), 1);
    }

    #[test]
    fn refuses_bad_names_and_credentials() {
        let store = Store::open_in_memory().unwrap();
        let a = ConnectionId("a".into());
        assert!(store.save_query(&a, "  ", "SELECT 1").is_err());
        assert!(
            store
                .save_query(&a, &"x".repeat(MAX_NAME + 1), "SELECT 1")
                .is_err()
        );
        let secret = store.save_query(&a, "login", "ALTER USER app PASSWORD 'hunter2'");
        assert!(matches!(secret, Err(Error::InvalidInput { .. })));
        assert!(store.saved_queries(&a).unwrap().is_empty());
    }

    #[test]
    fn a_connection_holds_a_bounded_number() {
        let store = Store::open_in_memory().unwrap();
        let a = ConnectionId("a".into());
        for n in 0..MAX_SAVED_QUERIES {
            store.save_query(&a, &format!("q{n}"), "SELECT 1").unwrap();
        }
        assert!(store.save_query(&a, "one more", "SELECT 1").is_err());
        // Replacing one is still allowed when full.
        store.save_query(&a, "q0", "SELECT 2").unwrap();
    }
}
