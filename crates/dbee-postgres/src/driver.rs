//! Server settings and the sessions opened from them.

use std::future::Future;

use async_trait::async_trait;
use dbee_core::{
    ConnectionParams, Driver, Error, ExecutionContext, Result, TableRef, TableStructure,
    TableSummary, TlsMode,
};
use secrecy::{ExposeSecret, SecretString};
use tokio::{
    sync::{Mutex, MutexGuard},
    task::JoinHandle,
};
use tokio_postgres::{Client, Config, config::SslMode};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{
    error::{connection_error, query_error},
    schema, tls,
};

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
            root_certificate,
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
            tls: tls::connector(*mode, root_certificate.as_deref())?,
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
                    client: Mutex::new(Some(client)),
                    task: Mutex::new(Some(task)),
                    tls: self.tls.clone(),
                })
            })
            .await
    }
}

/// One session on a PostgreSQL server.
pub struct PostgresDriver {
    // Both are `None` once closed. One request at a time uses the client, so a
    // cancellation can only hit the request that asked for it.
    client: Mutex<Option<Client>>,
    task: Mutex<Option<JoinHandle<()>>>,
    // Cancelling opens a second connection.
    tls: MakeRustlsConnect,
}

impl PostgresDriver {
    /// Lists the databases that accept connections. Exploring another one needs
    /// a session connected to it.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn list_databases(&self, context: &ExecutionContext) -> Result<Vec<String>> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::list_databases(open(&client)?))
            .await
    }

    /// Lists the schemas of this database, except PostgreSQL's own.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn list_schemas(&self, context: &ExecutionContext) -> Result<Vec<String>> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::list_schemas(open(&client)?))
            .await
    }

    /// Lists tables and views of every schema.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::list_tables(open(&client)?))
            .await
    }

    /// Describes the columns, indexes and foreign keys of a table or view.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if it does not exist, or fails if it
    /// cannot be read within `context`.
    pub async fn describe_table(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<TableStructure> {
        let client = self.client(context).await?;
        self.supervise(
            &client,
            context,
            schema::describe_table(open(&client)?, table),
        )
        .await?
        .ok_or_else(|| Error::InvalidInput {
            message: "table does not exist".into(),
        })
    }

    // Waits for the session to be free, within the limits of `context`.
    async fn client(&self, context: &ExecutionContext) -> Result<MutexGuard<'_, Option<Client>>> {
        context.run(async { Ok(self.client.lock().await) }).await
    }

    // Runs a request and, if it is cancelled or times out, tells the server to
    // stop it. Dropping the future alone would leave it running there.
    async fn supervise<T>(
        &self,
        client: &Option<Client>,
        context: &ExecutionContext,
        request: impl Future<Output = std::result::Result<T, tokio_postgres::Error>>,
    ) -> Result<T> {
        let client = open(client)?;
        let outcome = context
            .run(async { request.await.map_err(query_error) })
            .await;
        if matches!(outcome, Err(Error::Cancelled | Error::Timeout)) {
            // Best effort: the caller already has its answer.
            let _ = client.cancel_token().cancel_query(self.tls.clone()).await;
        }
        outcome
    }
}

fn open(client: &Option<Client>) -> Result<&Client> {
    client.as_ref().ok_or_else(|| Error::Connection {
        message: "the connection is closed".into(),
    })
}

#[async_trait]
impl Driver for PostgresDriver {
    async fn ping(&self, context: &ExecutionContext) -> Result<()> {
        let client = self.client(context).await?;
        let request = open(&client)?.simple_query("");
        self.supervise(&client, context, request).await?;
        Ok(())
    }

    async fn close(&self) -> Result<()> {
        // Dropping the client tells the server goodbye and ends the task.
        drop(self.client.lock().await.take());
        if let Some(task) = self.task.lock().await.take() {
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
    use dbee_core::{
        ConnectionParams, Driver, Error, ExecutionContext, TableKind, TableRef, TlsMode,
    };
    use secrecy::SecretString;

    use super::{PostgresConnector, PostgresDriver};

    // Written by the server container when it starts.
    const AUTHORITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/dev-certs/ca.crt");

    async fn connect_to(
        host: &str,
        tls: TlsMode,
        root_certificate: Option<&str>,
        password: &str,
    ) -> dbee_core::Result<PostgresDriver> {
        let params = ConnectionParams::Postgres {
            host: host.into(),
            port: 55432,
            database: "postgres".into(),
            user: "postgres".into(),
            tls,
            root_certificate: root_certificate.map(Into::into),
        };
        PostgresConnector::new(&params, Some(&SecretString::from(password)))?
            .connect(&ExecutionContext::default())
            .await
    }

    async fn connect(tls: TlsMode, password: &str) -> dbee_core::Result<PostgresDriver> {
        connect_to("localhost", tls, None, password).await
    }

    async fn encrypted(driver: &PostgresDriver) -> bool {
        let client = driver.client.lock().await;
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

        // The test server's authority is private.
        let Err(Error::Connection { message }) = connect(TlsMode::VerifyFull, "dbee").await else {
            panic!("an untrusted certificate must fail");
        };
        assert!(message.to_lowercase().contains("certificate"), "{message}");
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn private_authority_is_verified_including_the_host_name() {
        let trusted = connect_to("localhost", TlsMode::VerifyFull, Some(AUTHORITY), "dbee")
            .await
            .unwrap();
        assert!(encrypted(&trusted).await);
        trusted.close().await.unwrap();

        // Same server, but its certificate only names `localhost`.
        let other_name =
            connect_to("127.0.0.1", TlsMode::VerifyFull, Some(AUTHORITY), "dbee").await;
        assert!(matches!(other_name, Err(Error::Connection { .. })));

        let not_pem = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let unusable = connect_to("localhost", TlsMode::VerifyFull, Some(not_pem), "dbee").await;
        assert!(matches!(unusable, Err(Error::Connection { .. })));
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

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn explores_schemas_tables_and_relations() {
        let driver = connect(TlsMode::Prefer, "dbee").await.unwrap();
        let context = ExecutionContext::default();
        driver
            .client
            .lock()
            .await
            .as_ref()
            .unwrap()
            .batch_execute(
                r#"DROP SCHEMA IF EXISTS "Explore" CASCADE;
                CREATE SCHEMA "Explore";
                CREATE TABLE "Explore".author (
                    id bigint, region int, name varchar(40) NOT NULL DEFAULT 'x',
                    PRIMARY KEY (region, id)
                );
                CREATE TABLE "Explore"."Book" (
                    a_region int, a_id bigint, title text,
                    CONSTRAINT written_by FOREIGN KEY (a_region, a_id) REFERENCES "Explore".author
                );
                CREATE UNIQUE INDEX by_title ON "Explore"."Book" (lower(title), a_id) INCLUDE (a_region);
                CREATE MATERIALIZED VIEW "Explore".names AS SELECT name FROM "Explore".author;"#,
            )
            .await
            .unwrap();

        assert!(
            driver
                .list_databases(&context)
                .await
                .unwrap()
                .contains(&"postgres".into())
        );
        assert!(
            driver
                .list_schemas(&context)
                .await
                .unwrap()
                .contains(&"Explore".into())
        );
        let tables = driver.list_tables(&context).await.unwrap();
        let found: Vec<_> = tables
            .iter()
            .filter(|entry| entry.table.schema.as_deref() == Some("Explore"))
            .map(|entry| (entry.table.name.as_str(), entry.kind))
            .collect();
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found.contains(&("names", TableKind::View)));

        let table = |name: &str| TableRef {
            schema: Some("Explore".into()),
            name: name.into(),
        };
        let author = driver
            .describe_table(&table("author"), &context)
            .await
            .unwrap();
        let columns: Vec<_> = author
            .columns
            .iter()
            .map(|c| (c.name.as_str(), c.primary_key_position, c.nullable))
            .collect();
        assert_eq!(
            columns,
            [
                ("id", Some(2), false),
                ("region", Some(1), false),
                ("name", None, false)
            ]
        );
        assert_eq!(author.columns[2].type_name, "character varying(40)");
        assert!(
            author.columns[2]
                .default
                .as_deref()
                .unwrap()
                .starts_with("'x'")
        );

        let book = driver
            .describe_table(&table("Book"), &context)
            .await
            .unwrap();
        assert_eq!(book.indexes[0].columns, ["lower(title)", "a_id"]);
        assert!(book.indexes[0].unique && !book.indexes[0].primary);
        let key = &book.foreign_keys[0];
        assert_eq!(key.name.as_deref(), Some("written_by"));
        assert_eq!(key.columns, ["a_region", "a_id"]);
        assert_eq!(key.referenced_table, table("author"));
        assert_eq!(key.referenced_columns, ["region", "id"]);

        let missing = driver.describe_table(&table("nope"), &context).await;
        assert!(matches!(missing, Err(Error::InvalidInput { .. })));
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn timeout_stops_the_statement_on_the_server() {
        let driver = connect(TlsMode::Require, "dbee").await.unwrap();
        let short = ExecutionContext {
            timeout: std::time::Duration::from_millis(200),
            ..ExecutionContext::default()
        };
        {
            let client = driver.client(&short).await.unwrap();
            let request = client
                .as_ref()
                .unwrap()
                .batch_execute("SELECT pg_sleep(60)");
            assert_eq!(
                driver.supervise(&client, &short, request).await,
                Err(Error::Timeout)
            );
        }
        // Answers only if the server really stopped sleeping.
        let patient = ExecutionContext {
            timeout: std::time::Duration::from_secs(5),
            ..ExecutionContext::default()
        };
        driver.ping(&patient).await.unwrap();
        driver.close().await.unwrap();
    }
}
