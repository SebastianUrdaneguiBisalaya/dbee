//! Saved connections.

use std::time::Duration;

use dbee_core::{ConnectionParams, Error, ExecutionContext, Result, SshParams};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Credentials, Store, store::storage_error};

/// Identifier of a saved connection.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConnectionId(pub String);

/// Color that marks the environment of a connection, such as red for production.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentColor {
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
}

/// The editable settings of a connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDraft {
    /// Name shown to the user.
    pub name: String,
    /// Environment mark.
    pub color: Option<EnvironmentColor>,
    /// Whether writes must be rejected.
    pub read_only: bool,
    /// Where and how to connect.
    pub params: ConnectionParams,
    /// SSH server to go through to reach it.
    #[serde(default)]
    pub ssh: Option<SshParams>,
    /// Longest a query may run, in seconds. `None` means no limit.
    #[serde(default = "default_query_timeout")]
    pub query_timeout_seconds: Option<u32>,
}

/// The query timeout of a connection that does not choose one.
pub(crate) fn default_query_timeout() -> Option<u32> {
    u32::try_from(ExecutionContext::DEFAULT_TIMEOUT.as_secs()).ok()
}

impl ConnectionDraft {
    /// Limits under which to run a query on this connection. Connecting and
    /// other internal work should keep the default limit.
    pub fn query_context(&self) -> ExecutionContext {
        ExecutionContext::with_timeout(
            self.query_timeout_seconds
                .map(|seconds| Duration::from_secs(seconds.into())),
        )
    }

    fn encode(&self) -> Result<String> {
        if self.name.trim().is_empty() {
            return Err(Error::InvalidInput {
                message: "name is required".into(),
            });
        }
        if self.query_timeout_seconds == Some(0) {
            return Err(Error::InvalidInput {
                message: "the query timeout must be at least one second".into(),
            });
        }
        self.params.validate()?;
        if let Some(ssh) = &self.ssh {
            if matches!(self.params, ConnectionParams::Sqlite { .. }) {
                return Err(Error::InvalidInput {
                    message: "a SQLite file cannot be reached through SSH".into(),
                });
            }
            ssh.validate()?;
        }
        serde_json::to_string(self).map_err(storage_error)
    }
}

/// A saved connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Connection {
    /// Stable identifier.
    pub id: ConnectionId,
    /// Its settings.
    #[serde(flatten)]
    pub settings: ConnectionDraft,
}

fn decode(id: String, data: &str) -> Result<Connection> {
    Ok(Connection {
        id: ConnectionId(id),
        settings: serde_json::from_str(data).map_err(storage_error)?,
    })
}

fn not_found() -> Error {
    Error::InvalidInput {
        message: "connection does not exist".into(),
    }
}

impl Store {
    /// Saves a new connection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for incomplete settings, or
    /// [`Error::Storage`] if it cannot be written.
    pub fn create_connection(&self, settings: ConnectionDraft) -> Result<Connection> {
        let data = settings.encode()?;
        let id = ConnectionId(Uuid::new_v4().to_string());
        self.database()
            .execute(
                "INSERT INTO connections (id, name, data) VALUES (?1, ?2, ?3)",
                params![id.0, settings.name, data],
            )
            .map_err(storage_error)?;
        Ok(Connection { id, settings })
    }

    /// Returns the connection with `id`, if it exists.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if it cannot be read.
    pub fn connection(&self, id: &ConnectionId) -> Result<Option<Connection>> {
        let data: Option<String> = self
            .database()
            .query_row(
                "SELECT data FROM connections WHERE id = ?1",
                [&id.0],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        data.map(|data| decode(id.0.clone(), &data)).transpose()
    }

    /// Returns all connections ordered by name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn connections(&self) -> Result<Vec<Connection>> {
        let database = self.database();
        let mut statement = database
            .prepare("SELECT id, data FROM connections ORDER BY name COLLATE NOCASE, id")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(storage_error)?;
        rows.map(|row| {
            let (id, data) = row.map_err(storage_error)?;
            decode(id, &data)
        })
        .collect()
    }

    /// Replaces the settings of a connection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it does not exist or the settings are
    /// incomplete, or [`Error::Storage`] if it cannot be written.
    pub fn update_connection(
        &self,
        id: &ConnectionId,
        settings: ConnectionDraft,
    ) -> Result<Connection> {
        let data = settings.encode()?;
        let changed = self
            .database()
            .execute(
                "UPDATE connections SET name = ?2, data = ?3 WHERE id = ?1",
                params![id.0, settings.name, data],
            )
            .map_err(storage_error)?;
        if changed == 0 {
            return Err(not_found());
        }
        Ok(Connection {
            id: id.clone(),
            settings,
        })
    }

    /// Deletes a connection with its secrets and history.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it does not exist, or
    /// [`Error::Storage`] if it or its secrets cannot be deleted.
    pub fn delete_connection(&self, id: &ConnectionId, credentials: &Credentials) -> Result<()> {
        // Secrets go first: a failure leaves a connection that can be retried,
        // never an orphaned secret.
        credentials.delete_password(id)?;
        credentials.delete_ssh_secret(id)?;
        self.clear_history(Some(id))?;
        let changed = self
            .database()
            .execute("DELETE FROM connections WHERE id = ?1", [&id.0])
            .map_err(storage_error)?;
        if changed == 0 {
            return Err(not_found());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(name: &str) -> ConnectionDraft {
        ConnectionDraft {
            name: name.into(),
            color: Some(EnvironmentColor::Red),
            read_only: true,
            params: ConnectionParams::Sqlite {
                path: "app.db".into(),
            },
            ssh: None,
            query_timeout_seconds: None,
        }
    }

    #[test]
    fn connections_survive_reopening() {
        let path = std::env::temp_dir().join(format!("dbee-test-{}.db", Uuid::new_v4()));
        let store = Store::open(&path).unwrap();
        let first = store.create_connection(draft("b")).unwrap();
        let second = store.create_connection(draft("A")).unwrap();
        let renamed = store.update_connection(&first.id, draft("c")).unwrap();
        drop(store);

        let store = Store::open(&path).unwrap();
        assert_eq!(store.connections().unwrap(), [second.clone(), renamed]);
        let credentials = Credentials::with_store(keyring_core::mock::Store::new().unwrap());
        store.delete_connection(&second.id, &credentials).unwrap();
        assert_eq!(store.connection(&second.id).unwrap(), None);
        assert!(store.delete_connection(&second.id, &credentials).is_err());
        drop(store);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn passwords_sent_by_a_caller_are_not_stored() {
        let json = r#"{"name":"p","color":null,"readOnly":false,"password":"hunter2",
            "params":{"kind":"postgres","host":"localhost","port":5432,"database":"d",
            "user":"u","tls":"prefer","password":"hunter2"}}"#;
        let store = Store::open_in_memory().unwrap();
        store
            .create_connection(serde_json::from_str(json).unwrap())
            .unwrap();
        let data: String = store
            .database()
            .query_row("SELECT data FROM connections", [], |row| row.get(0))
            .unwrap();
        assert!(!data.contains("hunter2"));
    }

    #[test]
    fn query_timeout_defaults_and_can_be_unlimited() {
        // Saved before the setting existed.
        let old = r#"{"name":"o","color":null,"readOnly":false,
            "params":{"kind":"sqlite","path":"a.db"}}"#;
        let old: ConnectionDraft = serde_json::from_str(old).unwrap();
        assert_eq!(
            old.query_context().timeout,
            ExecutionContext::DEFAULT_TIMEOUT
        );

        let store = Store::open_in_memory().unwrap();
        let saved = store.create_connection(draft("unlimited")).unwrap();
        let loaded = store.connection(&saved.id).unwrap().unwrap().settings;
        assert_eq!(loaded.query_timeout_seconds, None);
        assert_eq!(loaded.query_context().timeout, Duration::MAX);

        let mut zero = draft("zero");
        zero.query_timeout_seconds = Some(0);
        assert!(store.create_connection(zero).is_err());
    }

    #[test]
    fn incomplete_settings_are_rejected() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.create_connection(draft("  ")).is_err());
        assert!(store.connections().unwrap().is_empty());
    }
}
