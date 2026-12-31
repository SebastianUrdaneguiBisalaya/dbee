//! The database file and its schema migrations.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use dbee_core::{Error, Result};

// One entry per schema version. Append only: released entries never change.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE connections (
    id   TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    data TEXT NOT NULL
);",
    "CREATE TABLE history (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id TEXT NOT NULL,
    statement     TEXT NOT NULL,
    executed_at   INTEGER NOT NULL,
    duration_ms   INTEGER NOT NULL,
    succeeded     INTEGER NOT NULL
);
CREATE INDEX history_by_connection ON history (connection_id, id);",
    "CREATE TABLE saved_queries (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id TEXT NOT NULL,
    name          TEXT NOT NULL,
    statement     TEXT NOT NULL,
    saved_at      INTEGER NOT NULL,
    UNIQUE (connection_id, name)
);",
    "CREATE TABLE diagram_positions (
    connection_id TEXT NOT NULL,
    schema_name   TEXT NOT NULL,
    table_name    TEXT NOT NULL,
    x             REAL NOT NULL,
    y             REAL NOT NULL,
    PRIMARY KEY (connection_id, schema_name, table_name)
);",
    "CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);",
    "CREATE TABLE docker_databases (
    container     TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL,
    volume        TEXT,
    image         TEXT
);
CREATE TABLE pulled_images (name TEXT PRIMARY KEY);",
    "CREATE TABLE created_files (
    path          TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL
);",
    "ALTER TABLE created_files ADD COLUMN stamp INTEGER;",
    "CREATE TABLE descriptions (
    connection_id TEXT NOT NULL,
    schema_name   TEXT NOT NULL COLLATE NOCASE,
    table_name    TEXT NOT NULL COLLATE NOCASE,
    column_name   TEXT NOT NULL COLLATE NOCASE,
    description   TEXT NOT NULL,
    PRIMARY KEY (connection_id, schema_name, table_name, column_name)
);",
    "CREATE TABLE conversations (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id TEXT NOT NULL,
    title         TEXT NOT NULL,
    lower_title   TEXT NOT NULL,
    provider      TEXT NOT NULL,
    model         TEXT NOT NULL,
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
);
CREATE INDEX conversations_by_date ON conversations (updated_at, id);
CREATE TABLE messages (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    conversation_id INTEGER NOT NULL,
    question        TEXT,
    parts           TEXT NOT NULL,
    ended           TEXT,
    created_at      INTEGER NOT NULL
);
CREATE INDEX messages_by_conversation ON messages (conversation_id, id);",
    "CREATE TABLE changes (
    message_id INTEGER NOT NULL,
    number     INTEGER NOT NULL,
    statement  TEXT NOT NULL,
    state      TEXT NOT NULL,
    affected   INTEGER,
    PRIMARY KEY (message_id, number)
);
CREATE TRIGGER changes_end_with_their_message AFTER DELETE ON messages BEGIN
    DELETE FROM changes WHERE message_id = OLD.id;
END;",
    "ALTER TABLE connections ADD COLUMN analysis TEXT;
ALTER TABLE messages ADD COLUMN analysis INTEGER NOT NULL DEFAULT 0;",
    // Apart from the messages, since a replaced answer was paid too. Without
    // numbers for the answers of before, whose tokens nobody counted.
    "CREATE TABLE answer_usage (
    message_id      INTEGER PRIMARY KEY,
    conversation_id INTEGER NOT NULL,
    input           INTEGER,
    cached          INTEGER,
    output          INTEGER,
    complete        INTEGER NOT NULL
);
CREATE INDEX answer_usage_by_conversation ON answer_usage (conversation_id);
INSERT INTO answer_usage (message_id, conversation_id, complete)
    SELECT id, conversation_id, 0 FROM messages WHERE question IS NULL;
CREATE TRIGGER usage_ends_with_its_conversation AFTER DELETE ON conversations BEGIN
    DELETE FROM answer_usage WHERE conversation_id = OLD.id;
END;",
];

/// Handle to the local data of dbee.
pub struct Store {
    database: Mutex<rusqlite::Connection>,
}

impl Store {
    /// Opens the file at `path`, creating and migrating it as needed.
    /// The parent directory must exist.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the file cannot be opened or was written
    /// by a newer version of dbee.
    pub fn open(path: &Path) -> Result<Self> {
        Self::migrate(rusqlite::Connection::open(path).map_err(storage_error)?)
    }

    /// Opens a store that disappears when dropped.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if SQLite cannot create it.
    pub fn open_in_memory() -> Result<Self> {
        Self::migrate(rusqlite::Connection::open_in_memory().map_err(storage_error)?)
    }

    fn migrate(mut database: rusqlite::Connection) -> Result<Self> {
        let version: u32 = database
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(storage_error)?;
        let Some(pending) = MIGRATIONS.get(version as usize..) else {
            return Err(Error::Storage {
                message: "data was written by a newer version of dbee".into(),
            });
        };
        if !pending.is_empty() {
            let transaction = database.transaction().map_err(storage_error)?;
            for migration in pending {
                transaction
                    .execute_batch(migration)
                    .map_err(storage_error)?;
            }
            transaction
                .pragma_update(None, "user_version", MIGRATIONS.len() as u32)
                .map_err(storage_error)?;
            transaction.commit().map_err(storage_error)?;
        }
        Ok(Self {
            database: Mutex::new(database),
        })
    }

    pub(crate) fn database(&self) -> MutexGuard<'_, rusqlite::Connection> {
        // SQLite rolls back unfinished work, so a poisoned lock is still usable.
        self.database.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Milliseconds since the Unix epoch. A clock set before it is not worth losing
/// what is saved over.
pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

pub(crate) fn storage_error(error: impl std::fmt::Display) -> Error {
    Error::Storage {
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::{PageRequest, Usage};

    use super::{MIGRATIONS, Store};
    use crate::ConnectionId;

    #[test]
    fn data_of_earlier_versions_is_kept() {
        for version in 1..MIGRATIONS.len() {
            let database = rusqlite::Connection::open_in_memory().unwrap();
            for migration in &MIGRATIONS[..version] {
                database.execute_batch(migration).unwrap();
            }
            database
                .pragma_update(None, "user_version", version as u32)
                .unwrap();
            let data = r#"INSERT INTO connections (id, name, data) VALUES ('a', 'old', '{}')"#;
            database.execute_batch(data).unwrap();
            if version > 1 {
                let data = "INSERT INTO history VALUES (7, 'a', 'SELECT 1', 5, 6, 1)";
                database.execute_batch(data).unwrap();
            }
            let store = Store::migrate(database).unwrap();
            let page = PageRequest::default();
            let history = store.history(&ConnectionId("a".into()), page).unwrap();
            assert_eq!(history.len(), usize::from(version > 1));
            assert!(store.conversations(None, "", page).unwrap().is_empty());
            let sql = "SELECT name FROM connections WHERE id = 'a'";
            let name: String = store
                .database()
                .query_row(sql, [], |row| row.get(0))
                .unwrap();
            assert_eq!(name, "old");
        }
    }

    #[test]
    fn answers_of_before_have_no_tokens_instead_of_zero() {
        let before = MIGRATIONS
            .iter()
            .position(|migration| migration.contains("CREATE TABLE answer_usage"))
            .unwrap();
        let database = rusqlite::Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..before] {
            database.execute_batch(migration).unwrap();
        }
        let data = r#"INSERT INTO conversations VALUES (1, 'a', 'Hi', 'hi', '"groq"', 'm', 1, 1);
            INSERT INTO messages VALUES (1, 1, 'Hi', '[]', NULL, 1, 0);
            INSERT INTO messages VALUES (2, 1, NULL, '[]', '"finished"', 1, 0);"#;
        database.execute_batch(data).unwrap();
        database
            .pragma_update(None, "user_version", before as u32)
            .unwrap();
        let store = Store::migrate(database).unwrap();
        let page = PageRequest::default();
        let messages = store.messages(1, page).unwrap();
        assert_eq!(messages.len(), 2);
        assert!(messages.iter().all(|message| message.usage.is_none()));
        let conversations = store.conversations(None, "", page).unwrap();
        assert_eq!(conversations[0].usage, Usage::UNKNOWN);
    }
}
