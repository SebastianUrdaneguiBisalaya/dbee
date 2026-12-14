//! The database files dbee created, so that they can later be removed.

use std::path::PathBuf;

use dbee_core::{ConnectionParams, Error, Result};
use rusqlite::params;

use crate::{Connection, ConnectionDraft, ConnectionId, Store, store::storage_error};

/// A database file dbee created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedFile {
    /// Connection saved for it.
    pub connection: ConnectionId,
    /// Where it is.
    pub path: PathBuf,
}

impl Store {
    /// Saves the connection to a file dbee has just created and records the
    /// file as its own, both or neither.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for settings that are incomplete or not
    /// of a file, or [`Error::Storage`] if they cannot be written.
    pub fn create_file_connection(&self, settings: ConnectionDraft) -> Result<Connection> {
        let ConnectionParams::Sqlite { path } = &settings.params else {
            return Err(Error::InvalidInput {
                message: "not a database file".into(),
            });
        };
        let path = path
            .to_str()
            .ok_or_else(|| storage_error("the path is not valid Unicode"))?
            .to_owned();
        let data = settings.encode()?;
        let id = ConnectionId(uuid::Uuid::new_v4().to_string());
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        transaction
            .execute(
                "INSERT INTO connections (id, name, data) VALUES (?1, ?2, ?3)",
                params![id.0, settings.name, data],
            )
            .map_err(storage_error)?;
        // A file removed by hand may be created again at the same path.
        transaction
            .execute(
                "INSERT OR REPLACE INTO created_files (path, connection_id) VALUES (?1, ?2)",
                params![path, id.0],
            )
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)?;
        Ok(Connection { id, settings })
    }

    /// Every file recorded, ordered by path.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn created_files(&self) -> Result<Vec<CreatedFile>> {
        let database = self.database();
        let mut statement = database
            .prepare("SELECT connection_id, path FROM created_files ORDER BY path")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok(CreatedFile {
                    connection: ConnectionId(row.get(0)?),
                    path: row.get::<_, String>(1)?.into(),
                })
            })
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::ConnectionParams;

    use crate::{ConnectionDraft, CreatedFile, Store};

    #[test]
    fn a_created_file_is_saved_and_recorded() {
        let store = Store::open_in_memory().unwrap();
        let draft = ConnectionDraft {
            name: "new".into(),
            color: None,
            environment: None,
            read_only: false,
            params: ConnectionParams::Sqlite {
                path: "/a.db".into(),
            },
            ssh: None,
            query_timeout_seconds: None,
        };
        store.create_file_connection(draft.clone()).unwrap();
        let saved = store.create_file_connection(draft).unwrap();
        let recorded = CreatedFile {
            connection: saved.id,
            path: "/a.db".into(),
        };
        assert_eq!(store.created_files().unwrap(), [recorded]);
        assert_eq!(store.connections().unwrap().len(), 2);
    }
}
