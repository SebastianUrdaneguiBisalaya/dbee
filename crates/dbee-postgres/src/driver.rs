//! Server settings and the sessions opened from them.

use async_trait::async_trait;
use dbee_core::{ConnectionParams, Driver, Error, ExecutionContext, Result, TlsMode};
use secrecy::{ExposeSecret, SecretString};
use tokio::{sync::RwLock, task::JoinHandle};
use tokio_postgres::{Client, Config, config::SslMode};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{error::connection_error, tls};

/// Settings of a PostgreSQL server, ready to open sessions.
#[derive(Clone)]
pub struct PostgresConnector {
    // Holds the password; its `Debug` output hides it.
    config: Config,
    tls: MakeRustlsConnect,
}

impl PostgresConnector {
    /// Prepares the settings without connecting.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if `params` are not for PostgreSQL or are
    /// incomplete, or [`Error::Connection`] if TLS cannot be set up.
    pub fn new(params: &ConnectionParams, password: Option<&SecretString>) -> Result<Self> {
        params.validate()?;
        let ConnectionParams::Postgres {
            host,
            port,
            database,
            user,
            tls: mode,
        } = params
        else {
            return Err(Error::InvalidInput {
                message: "not a PostgreSQL connection".into(),
            });
        };
        let mut config = Config::new();
        config
            .host(host)
            .port(*port)
            .application_name("dbee")
            .ssl_mode(match mode {
                TlsMode::Disable => SslMode::Disable,
                TlsMode::Prefer => SslMode::Prefer,
                TlsMode::Require | TlsMode::VerifyFull => SslMode::Require,
            });
        // Left unset, the client applies PostgreSQL's own defaults.
        if !user.is_empty() {
            config.user(user);
        }
        if !database.is_empty() {
            config.dbname(database);
        }
        if let Some(password) = password {
            config.password(password.expose_secret());
        }
        Ok(Self {
            config,
            tls: tls::connector(*mode)?,
        })
    }

    /// Opens a new session, independent of any other.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the server is unreachable or rejects the
    /// login or TLS, [`Error::Cancelled`] or [`Error::Timeout`].
    pub async fn connect(&self, context: &ExecutionContext) -> Result<PostgresDriver> {
        context
            .run(async {
                let (client, connection) = self
                    .config
                    .connect(self.tls.clone())
                    .await
                    .map_err(connection_error)?;
                // Drives the socket until the client is dropped. A failure also
                // surfaces in the next request, so it is not reported here.
                let task = tokio::spawn(async move {
                    let _ = connection.await;
                });
                Ok(PostgresDriver {
                    client: RwLock::new(Some(client)),
                    task: RwLock::new(Some(task)),
                })
            })
            .await
    }
}

/// One session on a PostgreSQL server.
pub struct PostgresDriver {
    // Both are `None` once closed.
    client: RwLock<Option<Client>>,
    task: RwLock<Option<JoinHandle<()>>>,
}

#[async_trait]
impl Driver for PostgresDriver {
    async fn ping(&self, context: &ExecutionContext) -> Result<()> {
        context
            .run(async {
                let client = self.client.read().await;
                let client = client.as_ref().ok_or_else(|| Error::Connection {
                    message: "the connection is closed".into(),
                })?;
                client.simple_query("").await.map_err(connection_error)?;
                Ok(())
            })
            .await
    }

    async fn close(&self) -> Result<()> {
        // Dropping the client tells the server goodbye and ends the task.
        drop(self.client.write().await.take());
        if let Some(task) = self.task.write().await.take() {
            task.await.map_err(|error| Error::Connection {
                message: error.to_string(),
            })?;
        }
        Ok(())
    }
}

// These need the server from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Driver, Error, ExecutionContext, TlsMode};
    use secrecy::SecretString;

    use super::{PostgresConnector, PostgresDriver};

    async fn connect(tls: TlsMode, password: &str) -> dbee_core::Result<PostgresDriver> {
        let params = ConnectionParams::Postgres {
            host: "localhost".into(),
            port: 55432,
            database: "postgres".into(),
            user: "postgres".into(),
            tls,
        };
        PostgresConnector::new(&params, Some(&SecretString::from(password)))?
            .connect(&ExecutionContext::default())
            .await
    }

    async fn encrypted(driver: &PostgresDriver) -> bool {
        let client = driver.client.read().await;
        client
            .as_ref()
            .unwrap()
            .query_one(
                "SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
                &[],
            )
            .await
            .unwrap()
            .get(0)
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn tls_modes_control_encryption() {
        for (mode, expected) in [
            (TlsMode::Disable, false),
            (TlsMode::Prefer, true),
            (TlsMode::Require, true),
        ] {
            let driver = connect(mode, "dbee").await.unwrap();
            assert_eq!(encrypted(&driver).await, expected, "{mode:?}");
            driver.close().await.unwrap();
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn failures_are_explained() {
        let Err(Error::Connection { message }) = connect(TlsMode::Disable, "wrong").await else {
            panic!("a wrong password must fail");
        };
        assert!(
            message.contains("password authentication failed"),
            "{message}"
        );

        // The test server's certificate is self-signed.
        let Err(Error::Connection { message }) = connect(TlsMode::VerifyFull, "dbee").await else {
            panic!("an untrusted certificate must fail");
        };
        assert!(message.to_lowercase().contains("certificate"), "{message}");
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn sessions_close_independently() {
        let context = ExecutionContext::default();
        let first = connect(TlsMode::Prefer, "dbee").await.unwrap();
        let second = connect(TlsMode::Prefer, "dbee").await.unwrap();
        first.close().await.unwrap();
        first.close().await.unwrap();
        assert!(first.ping(&context).await.is_err());
        second.ping(&context).await.unwrap();
        second.close().await.unwrap();
    }
}
