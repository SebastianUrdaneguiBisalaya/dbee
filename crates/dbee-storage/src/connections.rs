//! Saved connections.

use std::time::Duration;
use ts_rs::TS;

use dbee_core::{AiProvider, ConnectionParams, Error, ExecutionContext, Result, SshParams};
use rusqlite::{OptionalExtension, params};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Credentials, Store, store::storage_error};

/// Identifier of a saved connection.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct ConnectionId(pub String);

/// Color that marks the environment of a connection, such as red for production.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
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

/// What a connection points at, so a change is not made in the wrong one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Environment {
    /// Live data.
    Production,
    /// Rehearsal of production.
    Staging,
    /// Local or shared development.
    Development,
}

/// The editable settings of a connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDraft {
    /// Name shown to the user.
    pub name: String,
    /// Environment mark.
    pub color: Option<EnvironmentColor>,
    /// Which environment it is, if the user said.
    #[serde(default)]
    pub environment: Option<Environment>,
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

    pub(crate) fn encode(&self) -> Result<String> {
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

/// What to do with a saved secret when saving a connection.
#[derive(Debug, Default)]
pub enum SecretChange {
    /// Leave it as it is.
    #[default]
    Keep,
    /// Save or replace it.
    Set(SecretString),
    /// Delete it.
    Remove,
}

/// The changes to the secrets of a connection.
#[derive(Debug, Default)]
pub struct SecretChanges {
    /// Database password.
    pub password: SecretChange,
    /// SSH password or key passphrase.
    pub ssh: SecretChange,
}

/// A saved connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Connection {
    /// Stable identifier.
    pub id: ConnectionId,
    /// Its settings.
    #[serde(flatten)]
    pub settings: ConnectionDraft,
    /// The provider whose models can read rows once the user allows it, or
    /// `None` in private mode. Any other provider is in private mode too,
    /// because the user was told which one it is.
    pub analysis: Option<AiProvider>,
}

fn decode(id: String, data: &str, analysis: Option<&str>) -> Result<Connection> {
    Ok(Connection {
        id: ConnectionId(id),
        settings: serde_json::from_str(data).map_err(storage_error)?,
        analysis: analysis
            .map(serde_json::from_str)
            .transpose()
            .map_err(storage_error)?,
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
        Ok(Connection {
            id,
            settings,
            analysis: None,
        })
    }

    /// Returns the connection with `id`, if it exists.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if it cannot be read.
    pub fn connection(&self, id: &ConnectionId) -> Result<Option<Connection>> {
        let found: Option<(String, Option<String>)> = self
            .database()
            .query_row(
                "SELECT data, analysis FROM connections WHERE id = ?1",
                [&id.0],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(storage_error)?;
        found
            .map(|(data, analysis)| decode(id.0.clone(), &data, analysis.as_deref()))
            .transpose()
    }

    /// Returns all connections ordered by name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn connections(&self) -> Result<Vec<Connection>> {
        let database = self.database();
        let mut statement = database
            .prepare("SELECT id, data, analysis FROM connections ORDER BY name COLLATE NOCASE, id")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(storage_error)?;
        rows.map(|row| {
            let (id, data, analysis) = row.map_err(storage_error)?;
            decode(id, &data, analysis.as_deref())
        })
        .collect()
    }

    /// Replaces the settings of a connection. If it now reaches another
    /// database it goes back to private mode, which is the one the user knows.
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
        let before = self.connection(id)?.ok_or_else(not_found)?;
        let same = before.settings.params == settings.params && before.settings.ssh == settings.ssh;
        self.database()
            .execute(
                "UPDATE connections SET name = ?2, data = ?3,
                 analysis = CASE WHEN ?4 THEN analysis END WHERE id = ?1",
                params![id.0, settings.name, data, same],
            )
            .map_err(storage_error)?;
        Ok(Connection {
            id: id.clone(),
            settings,
            analysis: before.analysis.filter(|_| same),
        })
    }

    /// Turns analysis mode on for the models of `provider`, or off with `None`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the connection does not exist, or
    /// [`Error::Storage`] if it cannot be written.
    pub fn set_analysis(&self, id: &ConnectionId, provider: Option<AiProvider>) -> Result<()> {
        let provider = provider.map(|provider| serde_json::to_string(&provider));
        let provider = provider.transpose().map_err(storage_error)?;
        let changed = self
            .database()
            .execute(
                "UPDATE connections SET analysis = ?2 WHERE id = ?1",
                params![id.0, provider],
            )
            .map_err(storage_error)?;
        if changed == 0 {
            return Err(not_found());
        }
        Ok(())
    }

    /// Creates a connection, or replaces the one with `id`, together with its
    /// secrets. A new connection is not kept if its secrets cannot be saved.
    ///
    /// # Errors
    ///
    /// Same as [`Store::create_connection`] and [`Store::update_connection`].
    pub fn save_connection(
        &self,
        id: Option<&ConnectionId>,
        settings: ConnectionDraft,
        secrets: SecretChanges,
        credentials: &Credentials,
    ) -> Result<Connection> {
        // Checked before any secret changes.
        settings.encode()?;
        let connection = match id {
            Some(id) => {
                self.connection(id)?.ok_or_else(not_found)?;
                credentials.apply(id, secrets)?;
                self.update_connection(id, settings)?
            }
            None => {
                let connection = self.create_connection(settings)?;
                if let Err(error) = credentials.apply(&connection.id, secrets) {
                    // The first failure is the one worth reporting.
                    let _ = self.delete_connection(&connection.id, credentials);
                    return Err(error);
                }
                connection
            }
        };
        Ok(connection)
    }

    /// Deletes a connection with its secrets, history, saved queries and
    /// diagram layouts.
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
        self.clear_saved_queries(id)?;
        self.clear_diagram_positions(id)?;
        self.clear_descriptions(id)?;
        self.clear_conversations(Some(id))?;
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
    #[test]
    fn secrets_follow_the_saved_connection() {
        use super::{SecretChange, SecretChanges};
        use secrecy::ExposeSecret;

        let store = Store::open_in_memory().unwrap();
        let credentials = Credentials::with_store(keyring_core::mock::Store::new().unwrap());
        let secrets = |password| SecretChanges {
            password,
            ssh: SecretChange::Keep,
        };
        let id = store
            .save_connection(
                None,
                draft("a"),
                secrets(SecretChange::Set("one".into())),
                &credentials,
            )
            .unwrap()
            .id;
        let saved = || {
            let secret = credentials.password(&id).unwrap();
            secret.map(|secret| secret.expose_secret().to_owned())
        };
        let update = |name: &str, change| {
            store.save_connection(Some(&id), draft(name), secrets(change), &credentials)
        };
        update("b", SecretChange::Keep).unwrap();
        assert_eq!(saved().as_deref(), Some("one"));
        // Invalid settings change nothing.
        assert!(update(" ", SecretChange::Remove).is_err());
        assert_eq!(saved().as_deref(), Some("one"));
        update("b", SecretChange::Remove).unwrap();
        assert_eq!(saved(), None);
    }

    use super::*;

    fn draft(name: &str) -> ConnectionDraft {
        ConnectionDraft {
            name: name.into(),
            color: Some(EnvironmentColor::Red),
            environment: Some(Environment::Production),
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
        let ask = |connection| {
            let choice = crate::AiChoice {
                provider: dbee_core::AiProvider::Groq,
                model: "m".into(),
            };
            let question = crate::NewQuestion {
                connection,
                conversation: None,
                text: Some("Hi"),
                choice: &choice,
                analysis: false,
            };
            store.begin_answer(question).unwrap().0
        };
        ask(&second.id);
        let kept = ask(&ConnectionId("other".into()));
        store.delete_connection(&second.id, &credentials).unwrap();
        let page = dbee_core::PageRequest::default();
        assert_eq!(store.conversations(None, "", page).unwrap(), [kept]);
        assert_eq!(store.connection(&second.id).unwrap(), None);
        assert!(store.delete_connection(&second.id, &credentials).is_err());
        drop(store);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn analysis_is_off_until_it_is_turned_on_and_for_that_database() {
        let store = Store::open_in_memory().unwrap();
        let saved = store.create_connection(draft("a")).unwrap();
        let mode = || store.connection(&saved.id).unwrap().unwrap().analysis;
        assert_eq!((saved.analysis, mode()), (None, None));
        let groq = Some(AiProvider::Groq);
        store.set_analysis(&saved.id, groq).unwrap();
        assert_eq!(mode(), groq);
        assert_eq!(store.connections().unwrap()[0].analysis, groq);
        let renamed = store.update_connection(&saved.id, draft("b")).unwrap();
        assert_eq!((renamed.analysis, mode()), (groq, groq));

        let mut other = draft("b");
        other.params = ConnectionParams::Sqlite {
            path: "elsewhere.db".into(),
        };
        let moved = store.update_connection(&saved.id, other).unwrap();
        assert_eq!((moved.analysis, mode()), (None, None));
        store.set_analysis(&saved.id, groq).unwrap();
        store.set_analysis(&saved.id, None).unwrap();
        assert_eq!(mode(), None);
        let unknown = ConnectionId("no".into());
        assert!(store.set_analysis(&unknown, groq).is_err());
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
        assert_eq!(old.environment, None);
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
