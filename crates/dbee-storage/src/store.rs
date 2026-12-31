//! The database file and its schema migrations.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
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

pub(crate) fn storage_error(error: impl std::fmt::Display) -> Error {
    Error::Storage {
        message: error.to_string(),
    }
}
