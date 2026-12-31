//! Server settings and the sessions opened from them.

use std::{future::Future, path::Path, sync::Arc};

use async_trait::async_trait;
use dbee_core::{
    ChangeSet, Column, ConnectionParams, DescriptionChange, Dialer, Driver, Error,
    ExecutionContext, Metadata, PageRequest, ReferencingKey, Result, ResultPage, SqlDialect,
    SqlDriver, TableRef, TableStructure, TableSummary, TlsMode, TransactionState, Transport, Value,
};
use dbee_core::{
    CsvImport, ExportFile, ExportFormat, ExportSource, ImportRows, PlannedStatement, SchemaDiagram,
    TableQuery,
};
use futures_util::future::join_all;
use secrecy::{ExposeSecret, SecretString};
use tokio::{
    sync::{Mutex, MutexGuard},
    task::JoinHandle,
};
use tokio_postgres::{Client, Config, Statement, config::SslMode, tls::MakeTlsConnect};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{
    changes,
    error::{connection_error, query_error},
    execute, schema, tls,
};

/// Settings of a PostgreSQL server, ready to open sessions.
#[derive(Clone)]
pub struct PostgresConnector {
    // Holds the password; its `Debug` output hides it.
    config: Config,
    tls: MakeRustlsConnect,
    read_only: bool,
    route: Route,
}

// How to reach the server.
#[derive(Clone)]
struct Route {
    host: String,
    port: u16,
    // `None` to connect directly.
    dialer: Option<Arc<dyn Dialer>>,
}

impl PostgresConnector {
    /// Prepares the settings without connecting. With `read_only`, sessions
    /// only accept queries and transaction control, run in read-only
    /// transactions so the server also rejects writes made by functions.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if `params` are not for PostgreSQL or are
    /// incomplete, or [`Error::Connection`] if TLS cannot be set up.
    pub fn new(
        params: &ConnectionParams,
        password: Option<&SecretString>,
        read_only: bool,
    ) -> Result<Self> {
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
            read_only,
            route: Route {
                host: host.clone(),
                port: *port,
                dialer: None,
            },
        })
    }

    /// Reaches the server through `dialer`, such as an SSH tunnel. The host and
    /// port are then resolved on its far side.
    #[must_use]
    pub fn through(mut self, dialer: Arc<dyn Dialer>) -> Self {
        self.route.dialer = Some(dialer);
        self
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
                // The spawned task drives the socket until the client is
                // dropped. A failure also surfaces in the next request, so it
                // is not reported there.
                let (client, task) = match &self.route.dialer {
                    None => {
                        let (client, connection) =
                            self.connect_directly().await.map_err(connection_error)?;
                        let task = tokio::spawn(async move {
                            let _ = connection.await;
                        });
                        (client, task)
                    }
                    Some(dialer) => {
                        let host = self.route.host.clone();
                        let stream = dialer.clone().dial(host, self.route.port).await?;
                        let tls = tls_for(&self.tls, &self.route.host);
                        let (client, connection) = self
                            .config
                            .connect_raw(stream, tls)
                            .await
                            .map_err(connection_error)?;
                        let task = tokio::spawn(async move {
                            let _ = connection.await;
                        });
                        (client, task)
                    }
                };
                Ok(PostgresDriver {
                    client: Mutex::new(Some(client)),
                    task: Mutex::new(Some(task)),
                    tls: self.tls.clone(),
                    read_only: self.read_only,
                    route: self.route.clone(),
                })
            })
            .await
    }
}

impl PostgresConnector {
    // The client reports the failure of the last address it tries, so for a
    // name such as `localhost` a refused `::1` would hide a wrong password.
    async fn connect_directly(&self) -> std::result::Result<Session, tokio_postgres::Error> {
        let host = self.route.host.as_str();
        // A path is a Unix socket, and an unknown name is left to the client.
        let addresses = match tokio::net::lookup_host((host, self.route.port)).await {
            Ok(addresses) if !host.starts_with('/') => addresses.collect(),
            _ => Vec::new(),
        };
        let mut failure = None;
        for address in addresses {
            let mut config = self.config.clone();
            // The host name is still the one TLS verifies.
            config.hostaddr(address.ip());
            match config.connect(self.tls.clone()).await {
                Ok(session) => return Ok(session),
                // The server answered, so no other address would do better.
                Err(error) if error.as_db_error().is_some() => return Err(error),
                Err(error) => {
                    if failure.is_none() || !unreachable(&error) {
                        failure = Some(error);
                    }
                }
            }
        }
        match failure {
            Some(error) => Err(error),
            None => self.config.connect(self.tls.clone()).await,
        }
    }
}

// Whether nothing was reached at an address.
fn unreachable(error: &tokio_postgres::Error) -> bool {
    use std::{error::Error as _, io::ErrorKind};

    error
        .source()
        .and_then(|cause| cause.downcast_ref::<std::io::Error>())
        .is_some_and(|cause| {
            matches!(
                cause.kind(),
                ErrorKind::ConnectionRefused
                    | ErrorKind::AddrNotAvailable
                    | ErrorKind::HostUnreachable
                    | ErrorKind::NetworkUnreachable
            )
        })
}

type Session = (
    Client,
    tokio_postgres::Connection<
        tokio_postgres::Socket,
        <MakeRustlsConnect as MakeTlsConnect<tokio_postgres::Socket>>::Stream,
    >,
);

/// One session on a PostgreSQL server.
pub struct PostgresDriver {
    // Both are `None` once closed. One request at a time uses the client, so a
    // cancellation can only hit the request that asked for it.
    client: Mutex<Option<Client>>,
    task: Mutex<Option<JoinHandle<()>>>,
    // Cancelling opens a second connection.
    tls: MakeRustlsConnect,
    read_only: bool,
    route: Route,
}

impl PostgresDriver {
    /// Runs a generated read-only query and reads one page of it.
    async fn select_plan(
        &self,
        plan: &PlannedStatement,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let guard = self.client(context).await?;
        let client = open(&guard)?;
        // Describes the columns of the result.
        let statement = self
            .supervise(&guard, context, client.prepare(&plan.sql))
            .await?;
        let setup = ExecutionContext::default();
        let scope = self
            .supervise(&guard, &setup, execute::begin(client))
            .await?;
        let outcome = self
            .supervise(
                &guard,
                context,
                execute::select(client, plan, &statement, page),
            )
            .await;
        let mut ended = execute::end(client, scope, outcome.is_ok()).await;
        // A late cancellation can hit the clean-up instead of the query.
        if ended.is_err() && outcome.is_err() {
            ended = execute::end(client, scope, false).await;
        }
        let result = outcome?;
        ended.map_err(query_error)?;
        Ok(result)
    }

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

    /// The schema that unqualified names resolve to, or `None` when no schema
    /// of the search path exists.
    ///
    /// # Errors
    ///
    /// Fails if the setting cannot be read within `context`.
    pub async fn current_schema(&self, context: &ExecutionContext) -> Result<Option<String>> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::current_schema(open(&client)?))
            .await
    }

    /// Makes unqualified names resolve to `schema` for the rest of the
    /// session. Only that schema is searched, so a name never silently comes
    /// from another one. Inside a transaction, a rollback undoes it.
    ///
    /// # Errors
    ///
    /// Fails if the name is empty or the setting cannot be changed within
    /// `context`.
    pub async fn set_schema(&self, name: &str, context: &ExecutionContext) -> Result<()> {
        let path = SqlDialect::Postgres.quote_identifier(name)?;
        let client = self.client(context).await?;
        let request = schema::set_search_path(open(&client)?, &path);
        self.supervise(&client, context, request).await
    }

    /// Lists PostgreSQL's own schemas, which [`Self::list_schemas`] leaves out.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn list_system_schemas(&self, context: &ExecutionContext) -> Result<Vec<String>> {
        let client = self.client(context).await?;
        let request = schema::list_system_schemas(open(&client)?);
        self.supervise(&client, context, request).await
    }

    /// Lists the tables and views of PostgreSQL's own schemas.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn list_system_tables(
        &self,
        context: &ExecutionContext,
    ) -> Result<Vec<TableSummary>> {
        let client = self.client(context).await?;
        let request = schema::list_system_tables(open(&client)?);
        self.supervise(&client, context, request).await
    }

    // Waits for the session to be free, within the limits of `context`.
    async fn client(&self, context: &ExecutionContext) -> Result<MutexGuard<'_, Option<Client>>> {
        context.run(async { Ok(self.client.lock().await) }).await
    }

    // Only what cannot write is let through, and always in a read-only
    // transaction, without relying on session settings the user could change.
    async fn run_read_only(
        &self,
        guard: &Option<Client>,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let client = open(guard)?;
        // Not cancellable: stopping halfway could leave a transaction unlocked.
        let setup = ExecutionContext::default();
        let state = |client| self.supervise(guard, &setup, execute::transaction_state(client));
        match SqlDialect::Postgres.first_keyword(sql).as_str() {
            "select" | "values" | "table" | "with" | "show" | "explain" => {
                if state(client).await? != TransactionState::Idle {
                    return self.run_statement(guard, sql, params, page, context).await;
                }
                let begin = client.batch_execute("BEGIN READ ONLY");
                self.supervise(guard, &setup, begin).await?;
                let outcome = self.run_statement(guard, sql, params, page, context).await;
                let mut ended = client.batch_execute("ROLLBACK").await;
                // A late cancellation can hit the clean-up instead of the query.
                if ended.is_err() && outcome.is_err() {
                    ended = client.batch_execute("ROLLBACK").await;
                }
                let result = outcome?;
                ended.map_err(query_error)?;
                Ok(result)
            }
            "set" | "reset" => self.run_statement(guard, sql, params, page, context).await,
            "begin" | "start" | "commit" | "end" | "rollback" | "abort" | "savepoint"
            | "release" => {
                let outcome = self.run_statement(guard, sql, params, page, context).await;
                if state(client).await? == TransactionState::Active {
                    let lock = execute::lock_read_only(client);
                    if let Err(error) = self.supervise(guard, &setup, lock).await {
                        let _ = client.batch_execute("ROLLBACK").await;
                        return Err(error);
                    }
                }
                outcome
            }
            _ => Err(Error::ReadOnly),
        }
    }

    // Asks the server to stop the running statement. Best effort: the caller
    // already has its answer.
    async fn cancel(&self, client: &Client) {
        let token = client.cancel_token();
        let Some(dialer) = self.route.dialer.clone() else {
            let _ = token.cancel_query(self.tls.clone()).await;
            return;
        };
        let (host, port) = (self.route.host.clone(), self.route.port);
        let tls = tls_for(&self.tls, &host);
        let runtime = tokio::runtime::Handle::current();
        // The compiler cannot prove this future `Send` (rust-lang/rust#102211),
        // so a blocking thread drives it without having to move it.
        let request = tokio::task::spawn_blocking(move || {
            // A dead tunnel must not make the caller wait.
            let limit = ExecutionContext::default();
            let _ = runtime.block_on(limit.run(async {
                let stream = dialer.dial(host, port).await?;
                token
                    .cancel_query_raw(stream, tls)
                    .await
                    .map_err(connection_error)
            }));
        });
        let _ = request.await;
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
            self.cancel(client).await;
        }
        outcome
    }
}

// Rows sent without waiting for each answer. Up to this many, `join_all` polls
// them in order, so they also reach the server in order.
const PIPELINE: usize = 30;

// Inserts every row inside the open transaction.
async fn insert_all(client: &Client, mut rows: ImportRows) -> Result<u64> {
    let statement = client.prepare(&rows.sql).await.map_err(query_error)?;
    let statement = &statement;
    let mut count = 0;
    loop {
        let (batch, broken, reader) = blocking(move || {
            let mut batch = Vec::with_capacity(PIPELINE);
            // Reported after the rows before it, which may fail first.
            let mut broken = None;
            while batch.len() < PIPELINE && broken.is_none() {
                match rows.next_row() {
                    Ok(Some(row)) => batch.push(row),
                    Ok(None) => break,
                    Err(error) => broken = Some(error),
                }
            }
            Ok((batch, broken, rows))
        })
        .await?;
        rows = reader;
        let last = batch.len() < PIPELINE;
        let inserts = batch.into_iter().map(|(line, values)| async move {
            changes::execute_text(client, statement, &values)
                .await
                .map_err(|error| match query_error(error) {
                    Error::Query { message, .. } => Error::ImportRow { line, message },
                    other => other,
                })
        });
        // The first failure in order is the cause; later ones only follow it.
        for affected in join_all(inserts).await {
            count += affected?;
        }
        if let Some(error) = broken {
            return Err(error);
        }
        if last {
            return Ok(count);
        }
    }
}

// Copies the rows of `plan` into a file, still to be finished.
async fn stream(
    client: &Client,
    plan: &PlannedStatement,
    statement: &Statement,
    columns: &[Column],
    format: ExportFormat,
    path: &Path,
) -> Result<ExportFile> {
    execute::declare(client, plan).await.map_err(query_error)?;
    let (path, columns) = (path.to_owned(), columns.to_vec());
    let mut file = blocking(move || ExportFile::create(&path, format, &columns)).await?;
    loop {
        let (rows, more) = execute::next_batch(client, statement)
            .await
            .map_err(query_error)?;
        file = blocking(move || {
            rows.iter().try_for_each(|row| file.row(row))?;
            Ok(file)
        })
        .await?;
        if !more {
            return Ok(file);
        }
    }
}

// Keeps file writes off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Storage {
            message: error.to_string(),
        })?
}

type TunnelTls = <MakeRustlsConnect as MakeTlsConnect<Box<dyn Transport>>>::TlsConnect;

// The TLS session verifies the database's name, not the tunnel's.
fn tls_for(tls: &MakeRustlsConnect, host: &str) -> TunnelTls {
    let mut tls = tls.clone();
    match MakeTlsConnect::<Box<dyn Transport>>::make_tls_connect(&mut tls, host) {
        Ok(connector) => connector,
        Err(never) => match never {},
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

#[async_trait]
impl SqlDriver for PostgresDriver {
    fn dialect(&self) -> SqlDialect {
        SqlDialect::Postgres
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    async fn query_table(
        &self,
        query: &TableQuery,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let structure = self.describe_table(&query.table, context).await?;
        let plan = query.plan(&structure, self.dialect(), page)?;
        self.select_plan(&plan, page, context).await
    }

    async fn count_table(&self, query: &TableQuery, context: &ExecutionContext) -> Result<u64> {
        let structure = self.describe_table(&query.table, context).await?;
        let plan = query.plan_count(&structure, self.dialect())?;
        self.select_plan(&plan, PageRequest::new(0, 1), context)
            .await?
            .into_count()
    }

    async fn export(
        &self,
        source: &ExportSource,
        format: ExportFormat,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64> {
        let plan = match source {
            // Only what a cursor can serve, so no write is run again.
            ExportSource::Query { sql } if execute::may_use_cursor(sql) => PlannedStatement {
                sql: sql.clone(),
                params: Vec::new(),
                targets_one_row: false,
                preview: String::new(),
            },
            ExportSource::Query { .. } => {
                return Err(Error::InvalidInput {
                    message: "only queries can be exported".into(),
                });
            }
            ExportSource::Table { query } => {
                let structure = self.describe_table(&query.table, context).await?;
                query.plan_all(&structure, self.dialect())?
            }
        };
        let guard = self.client(context).await?;
        let client = open(&guard)?;
        // Also rejects several statements, which `DECLARE` would run.
        let statement = self
            .supervise(&guard, context, client.prepare(&plan.sql))
            .await?;
        if statement.params().len() != plan.params.len() {
            return Err(Error::InvalidInput {
                message: "statements with parameters are not supported".into(),
            });
        }
        // Not cancellable: stopping halfway could leave a transaction open.
        let setup = ExecutionContext::default();
        let scope = self
            .supervise(&guard, &setup, execute::begin(client))
            .await?;
        let mut outcome = Ok(());
        if self.read_only {
            let lock = execute::lock_read_only(client);
            outcome = self.supervise(&guard, &setup, lock).await;
        }
        let outcome = match outcome {
            Ok(()) => {
                let columns = execute::columns(&statement);
                let rows = stream(client, &plan, &statement, &columns, format, path);
                let outcome = context.run(rows).await;
                if matches!(outcome, Err(Error::Cancelled | Error::Timeout)) {
                    self.cancel(client).await;
                }
                outcome
            }
            Err(error) => Err(error),
        };
        let mut ended = execute::end(client, scope, outcome.is_ok()).await;
        // A late cancellation can hit the clean-up instead of the query.
        if ended.is_err() && outcome.is_err() {
            ended = execute::end(client, scope, false).await;
        }
        let file = outcome?;
        ended.map_err(query_error)?;
        blocking(move || file.finish()).await
    }

    async fn import_csv(
        &self,
        import: &CsvImport,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let structure = self.describe_table(&import.table, context).await?;
        let (import, path, dialect) = (import.clone(), path.to_owned(), self.dialect());
        let rows = blocking(move || ImportRows::open(&import, &path, &structure, dialect)).await?;
        let guard = self.client(context).await?;
        let client = open(&guard)?;
        // Not cancellable: stopping halfway could leave a transaction open.
        let setup = ExecutionContext::default();
        let scope = self
            .supervise(&guard, &setup, execute::begin(client))
            .await?;
        let outcome = context.run(insert_all(client, rows)).await;
        if matches!(outcome, Err(Error::Cancelled | Error::Timeout)) {
            self.cancel(client).await;
        }
        let mut ended = changes::end(client, scope, outcome.is_ok()).await;
        // A late cancellation can hit the clean-up instead of the statement.
        if ended.is_err() && outcome.is_err() {
            ended = changes::end(client, scope, false).await;
        }
        let count = outcome?;
        // A deferred constraint is only checked here.
        ended.map_err(query_error)?;
        Ok(count)
    }

    async fn apply_changes(&self, changes: &ChangeSet, context: &ExecutionContext) -> Result<u64> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let plan = self.plan_changes(changes, context).await?;
        let guard = self.client(context).await?;
        let client = open(&guard)?;
        let setup = ExecutionContext::default();
        let scope = self
            .supervise(&guard, &setup, execute::begin(client))
            .await?;
        let outcome = self
            .supervise(&guard, context, changes::apply(client, &plan))
            .await;
        let succeeded = matches!(outcome, Ok(Some(_)));
        let mut ended = changes::end(client, scope, succeeded).await;
        // A late cancellation can hit the clean-up instead of the statement.
        if ended.is_err() && !succeeded {
            ended = changes::end(client, scope, false).await;
        }
        let affected = outcome?.ok_or(Error::RowMismatch)?;
        // A deferred constraint is only checked here.
        ended.map_err(query_error)?;
        Ok(affected)
    }

    async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::list_tables(open(&client)?))
            .await
    }

    async fn metadata(&self, context: &ExecutionContext) -> Result<Metadata> {
        let client = self.client(context).await?;
        let request = schema::metadata(open(&client)?, Metadata::MAX_COLUMNS);
        self.supervise(&client, context, request).await
    }

    async fn describe_table(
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

    async fn database_comment(&self, context: &ExecutionContext) -> Result<Option<String>> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::database_comment(open(&client)?))
            .await
    }

    async fn plan_description(
        &self,
        change: &DescriptionChange,
        context: &ExecutionContext,
    ) -> Result<String> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let dialect = self.dialect();
        let table = dialect.quote_table(&change.table)?;
        let target = match &change.column {
            Some(column) => {
                change.check_column(&self.describe_table(&change.table, context).await?)?;
                format!("COLUMN {table}.{}", dialect.quote_identifier(column)?)
            }
            None => {
                let client = self.client(context).await?;
                let kind = self
                    .supervise(
                        &client,
                        context,
                        schema::relation_kind(open(&client)?, &change.table),
                    )
                    .await?
                    .ok_or_else(|| Error::InvalidInput {
                        message: "table does not exist".into(),
                    })?;
                format!("{kind} {table}")
            }
        };
        let text = match change.text()? {
            Some(text) => dialect.quote_text(text)?,
            None => "NULL".into(),
        };
        Ok(format!("COMMENT ON {target} IS {text}"))
    }

    async fn referencing_keys(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<Vec<ReferencingKey>> {
        let client = self.client(context).await?;
        self.supervise(
            &client,
            context,
            schema::referencing_keys(open(&client)?, table),
        )
        .await
    }

    async fn diagram(
        &self,
        schema: Option<&str>,
        context: &ExecutionContext,
    ) -> Result<SchemaDiagram> {
        let client = self.client(context).await?;
        self.supervise(&client, context, schema::diagram(open(&client)?, schema))
            .await
    }

    async fn transaction_state(&self, context: &ExecutionContext) -> Result<TransactionState> {
        let client = self.client(context).await?;
        self.supervise(&client, context, execute::transaction_state(open(&client)?))
            .await
    }

    async fn execute(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let guard = self.client(context).await?;
        if self.read_only {
            self.run_read_only(&guard, sql, params, page, context).await
        } else {
            self.run_statement(&guard, sql, params, page, context).await
        }
    }

    async fn execute_expecting(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        expected: Option<u64>,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let guard = self.client(context).await?;
        let client = open(&guard)?;
        // Not cancellable: stopping halfway could leave a transaction open.
        let setup = ExecutionContext::default();
        let scope = self
            .supervise(&guard, &setup, execute::begin(client))
            .await?;
        let outcome = self.run_statement(&guard, sql, params, page, context).await;
        let keep = expected.is_some()
            && matches!(&outcome, Ok(result) if result.rows_affected == expected);
        let mut ended = changes::end(client, scope, keep).await;
        // A late cancellation can hit the clean-up instead of the statement.
        if ended.is_err() && !keep {
            ended = changes::end(client, scope, false).await;
        }
        let result = outcome?;
        // A deferred constraint is only checked here.
        ended.map_err(query_error)?;
        Ok(result)
    }
}

impl PostgresDriver {
    async fn run_statement(
        &self,
        guard: &Option<Client>,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let client = open(guard)?;
        // Preparing rejects several statements at once and describes the columns.
        let statement = self.supervise(guard, context, client.prepare(sql)).await?;
        if statement.params().len() != params.len() {
            return Err(Error::InvalidInput {
                message: "the statement's parameters do not match their values".into(),
            });
        }
        // The client cannot stream `COPY` data.
        let words = sql.to_ascii_lowercase();
        if SqlDialect::Postgres.first_keyword(sql) == "copy"
            && (words.contains("stdin") || words.contains("stdout"))
        {
            return Err(Error::InvalidInput {
                message: "COPY through the client is not supported".into(),
            });
        }

        if execute::may_use_cursor(sql) && !statement.columns().is_empty() {
            // Not cancellable: stopping halfway could leave a transaction open.
            let setup = ExecutionContext::default();
            let scope = self
                .supervise(guard, &setup, execute::begin(client))
                .await?;
            let outcome = self
                .supervise(
                    guard,
                    context,
                    execute::fetch(client, sql, params, &statement, page),
                )
                .await;
            let succeeded = matches!(outcome, Ok(Some(_)));
            let mut ended = execute::end(client, scope, succeeded).await;
            // A late cancellation can hit the clean-up instead of the query.
            if ended.is_err() && !succeeded {
                ended = execute::end(client, scope, false).await;
            }
            if let Some(result) = outcome? {
                ended.map_err(query_error)?;
                return Ok(result);
            }
            ended.map_err(query_error)?;
        }
        if !params.is_empty() {
            if !statement.columns().is_empty() {
                return Err(Error::InvalidInput {
                    message: "only queries can return rows when they take parameters".into(),
                });
            }
            return self
                .supervise(guard, context, execute::run_with(client, sql, params))
                .await;
        }
        self.supervise(guard, context, execute::run(client, sql, &statement, page))
            .await
    }
}

// These need the server from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{
        ConnectionParams, DescriptionChange, Driver, Error, ExecutionContext, PageRequest,
        ResultPage, SqlDriver, TableKind, TableRef, TlsMode, TransactionState, Value, run_script,
    };
    use secrecy::SecretString;

    use super::{PostgresConnector, PostgresDriver};
    use dbee_core::{ChangeSet, Field, RowChange};

    // Written by the server container when it starts.
    const AUTHORITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/dev-certs/ca.crt");

    async fn connect_to(
        host: &str,
        tls: TlsMode,
        root_certificate: Option<&str>,
        password: &str,
    ) -> dbee_core::Result<PostgresDriver> {
        open_session(host, tls, root_certificate, password, false).await
    }

    async fn open_session(
        host: &str,
        tls: TlsMode,
        root_certificate: Option<&str>,
        password: &str,
        read_only: bool,
    ) -> dbee_core::Result<PostgresDriver> {
        let params = ConnectionParams::Postgres {
            host: host.into(),
            port: 55432,
            database: "postgres".into(),
            user: "postgres".into(),
            tls,
            root_certificate: root_certificate.map(Into::into),
        };
        PostgresConnector::new(&params, Some(&SecretString::from(password)), read_only)?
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
        let system = driver.list_system_schemas(&context).await.unwrap();
        assert!(system.contains(&"pg_catalog".into()));
        assert!(system.contains(&"information_schema".into()));
        assert!(!system.contains(&"Explore".into()));
        let system = driver.list_system_tables(&context).await.unwrap();
        assert!(system.iter().any(|entry| entry.table.name == "pg_class"));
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

        let incoming = driver
            .referencing_keys(&table("author"), &context)
            .await
            .unwrap();
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].name.as_deref(), Some("written_by"));
        assert_eq!(incoming[0].table, table("Book"));
        assert_eq!(incoming[0].columns, ["a_region", "a_id"]);
        assert_eq!(incoming[0].referenced_columns, ["region", "id"]);

        let missing = driver.describe_table(&table("nope"), &context).await;
        assert!(matches!(missing, Err(Error::InvalidInput { .. })));
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn reads_the_comments_of_the_user() {
        let context = ExecutionContext::default();
        let driver = connect(TlsMode::Prefer, "dbee").await.unwrap();
        let run = async |driver: &PostgresDriver, sql: &str| {
            let client = driver.client.lock().await;
            client.as_ref().unwrap().batch_execute(sql).await.unwrap();
        };
        // A database of its own, so that no other test sees its comment.
        run(&driver, "DROP DATABASE IF EXISTS dbee_comments").await;
        run(&driver, "CREATE DATABASE dbee_comments").await;
        let params = ConnectionParams::Postgres {
            host: "localhost".into(),
            port: 55432,
            database: "dbee_comments".into(),
            user: "postgres".into(),
            tls: TlsMode::Prefer,
            root_certificate: None,
        };
        let commented = PostgresConnector::new(&params, Some(&"dbee".into()), false)
            .unwrap()
            .connect(&context)
            .await
            .unwrap();
        assert_eq!(commented.database_comment(&context).await, Ok(None));
        run(
            &commented,
            r#"COMMENT ON DATABASE dbee_comments IS 'The shop';
            CREATE TABLE users (gone int, id int, active boolean, plain int);
            ALTER TABLE users DROP COLUMN gone;
            COMMENT ON TABLE users IS E'It\'s "quoted"\nin two lines';
            COMMENT ON COLUMN users.active IS 'False once the account is closed';
            COMMENT ON COLUMN users.plain IS '';
            CREATE VIEW names AS SELECT id FROM users;
            COMMENT ON VIEW names IS 'A view';
            COMMENT ON COLUMN names.id IS 'Of the user';
            CREATE TABLE bare (id int);"#,
        )
        .await;
        let read = async |name: &str| {
            let table = TableRef {
                schema: None,
                name: name.into(),
            };
            let found = commented.describe_table(&table, &context).await.unwrap();
            let columns: Vec<_> = found.columns.into_iter().map(|c| c.comment).collect();
            (found.comment, columns)
        };
        let some = |text: &str| Some(text.to_owned());
        let database = commented.database_comment(&context).await;
        assert_eq!(database, Ok(some("The shop")));
        let active = some("False once the account is closed");
        assert_eq!(
            read("users").await,
            (
                some("It's \"quoted\"\nin two lines"),
                vec![None, active, None]
            )
        );
        assert_eq!(
            read("names").await,
            (some("A view"), vec![some("Of the user")])
        );
        assert_eq!(read("bare").await, (None, vec![None]));
        commented.close().await.unwrap();
        run(&driver, "DROP DATABASE dbee_comments WITH (FORCE)").await;
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn writes_descriptions_only_as_they_were_approved() {
        let context = ExecutionContext::default();
        let driver = connect(TlsMode::Prefer, "dbee").await.unwrap();
        let batch = async |sql: &str| {
            let client = driver.client.lock().await;
            client.as_ref().unwrap().batch_execute(sql).await.unwrap();
        };
        batch(
            r#"DROP SCHEMA IF EXISTS "de""scribed" CASCADE;
            CREATE SCHEMA "de""scribed";
            SET search_path = "de""scribed";
            CREATE TABLE "t'1" ("a""b" int);
            CREATE VIEW v AS SELECT 1 AS n;
            CREATE MATERIALIZED VIEW m AS SELECT 1 AS n;
            CREATE TABLE parts (id int) PARTITION BY LIST (id);
            SET search_path = public;"#,
        )
        .await;
        let change = |table: &str, column: Option<&str>, text: Option<&str>| DescriptionChange {
            table: TableRef {
                schema: Some("de\"scribed".into()),
                name: table.into(),
            },
            column: column.map(Into::into),
            description: text.map(Into::into),
        };
        let read = async |change: &DescriptionChange| {
            let found = driver.describe_table(&change.table, &context).await;
            let found = found.unwrap();
            match &change.column {
                Some(_) => found.columns[0].comment.clone(),
                None => found.comment,
            }
        };
        let text = "It's\n\\'; DROP SCHEMA \"de\"\"scribed\"; -- $1";
        // With `off` a plain literal reads backslashes as escapes.
        for conforming in ["on", "off"] {
            batch(&format!("SET standard_conforming_strings = {conforming}")).await;
            for (table, column) in [
                ("t'1", None),
                ("t'1", Some("a\"b")),
                ("v", None),
                ("v", Some("n")),
                ("m", None),
                ("parts", None),
            ] {
                let write = change(table, column, Some(text));
                let sql = driver.plan_description(&write, &context).await.unwrap();
                let other = format!("{sql} ");
                let refused = driver.apply_description(&write, &other, &context).await;
                assert!(matches!(refused, Err(Error::InvalidInput { .. })));
                assert_eq!(read(&write).await, None);
                let applied = driver.apply_description(&write, &sql, &context).await;
                assert_eq!(applied, Ok(()), "{sql}");
                assert_eq!(read(&write).await.as_deref(), Some(text));

                let remove = change(table, column, None);
                let sql = driver.plan_description(&remove, &context).await.unwrap();
                let applied = driver.apply_description(&remove, &sql, &context).await;
                assert_eq!(applied, Ok(()), "{sql}");
                assert_eq!(read(&remove).await, None);
            }
        }
        for missing in [change("no", None, None), change("v", Some("no"), None)] {
            let planned = driver.plan_description(&missing, &context).await;
            assert!(matches!(planned, Err(Error::InvalidInput { .. })));
        }
        let params = ConnectionParams::Postgres {
            host: "localhost".into(),
            port: 55432,
            database: "postgres".into(),
            user: "postgres".into(),
            tls: TlsMode::Prefer,
            root_certificate: None,
        };
        let reader = PostgresConnector::new(&params, Some(&"dbee".into()), true)
            .unwrap()
            .connect(&context)
            .await
            .unwrap();
        let view = change("v", None, None);
        let planned = reader.plan_description(&view, &context).await;
        assert_eq!(planned, Err(Error::ReadOnly));
        reader.close().await.unwrap();
        batch(r#"DROP SCHEMA "de""scribed" CASCADE"#).await;
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn diagram_reads_one_schema_and_its_relations() {
        let driver = connect(TlsMode::Prefer, "dbee").await.unwrap();
        let context = ExecutionContext::default();
        driver
            .client
            .lock()
            .await
            .as_ref()
            .unwrap()
            .batch_execute(
                r#"DROP SCHEMA IF EXISTS "Diagram", diagram_other CASCADE;
                CREATE SCHEMA "Diagram";
                CREATE SCHEMA diagram_other;
                CREATE TABLE diagram_other.region (id int PRIMARY KEY);
                CREATE TABLE "Diagram".author (
                    id bigint, region int REFERENCES diagram_other.region, name text NOT NULL,
                    PRIMARY KEY (region, id)
                );
                CREATE TABLE "Diagram"."Book" (
                    id int PRIMARY KEY, a_region int, a_id bigint, parent int REFERENCES "Diagram"."Book",
                    CONSTRAINT written_by FOREIGN KEY (a_region, a_id) REFERENCES "Diagram".author
                );
                CREATE TABLE "Diagram".sale (id int, at date, book int REFERENCES "Diagram"."Book")
                    PARTITION BY RANGE (at);
                CREATE TABLE "Diagram".sale_2026 PARTITION OF "Diagram".sale
                    FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');
                CREATE VIEW "Diagram".names AS SELECT name FROM "Diagram".author;"#,
            )
            .await
            .unwrap();

        let diagram = driver.diagram(Some("Diagram"), &context).await.unwrap();
        assert!(!diagram.truncated);
        // Partitions are drawn through their parent.
        let tables: Vec<_> = diagram
            .tables
            .iter()
            .map(|table| (table.table.name.as_str(), table.kind))
            .collect();
        assert_eq!(
            tables,
            [
                ("Book", TableKind::Table),
                ("author", TableKind::Table),
                ("names", TableKind::View),
                ("sale", TableKind::Table),
            ]
        );
        let author: Vec<_> = diagram.tables[1]
            .columns
            .iter()
            .map(|c| {
                (
                    c.name.as_str(),
                    c.type_name.as_str(),
                    c.primary_key,
                    c.nullable,
                )
            })
            .collect();
        assert_eq!(
            author,
            [
                ("id", "bigint", true, false),
                ("region", "integer", true, false),
                ("name", "text", false, false),
            ]
        );

        // The key into another schema cannot be drawn.
        let relations: Vec<_> = diagram
            .relations
            .iter()
            .map(|relation| {
                (
                    relation.table.name.as_str(),
                    relation.columns.join(","),
                    relation.referenced_table.name.as_str(),
                    relation.referenced_columns.join(","),
                )
            })
            .collect();
        assert_eq!(
            relations,
            [
                ("Book", "parent".into(), "Book", "id".into()),
                ("Book", "a_region,a_id".into(), "author", "region,id".into()),
                ("sale", "book".into(), "Book", "id".into()),
            ]
        );
        assert!(
            diagram
                .relations
                .iter()
                .all(|relation| relation.table.schema.as_deref() == Some("Diagram"))
        );

        // Without a schema, the current one is read.
        let public = driver.diagram(None, &context).await.unwrap();
        assert_eq!(public.schema, "public");
        assert!(
            public
                .tables
                .iter()
                .all(|table| table.table.schema.as_deref() == Some("public"))
        );
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn unqualified_names_resolve_to_the_chosen_schema() {
        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::new(0, 10);
        assert_eq!(
            driver.current_schema(&context).await.unwrap().as_deref(),
            Some("public")
        );
        for sql in [
            r#"DROP SCHEMA IF EXISTS "Odd""Name" CASCADE"#,
            r#"CREATE SCHEMA "Odd""Name""#,
            r#"CREATE TABLE "Odd""Name".t (n int)"#,
            r#"INSERT INTO "Odd""Name".t VALUES (7)"#,
        ] {
            run(&driver, sql, page).await;
        }
        driver.set_schema("Odd\"Name", &context).await.unwrap();
        assert_eq!(
            driver.current_schema(&context).await.unwrap().as_deref(),
            Some("Odd\"Name")
        );
        assert_eq!(int(&run(&driver, "SELECT n FROM t", page).await), 7);
        assert!(driver.set_schema("", &context).await.is_err());
        run(&driver, r#"DROP SCHEMA "Odd""Name" CASCADE"#, page).await;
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

    async fn run(driver: &PostgresDriver, sql: &str, page: PageRequest) -> ResultPage {
        driver
            .execute(sql, &[], page, &ExecutionContext::default())
            .await
            .unwrap_or_else(|error| panic!("{sql}: {error}"))
    }

    async fn session() -> PostgresDriver {
        connect(TlsMode::Prefer, "dbee").await.unwrap()
    }

    fn int(result: &ResultPage) -> i64 {
        match result.rows[0][0] {
            Value::Int(number) => number,
            ref other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn decodes_common_and_unknown_types() {
        let driver = session().await;
        let page = PageRequest::default();
        run(&driver, "DROP TYPE IF EXISTS mood", page).await;
        run(&driver, "CREATE TYPE mood AS ENUM ('happy')", page).await;
        let result = run(
            &driver,
            "SELECT NULL::int, true, 9223372036854775807, 'NaN'::float8,
                    12345678901234.123456::numeric, 'é'::text, '\\x00ff'::bytea,
                    '{\"a\":1}'::jsonb, '2026-01-02'::date, 'happy'::mood,
                    ARRAY[1,2], point(1,2);",
            page,
        )
        .await;
        let row = &result.rows[0];
        assert_eq!(
            row[..3],
            [Value::Null, Value::Bool(true), Value::Int(i64::MAX)]
        );
        assert!(matches!(row[3], Value::Float(number) if number.is_nan()));
        assert_eq!(
            row[4..],
            [
                Value::Decimal("12345678901234.123456".into()),
                Value::Text("é".into()),
                Value::Bytes(vec![0, 255]),
                Value::Json(r#"{"a": 1}"#.into()),
                Value::Temporal("2026-01-02".into()),
                Value::Other("happy".into()),
                Value::Other("{1,2}".into()),
                Value::Other("(1,2)".into()),
            ]
        );
        assert_eq!(result.columns[9].type_name, "mood");
        assert_eq!(result.columns[10].type_name, "int4[]");
        assert_eq!(result.rows_affected, None);
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn a_large_result_returns_one_page() {
        let driver = session().await;
        let huge = "SELECT generate_series(1, 200000) -- trailing comment";
        let first = run(&driver, huge, PageRequest::new(0, 2)).await;
        assert_eq!((first.rows.len(), first.has_more), (2, true));
        let later = run(&driver, huge, PageRequest::new(10, 1)).await;
        assert_eq!(int(&later), 11);
        let last = run(&driver, "VALUES (1), (2)", PageRequest::new(1, 5)).await;
        assert_eq!((last.rows.len(), last.has_more), (1, false));
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn writes_complete_and_report_changes() {
        let driver = session().await;
        let one = PageRequest::new(0, 1);
        run(&driver, "CREATE TEMP TABLE t (n int)", one).await;
        let inserted = run(
            &driver,
            "INSERT INTO t VALUES (1), (2), (3) RETURNING n",
            one,
        )
        .await;
        assert_eq!(inserted.rows.len(), 1);
        assert_eq!(
            (inserted.has_more, inserted.rows_affected),
            (false, Some(3))
        );
        // A writing WITH cannot use a cursor and must run exactly once.
        let with = "WITH added AS (INSERT INTO t VALUES (4) RETURNING n) SELECT n FROM added";
        assert_eq!(int(&run(&driver, with, one).await), 4);
        assert_eq!(int(&run(&driver, "SELECT count(*) FROM t", one).await), 4);
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn a_write_is_kept_only_if_it_affects_the_expected_rows() {
        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        run(&driver, "CREATE TEMP TABLE t (n int CHECK (n < 5))", page).await;
        run(&driver, "INSERT INTO t VALUES (1), (2), (3)", page).await;
        let with = "WITH big AS (SELECT n FROM t WHERE n > $1::int) \
                    DELETE FROM t USING big WHERE t.n = big.n";
        let delete = async |sql, expected| {
            driver
                .execute_expecting(sql, &[Value::Int(1)], page, expected, &context)
                .await
                .unwrap()
                .rows_affected
        };
        let left = async || int(&run(&driver, "SELECT count(*) FROM t", page).await);
        let state = async || driver.transaction_state(&context).await.unwrap();

        for sql in ["DELETE FROM t WHERE n > $1", with] {
            for expected in [None, Some(1)] {
                assert_eq!(delete(sql, expected).await, Some(2), "{sql}");
                assert_eq!(left().await, 3);
                assert_eq!(state().await, TransactionState::Idle);
            }
        }
        // Rows returned by the statement do not hide the number.
        let returning = "WITH a AS (SELECT 1) DELETE FROM t RETURNING n";
        let counted = driver
            .execute_expecting(returning, &[], PageRequest::new(0, 1), None, &context)
            .await
            .unwrap();
        assert_eq!(counted.rows_affected, Some(3));
        assert_eq!(left().await, 3);

        // Neither counting, failing nor timing out ends the user's transaction.
        driver.begin(&context).await.unwrap();
        run(&driver, "INSERT INTO t VALUES (4)", page).await;
        assert_eq!(delete(with, None).await, Some(3));
        let brief = ExecutionContext::with_timeout(Some(std::time::Duration::from_millis(200)));
        for (sql, context) in [
            ("UPDATE t SET n = n + 3", &context),
            ("DELETE FROM t WHERE pg_sleep(60) IS NULL", &brief),
        ] {
            let failed = driver
                .execute_expecting(sql, &[], page, None, context)
                .await;
            assert!(failed.is_err(), "{sql}");
            assert_eq!(state().await, TransactionState::Active, "{sql}");
        }
        assert_eq!(left().await, 4);
        assert_eq!(delete(with, Some(3)).await, Some(3));
        assert_eq!(left().await, 1);
        driver.rollback(&context).await.unwrap();

        assert_eq!(delete(with, Some(2)).await, Some(2));
        assert_eq!(left().await, 1);
        assert_eq!(state().await, TransactionState::Idle);
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn side_effects_of_a_read_happen_for_every_row() {
        let driver = session().await;
        let page = PageRequest::new(0, 2);
        run(&driver, "CREATE TEMP TABLE t (n int)", page).await;
        run(
            &driver,
            "CREATE FUNCTION pg_temp.mark(int) RETURNS int
             LANGUAGE sql AS 'INSERT INTO t VALUES ($1) RETURNING n'",
            page,
        )
        .await;
        let marked = run(
            &driver,
            "SELECT pg_temp.mark(n) FROM generate_series(1, 50) AS n",
            page,
        )
        .await;
        assert_eq!((marked.rows.len(), marked.has_more), (2, false));
        assert_eq!(int(&run(&driver, "SELECT count(*) FROM t", page).await), 50);
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn an_error_beyond_the_page_is_reported() {
        let driver = session().await;
        let late = "SELECT 1 / (100 - n) FROM generate_series(1, 100) AS n";
        let outcome = driver
            .execute(
                late,
                &[],
                PageRequest::new(0, 2),
                &ExecutionContext::default(),
            )
            .await;
        assert!(matches!(outcome, Err(Error::Query { code: Some(code), .. }) if code == "22012"));
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn a_transaction_opened_by_the_user_stays_open() {
        let driver = session().await;
        let page = PageRequest::default();
        let context = ExecutionContext::default();
        run(&driver, "CREATE TEMP TABLE t (n int)", page).await;
        run(&driver, "BEGIN", page).await;
        run(&driver, "INSERT INTO t VALUES (1)", page).await;
        assert_eq!(int(&run(&driver, "SELECT count(*) FROM t", page).await), 1);
        // A failing read must not abort or end the user's transaction.
        let failed = driver
            .execute("SELECT 1 / (n - n) FROM t", &[], page, &context)
            .await;
        assert!(failed.is_err());
        run(&driver, "ROLLBACK", page).await;
        assert_eq!(int(&run(&driver, "SELECT count(*) FROM t", page).await), 0);
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn a_script_stops_at_the_first_error_and_never_commits() {
        let driver = session().await;
        let context = ExecutionContext::default();
        let none = std::collections::BTreeMap::new();
        let script = "CREATE TEMP TABLE s (n int);
            CREATE FUNCTION pg_temp.f() RETURNS int BEGIN ATOMIC SELECT 1; SELECT 2; END;
            INSERT INTO s VALUES (pg_temp.f()); SELECT n FROM s; UPDATE s SET n = 5";
        let bound = driver.dialect().bind_script(script, &none).unwrap();
        let outcome = run_script(&driver, &bound, 10, &context, |_| {}).await;
        assert_eq!(outcome.failure, None);
        let (index, result) = outcome.result.unwrap();
        assert_eq!((index, int(&result)), (3, 2));

        let script = "BEGIN; DELETE FROM s; SELECT 1 / 0; COMMIT; DROP TABLE s";
        let bound = driver.dialect().bind_script(script, &none).unwrap();
        let outcome = run_script(&driver, &bound, 10, &context, |_| {}).await;
        assert!(matches!(outcome.failure, Some((2, Error::Query { .. }))));
        assert_ne!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        driver.rollback(&context).await.unwrap();
        let page = PageRequest::default();
        assert_eq!(int(&run(&driver, "SELECT n FROM s", page).await), 5);

        let reader = open_session("localhost", TlsMode::Prefer, None, "dbee", true)
            .await
            .unwrap();
        let script = "SELECT 1; CREATE TABLE never (n int); SELECT 2";
        let bound = reader.dialect().bind_script(script, &none).unwrap();
        let outcome = run_script(&reader, &bound, 10, &context, |_| {}).await;
        assert_eq!(outcome.failure, Some((1, Error::ReadOnly)));
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn errors_and_cancellation_leave_the_session_usable() {
        let driver = session().await;
        let page = PageRequest::default();
        let context = ExecutionContext::default();
        let several = driver
            .execute("SELECT 1; SELECT 2", &[], page, &context)
            .await;
        assert!(matches!(several, Err(Error::Query { .. })));
        let missing = driver
            .execute("SELECT * FROM nowhere", &[], page, &context)
            .await;
        assert!(matches!(missing, Err(Error::Query { code: Some(code), .. }) if code == "42P01"));

        for sql in [
            "SELECT pg_sleep(60)",
            "DO $$ BEGIN PERFORM pg_sleep(60); END $$",
        ] {
            let context = ExecutionContext::default();
            let token = context.cancellation.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                token.cancel();
            });
            let outcome = driver.execute(sql, &[], page, &context).await;
            assert_eq!(outcome, Err(Error::Cancelled), "{sql}");
            assert_eq!(int(&run(&driver, "SELECT 1", page).await), 1);
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn each_tab_has_its_own_transaction_and_closing_ends_it() {
        let (first, second) = (session().await, session().await);
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let count = "SELECT count(*) FROM tabs";
        run(&second, "DROP TABLE IF EXISTS tabs", page).await;
        run(&second, "CREATE TABLE tabs (n int)", page).await;

        assert!(first.commit(&context).await.is_err());
        first.begin(&context).await.unwrap();
        assert!(first.begin(&context).await.is_err());
        run(&first, "INSERT INTO tabs VALUES (1)", page).await;
        assert_eq!(
            second.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        assert_eq!(int(&run(&second, count, page).await), 0);
        first.commit(&context).await.unwrap();
        assert_eq!(int(&run(&second, count, page).await), 1);

        // A failed transaction must not look committed.
        first.begin(&context).await.unwrap();
        run(&first, "DELETE FROM tabs", page).await;
        let broken = first
            .execute("INSERT INTO nowhere VALUES (1)", &[], page, &context)
            .await;
        assert!(broken.is_err());
        assert_eq!(
            first.transaction_state(&context).await.unwrap(),
            TransactionState::Failed
        );
        assert!(matches!(
            first.commit(&context).await,
            Err(Error::InvalidInput { .. })
        ));
        first.rollback(&context).await.unwrap();
        assert_eq!(int(&run(&first, count, page).await), 1);

        // Typed by hand, then the tab is closed.
        run(&first, "BEGIN", page).await;
        run(&first, "DELETE FROM tabs", page).await;
        first.close().await.unwrap();
        // Waits for the row locks, so it answers only once they are released.
        run(&second, "UPDATE tabs SET n = n + 1", page).await;
        assert_eq!(int(&run(&second, "SELECT n FROM tabs", page).await), 2);
        run(&second, "DROP TABLE tabs", page).await;
        second.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn enumerations_tell_their_values() {
        let driver = session().await;
        let page = PageRequest::default();
        for sql in [
            "DROP TABLE IF EXISTS states",
            "DROP DOMAIN IF EXISTS open_state",
            "DROP TYPE IF EXISTS state",
            "CREATE TYPE state AS ENUM ('new', 'it''s done')",
            "ALTER TYPE state ADD VALUE 'paid' BEFORE 'it''s done'",
            "CREATE DOMAIN open_state AS state",
            "CREATE TABLE states (id int, one state, many state[], open open_state)",
        ] {
            run(&driver, sql, page).await;
        }
        let context = ExecutionContext::default();
        let table = TableRef {
            schema: Some("public".into()),
            name: "states".into(),
        };
        let structure = driver.describe_table(&table, &context).await.unwrap();
        assert!(structure.columns[0].allowed.is_empty());
        for column in &structure.columns[1..] {
            assert_eq!(column.allowed, ["new", "paid", "it's done"]);
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn changes_apply_together_with_typed_values() {
        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        for sql in [
            "DROP TABLE IF EXISTS edits",
            "DROP TYPE IF EXISTS size",
            "CREATE TYPE size AS ENUM ('s', 'm')",
            "CREATE TABLE edits (
                id bigint PRIMARY KEY, price numeric(20,6), at timestamptz, data jsonb,
                raw bytea, tags int[], s size, ok boolean, ratio float8,
                code char(5), doc json, spot point, big float8, small real, none text
            )",
        ] {
            run(&driver, sql, page).await;
        }
        let field = |column: &str, value: Value| Field {
            column: column.into(),
            value,
        };
        let values = vec![
            field("id", Value::Int(1)),
            field("price", Value::Decimal("12345678901234.123456".into())),
            field("at", Value::Temporal("2026-01-02 03:04:05+00".into())),
            field("data", Value::Json(r#"{"a": 1}"#.into())),
            field("raw", Value::Bytes(vec![0, 255])),
            field("tags", Value::Other("{1,2}".into())),
            field("s", Value::Other("m".into())),
            field("ok", Value::Bool(true)),
            field("ratio", Value::Float(f64::INFINITY)),
            field("code", Value::Text("ab   ".into())),
            field("doc", Value::Json(r#"{ "z":1 }"#.into())),
            field("spot", Value::Other("(1,2)".into())),
            field("big", Value::Float(1e20)),
            field("small", Value::Float(0.1)),
            field("none", Value::Null),
        ];
        let set = |changes| ChangeSet {
            table: TableRef {
                schema: Some("public".into()),
                name: "edits".into(),
            },
            changes,
        };
        let insert = set(vec![RowChange::Insert {
            values: values.clone(),
        }]);
        assert_eq!(driver.apply_changes(&insert, &context).await.unwrap(), 1);
        let stored = run(&driver, "SELECT * FROM edits", page).await;
        let expected: Vec<Value> = values.into_iter().map(|f| f.value).collect();
        assert_eq!(stored.rows[0][..2], expected[..2]);
        assert_eq!(stored.rows[0][3..], expected[3..]);

        let key = |id| vec![field("id", Value::Int(id))];
        // Every loaded value must still match, whatever its type.
        let loaded: Vec<Field> = stored
            .columns
            .iter()
            .zip(&stored.rows[0])
            .skip(1)
            .map(|(column, value)| field(&column.name, value.clone()))
            .collect();
        let clear = |id| RowChange::Update {
            key: key(id),
            original: loaded.clone(),
            values: vec![field("price", Value::Null)],
        };
        assert_eq!(
            driver
                .apply_changes(&set(vec![clear(1), clear(404)]), &context)
                .await,
            Err(Error::RowMismatch)
        );
        let kept = run(&driver, "SELECT price FROM edits", page).await;
        assert_eq!(kept.rows[0][0], expected[1]);

        // The loaded price is no longer the current one.
        let mut stale = loaded.clone();
        stale[0].value = Value::Decimal("1".into());
        let outdated = set(vec![RowChange::Delete {
            key: key(1),
            original: stale,
        }]);
        assert_eq!(
            driver.apply_changes(&outdated, &context).await,
            Err(Error::RowMismatch)
        );
        let delete = set(vec![RowChange::Delete {
            key: key(1),
            original: loaded.clone(),
        }]);
        assert_eq!(driver.apply_changes(&delete, &context).await.unwrap(), 1);
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        run(&driver, "DROP TABLE edits", page).await;
        run(&driver, "DROP TYPE size", page).await;
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn named_parameters_are_bound_not_spliced() {
        use std::collections::BTreeMap;

        use dbee_core::SqlDialect;

        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        run(
            &driver,
            "CREATE TEMP TABLE p (id int PRIMARY KEY, name text, at date)",
            page,
        )
        .await;
        run(
            &driver,
            "INSERT INTO p VALUES (1, 'Ana', '2026-01-01'), (2, 'Bo', NULL)",
            page,
        )
        .await;
        let values = BTreeMap::from([
            ("id".to_owned(), "2".to_owned()),
            ("at".to_owned(), "2026-01-01".to_owned()),
            ("name".to_owned(), "x'); DROP TABLE p; --".to_owned()),
        ]);
        let bind = |sql| SqlDialect::Postgres.bind_parameters(sql, &values).unwrap();

        // Text parameters take the type of what they meet: int, date.
        let (sql, params) = bind("SELECT name FROM p WHERE id = :id OR at = :at ORDER BY id");
        let read = driver.execute(&sql, &params, page, &context).await.unwrap();
        assert_eq!(
            read.rows,
            [[Value::Text("Ana".into())], [Value::Text("Bo".into())]]
        );

        let (sql, params) = bind("UPDATE p SET name = :name WHERE id = :id");
        let wrote = driver.execute(&sql, &params, page, &context).await.unwrap();
        assert_eq!(wrote.rows_affected, Some(1));
        let names = run(&driver, "SELECT name FROM p WHERE id = 2", page).await;
        assert_eq!(names.rows[0], [Value::Text("x'); DROP TABLE p; --".into())]);

        // Rows of a write with parameters cannot be read, so it does not run.
        let (sql, params) = bind("DELETE FROM p WHERE id = :id RETURNING id");
        let refused = driver.execute(&sql, &params, page, &context).await;
        assert!(matches!(refused, Err(Error::InvalidInput { .. })));
        assert_eq!(
            run(&driver, "SELECT count(*) FROM p", page).await.rows[0],
            [Value::Int(2)]
        );

        let missing = driver.execute("SELECT $1", &[], page, &context).await;
        assert!(matches!(missing, Err(Error::InvalidInput { .. })));
        driver.close().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn filters_and_sorts_a_table() {
        use dbee_core::{Condition, Filter, MatchMode, Sort, TableQuery};

        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        for sql in [
            "CREATE TEMP TABLE t (id int PRIMARY KEY, name text, n numeric, at date, ok boolean)",
            "INSERT INTO t VALUES (1, 'Ana', 5, '2026-01-01', true),
                (2, 'a%b', 10, '2026-02-01', false), (3, NULL, 10, NULL, NULL)",
        ] {
            run(&driver, sql, page).await;
        }
        let query = |filters: Vec<(&str, Condition)>| TableQuery {
            table: TableRef {
                schema: None,
                name: "t".into(),
            },
            filters: filters
                .into_iter()
                .map(|(column, condition)| Filter {
                    column: column.into(),
                    condition,
                })
                .collect(),
            mode: MatchMode::All,
            sort: vec![Sort {
                column: "n".into(),
                descending: true,
            }],
        };
        let text = |value: &str| Value::Text(value.into());
        for (filters, expected) in [
            (vec![], vec![2, 3, 1]),
            (vec![("n", Condition::Equals(text("10")))], vec![2, 3]),
            (
                vec![("name", Condition::NotEquals(text("Ana")))],
                vec![2, 3],
            ),
            (vec![("name", Condition::Contains("a%".into()))], vec![2]),
            (vec![("name", Condition::StartsWith("an".into()))], vec![1]),
            (vec![("n", Condition::EndsWith("0".into()))], vec![2, 3]),
            (
                vec![("at", Condition::GreaterThan(text("2026-01-15")))],
                vec![2],
            ),
            (vec![("ok", Condition::Equals(Value::Bool(true)))], vec![1]),
            (
                vec![("id", Condition::In(vec![Value::Int(1), Value::Int(3)]))],
                vec![3, 1],
            ),
        ] {
            let query = query(filters);
            let result = driver.query_table(&query, page, &context).await.unwrap();
            let ids: Vec<_> = result.rows.iter().map(|row| row[0].clone()).collect();
            let expected: Vec<_> = expected.into_iter().map(Value::Int).collect();
            assert_eq!(ids, expected, "{query:?}");
        }
        let mut either = query(vec![
            ("id", Condition::Equals(Value::Int(1))),
            ("name", Condition::IsNull),
        ]);
        either.mode = MatchMode::Any;
        let matched = driver.query_table(&either, page, &context).await.unwrap();
        assert_eq!(matched.rows.len(), 2);

        let ten = query(vec![("n", Condition::Equals(text("10")))]);
        assert_eq!(driver.count_table(&ten, &context).await.unwrap(), 2);
        assert_eq!(
            driver.count_table(&query(vec![]), &context).await.unwrap(),
            3
        );

        let first = driver
            .query_table(&query(vec![]), PageRequest::new(0, 2), &context)
            .await
            .unwrap();
        assert_eq!((first.rows.len(), first.has_more), (2, true));

        // A value the column cannot hold is reported and the session survives.
        let bad = query(vec![("id", Condition::Equals(text("abc")))]);
        assert!(driver.query_table(&bad, page, &context).await.is_err());
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn read_only_sessions_reject_every_write() {
        let writer = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        for sql in [
            "DROP TABLE IF EXISTS locked",
            "CREATE TABLE locked (n int)",
            "CREATE OR REPLACE FUNCTION sneak() RETURNS int
             LANGUAGE sql AS 'INSERT INTO locked VALUES (1) RETURNING n'",
        ] {
            run(&writer, sql, page).await;
        }
        let reader = open_session("localhost", TlsMode::Prefer, None, "dbee", true)
            .await
            .unwrap();
        let rejected = async |sql: &str| {
            let outcome = reader.execute(sql, &[], page, &context).await;
            assert!(outcome.is_err(), "{sql}");
        };
        for sql in [
            "INSERT INTO locked VALUES (1)",
            "DROP TABLE locked",
            "DO $$ BEGIN INSERT INTO locked VALUES (1); END $$",
            "SELECT sneak()",
            "WITH a AS (INSERT INTO locked VALUES (1) RETURNING n) SELECT n FROM a",
            "EXPLAIN ANALYZE DELETE FROM locked",
        ] {
            rejected(sql).await;
        }
        // Nor is it needed to ask before running what only reads.
        let read = async |driver, sql| dbee_core::run_read(driver, sql, page, &context).await;
        assert_eq!(
            int(&read(&reader, "SELECT count(*) FROM locked").await.unwrap()),
            0
        );
        read(&reader, "EXPLAIN SELECT * FROM locked").await.unwrap();
        assert_eq!(
            read(&reader, "INSERT INTO locked VALUES (1)").await,
            Err(Error::ReadOnly)
        );
        assert_eq!(
            read(&reader, "SELECT 1; DROP TABLE locked").await,
            Err(Error::MultipleStatements)
        );
        // It reads like a query, so only the database can refuse it.
        assert!(read(&reader, "SELECT sneak()").await.is_err());
        assert!(matches!(
            read(&writer, "SELECT 1").await,
            Err(Error::InvalidInput { .. })
        ));

        // Changing the session default does not help.
        run(&reader, "SET default_transaction_read_only = off", page).await;
        rejected("SELECT sneak()").await;

        // Nor does a transaction of the user's own.
        for begin in ["BEGIN", "BEGIN READ WRITE"] {
            run(&reader, begin, page).await;
            rejected("SET TRANSACTION READ WRITE").await;
            run(&reader, "ROLLBACK", page).await;
            run(&reader, begin, page).await;
            rejected("SELECT sneak()").await;
            run(&reader, "ROLLBACK", page).await;
        }
        run(&reader, "BEGIN", page).await;
        run(&reader, "COMMIT AND CHAIN", page).await;
        rejected("SELECT sneak()").await;
        run(&reader, "ROLLBACK", page).await;

        let count = "SELECT count(*) FROM locked";
        assert_eq!(int(&run(&reader, count, page).await), 0);
        assert_eq!(
            reader.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        run(&writer, "DROP TABLE locked", page).await;
        run(&writer, "DROP FUNCTION sneak", page).await;
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn reads_autocomplete_metadata() {
        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        for sql in [
            "DROP SCHEMA IF EXISTS completion CASCADE",
            "CREATE SCHEMA completion",
            "CREATE TABLE completion.empty ()",
            "CREATE TABLE completion.t (id int, gone text, name varchar(10))",
            "ALTER TABLE completion.t DROP COLUMN gone",
            "CREATE FUNCTION completion.total(int) RETURNS int LANGUAGE sql AS 'SELECT $1'",
            "CREATE FUNCTION completion.total(text) RETURNS text LANGUAGE sql AS 'SELECT $1'",
            "CREATE FUNCTION completion.on_change() RETURNS trigger
             LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END'",
        ] {
            run(&driver, sql, page).await;
        }
        let metadata = driver.metadata(&context).await.unwrap();
        assert!(metadata.schemas.contains(&"completion".into()));
        let found: Vec<_> = metadata
            .tables
            .iter()
            .filter(|entry| entry.table.schema.as_deref() == Some("completion"))
            .collect();
        assert_eq!(found.len(), 2);
        assert!(found[0].columns.is_empty() && !found[0].unqualified);
        let columns: Vec<_> = found[1]
            .columns
            .iter()
            .map(|column| (column.name.as_str(), column.type_name.as_str()))
            .collect();
        assert_eq!(
            columns,
            [("id", "integer"), ("name", "character varying(10)")]
        );
        // Overloads are listed once and trigger functions not at all.
        let functions = |metadata: &dbee_core::Metadata| -> Vec<(String, bool)> {
            metadata
                .functions
                .iter()
                .filter(|function| function.schema == "completion")
                .map(|function| (function.name.clone(), function.unqualified))
                .collect()
        };
        assert_eq!(functions(&metadata), [("total".into(), false)]);

        let cache = dbee_core::MetadataCache::default();
        cache.get(&driver, &context).await.unwrap();
        run(&driver, "DROP FUNCTION completion.total(int)", page).await;
        run(&driver, "DROP FUNCTION completion.total(text)", page).await;
        let fresh = cache.refresh(&driver, &context).await.unwrap();
        assert!(functions(&fresh).is_empty());
        run(&driver, "DROP SCHEMA completion CASCADE", page).await;
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn exports_large_results_in_batches() {
        use dbee_core::{ExportFormat, ExportSource};

        let driver = open_session("localhost", TlsMode::Prefer, None, "dbee", true)
            .await
            .unwrap();
        let context = ExecutionContext::with_timeout(None);
        let path = std::env::temp_dir().join(format!("dbee-pg-{}.json", std::process::id()));
        let export = async |sql: &str| {
            let source = ExportSource::Query { sql: sql.into() };
            driver
                .export(&source, ExportFormat::Json, &path, &context)
                .await
        };
        let many = "SELECT n, NULL::text AS empty FROM generate_series(1, 2500) AS n";
        assert_eq!(export(many).await, Ok(2500));
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.ends_with("{\"n\":2500,\"empty\":null}\n]\n"));

        // A failure after the first batch keeps the previous file.
        let late = "SELECT 1 / (2000 - n) FROM generate_series(1, 2500) AS n";
        assert!(export(late).await.is_err());
        assert!(export("DELETE FROM nowhere").await.is_err());
        assert!(export("SELECT 1; SELECT 2").await.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written);
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn imports_all_rows_or_none() {
        use dbee_core::CsvImport;

        let driver = session().await;
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        for sql in [
            "CREATE TEMP TABLE parent (id int PRIMARY KEY)",
            "INSERT INTO parent VALUES (1)",
            "CREATE TEMP TABLE t (n int PRIMARY KEY, p int REFERENCES parent,
                                  name text, raw bytea)",
        ] {
            run(&driver, sql, page).await;
        }
        let path = std::env::temp_dir().join(format!("dbee-pg-{}.csv", std::process::id()));
        let import = CsvImport {
            table: TableRef {
                schema: None,
                name: "t".into(),
            },
            columns: ["n", "p", "name", "raw"].map(|c| Some(c.into())).into(),
            header: false,
        };
        let load = async |rows: Vec<String>| {
            std::fs::write(&path, rows.join("\n")).unwrap();
            driver.import_csv(&import, &path, &context).await
        };
        let rows = |from: u32, to: u32| -> Vec<String> {
            (from..=to).map(|n| format!("{n},1,\"\",\\x00ff")).collect()
        };
        assert_eq!(load(rows(1, 100)).await, Ok(100));

        // A type, a duplicate, a foreign key and a short row, past one batch.
        for bad in ["x,1,,", "150,1,,", "500,2,,", "500,1"] {
            let mut file = rows(101, 200);
            file[69] = bad.into();
            let outcome = load(file).await;
            assert!(
                matches!(outcome, Err(Error::ImportRow { line: 70, .. })),
                "{bad}: {outcome:?}"
            );
        }
        let stored = "SELECT count(*) FROM t WHERE name = '' AND raw = '\\x00ff'";
        assert_eq!(int(&run(&driver, stored, page).await), 100);
        assert_eq!(
            driver.transaction_state(&context).await.unwrap(),
            TransactionState::Idle
        );
        std::fs::remove_file(path).unwrap();
    }
}
