//! Server settings and the connections opened from them.

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use dbee_core::{ConnectionParams, Dialer, Driver, Error, ExecutionContext, Result, Transport};
use redis::{AsyncConnectionConfig, RedisConnectionInfo, RedisError, aio::MultiplexedConnection};
use secrecy::{ExposeSecret, SecretString};
use tokio::{net::TcpStream, sync::Mutex, task::JoinHandle};
use tokio_rustls::{TlsConnector, rustls::pki_types::ServerName};

use crate::tls;

/// Settings of a Redis server, ready to open connections.
#[derive(Clone)]
pub struct RedisConnector {
    host: String,
    port: u16,
    database: u8,
    user: Option<String>,
    password: Option<SecretString>,
    // `None` for a plain connection.
    tls: Option<TlsConnector>,
    // `None` to connect directly.
    dialer: Option<Arc<dyn Dialer>>,
    read_only: bool,
}

impl RedisConnector {
    /// Prepares the settings without connecting. With `read_only`, connections
    /// reject edits; Redis itself has no such mode to enforce it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if `params` are not for Redis or are
    /// incomplete, or [`Error::Connection`] if TLS cannot be set up.
    pub fn new(
        params: &ConnectionParams,
        password: Option<&SecretString>,
        read_only: bool,
    ) -> Result<Self> {
        params.validate()?;
        let ConnectionParams::Redis {
            host,
            port,
            database,
            user,
            tls,
            root_certificate,
        } = params
        else {
            return Err(Error::InvalidInput {
                message: "not a Redis connection".into(),
            });
        };
        Ok(Self {
            host: host.clone(),
            port: *port,
            database: *database,
            user: user.clone(),
            password: password.cloned(),
            tls: tls
                .then(|| tls::connector(root_certificate.as_deref()))
                .transpose()?,
            dialer: None,
            read_only,
        })
    }

    /// Selects another logical database for the connections opened next.
    #[must_use]
    pub fn database(mut self, database: u8) -> Self {
        self.database = database;
        self
    }

    /// Reaches the server through `dialer`, such as an SSH tunnel. The host and
    /// port are then resolved on its far side.
    #[must_use]
    pub fn through(mut self, dialer: Arc<dyn Dialer>) -> Self {
        self.dialer = Some(dialer);
        self
    }

    /// Opens a connection, logs in and selects the database.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the server is unreachable or rejects the
    /// login, TLS or database, [`Error::Cancelled`] or [`Error::Timeout`].
    pub async fn connect(&self, context: &ExecutionContext) -> Result<RedisDriver> {
        context.run(self.open()).await
    }

    async fn open(&self) -> Result<RedisDriver> {
        let stream: Box<dyn Transport> = match &self.dialer {
            Some(dialer) => dialer.clone().dial(self.host.clone(), self.port).await?,
            None => Box::new(
                TcpStream::connect((self.host.as_str(), self.port))
                    .await
                    .map_err(unreachable)?,
            ),
        };
        let stream: Box<dyn Transport> = match &self.tls {
            None => stream,
            Some(tls) => {
                let name = ServerName::try_from(self.host.clone()).map_err(unreachable)?;
                Box::new(tls.connect(name, stream).await.map_err(unreachable)?)
            }
        };
        let mut login = RedisConnectionInfo::default().set_db(self.database.into());
        if let Some(user) = &self.user {
            login = login.set_username(user);
        }
        if let Some(password) = &self.password {
            login = login.set_password(password.expose_secret());
        }
        // The library's own time limit is short; `ExecutionContext` rules.
        let config = AsyncConnectionConfig::new().set_response_timeout(None);
        let (connection, driver) = MultiplexedConnection::new_with_config(&login, stream, config)
            .await
            .map_err(unreachable)?;
        Ok(RedisDriver {
            read_only: self.read_only,
            link: Mutex::new(Some((connection, tokio::spawn(driver)))),
        })
    }
}

/// One connection to a logical database of a Redis server.
pub struct RedisDriver {
    pub(crate) read_only: bool,
    // The task drives the socket. `None` once closed.
    link: Mutex<Option<(MultiplexedConnection, JoinHandle<()>)>>,
}

impl RedisDriver {
    // Clones share the socket, so requests need not wait for each other.
    pub(crate) async fn connection(&self) -> Result<MultiplexedConnection> {
        let link = self.link.lock().await;
        let (connection, _) = link.as_ref().ok_or_else(|| Error::Connection {
            message: "the connection is closed".into(),
        })?;
        Ok(connection.clone())
    }
}

impl RedisDriver {
    /// How many logical databases the server has, or `None` if it does not say,
    /// as managed servers that forbid `CONFIG`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`], [`Error::Cancelled`] or
    /// [`Error::Timeout`].
    pub async fn databases(&self, context: &ExecutionContext) -> Result<Option<u32>> {
        let mut connection = self.connection().await?;
        let answer = context
            .run(async {
                redis::cmd("CONFIG")
                    .arg("GET")
                    .arg("databases")
                    .query_async::<HashMap<String, String>>(&mut connection)
                    .await
                    .map_err(connection_error)
            })
            .await;
        match answer {
            Ok(settings) => Ok(settings
                .get("databases")
                .and_then(|count| count.parse().ok())),
            Err(Error::Query { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

#[async_trait]
impl Driver for RedisDriver {
    async fn ping(&self, context: &ExecutionContext) -> Result<()> {
        let mut connection = self.connection().await?;
        context
            .run(async {
                redis::cmd("PING")
                    .query_async::<()>(&mut connection)
                    .await
                    .map_err(connection_error)
            })
            .await
    }

    async fn close(&self) -> Result<()> {
        if let Some((connection, task)) = self.link.lock().await.take() {
            drop(connection);
            // Dropping the task closes the socket.
            task.abort();
            let _ = task.await;
        }
        Ok(())
    }
}

fn unreachable(error: impl std::fmt::Display) -> Error {
    Error::Connection {
        message: error.to_string(),
    }
}

// An error reply means the server refused, not that the link failed.
pub(crate) fn connection_error(error: RedisError) -> Error {
    match error.code() {
        Some(code) if !matches!(code, "WRONGPASS" | "NOAUTH") => Error::Query {
            code: Some(code.to_owned()),
            message: error.to_string(),
        },
        _ => unreachable(error),
    }
}

// These need the servers from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Driver, Error, ExecutionContext};

    use super::{RedisConnector, RedisDriver};

    // Written by the PostgreSQL container, which signs both servers.
    const AUTHORITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/dev-certs/ca.crt");

    fn params(host: &str, tls: bool, root: Option<&str>, user: Option<&str>) -> ConnectionParams {
        ConnectionParams::Redis {
            host: host.into(),
            port: if tls { 56380 } else { 56379 },
            database: 0,
            user: user.map(Into::into),
            tls,
            root_certificate: root.map(Into::into),
        }
    }

    async fn connect(params: &ConnectionParams, password: &str) -> dbee_core::Result<RedisDriver> {
        RedisConnector::new(params, Some(&password.into()), false)?
            .connect(&ExecutionContext::default())
            .await
    }

    // Number of the database the connection is using.
    async fn selected(driver: &RedisDriver) -> String {
        let mut connection = driver.connection().await.unwrap();
        let info: String = redis::cmd("CLIENT")
            .arg("INFO")
            .query_async(&mut connection)
            .await
            .unwrap();
        info.split(' ')
            .find_map(|field| field.strip_prefix("db="))
            .unwrap()
            .into()
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn connects_with_and_without_tls() {
        let context = ExecutionContext::default();
        for params in [
            params("localhost", false, None, None),
            params("localhost", true, Some(AUTHORITY), None),
        ] {
            let driver = connect(&params, "dbee").await.unwrap();
            driver.ping(&context).await.unwrap();
            driver.close().await.unwrap();
            driver.close().await.unwrap();
            assert!(driver.ping(&context).await.is_err());
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn selects_the_database() {
        let params = params("localhost", false, None, None);
        let first = connect(&params, "dbee").await.unwrap();
        assert_eq!(selected(&first).await, "0");
        let connector = RedisConnector::new(&params, Some(&"dbee".into()), false).unwrap();
        let context = ExecutionContext::default();
        let third = connector
            .clone()
            .database(3)
            .connect(&context)
            .await
            .unwrap();
        assert_eq!(selected(&third).await, "3");
        let missing = connector.database(200).connect(&context).await;
        assert!(matches!(missing, Err(Error::Connection { .. })));
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn counts_the_databases_unless_forbidden() {
        let context = ExecutionContext::default();
        let admin = connect(&params("localhost", false, None, None), "dbee")
            .await
            .unwrap();
        assert_eq!(admin.databases(&context).await, Ok(Some(16)));
        let mut connection = admin.connection().await.unwrap();
        redis::cmd("ACL")
            .arg(&[
                "SETUSER", "counter", "reset", "on", ">pw", "+@all", "-config",
            ])
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
        let limited = connect(&params("localhost", false, None, Some("counter")), "pw")
            .await
            .unwrap();
        assert_eq!(limited.databases(&context).await, Ok(None));
        redis::cmd("ACL")
            .arg(&["DELUSER", "counter"])
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn bad_logins_and_certificates_are_refused() {
        for (params, password) in [
            (params("localhost", false, None, None), "wrong"),
            (params("localhost", false, None, Some("nobody")), "dbee"),
            // The test server's authority is private.
            (params("localhost", true, None, None), "dbee"),
            // Its certificate only names `localhost`.
            (params("127.0.0.1", true, Some(AUTHORITY), None), "dbee"),
        ] {
            let outcome = connect(&params, password).await;
            assert!(
                matches!(outcome, Err(Error::Connection { .. })),
                "{params:?}"
            );
        }
    }
}
