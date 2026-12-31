//! Server settings and the sessions opened from them.

use std::{
    future::{Future, pending},
    path::Path,
    pin::pin,
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use dbee_core::{
    CancellationToken, ChangeSet, ConnectionParams, CsvImport, DescriptionChange, Dialer, Driver,
    Error, ExecutionContext, ExportFile, ExportFormat, ExportSource, ImportRows, Metadata,
    PageRequest, PlannedStatement, ReferencingKey, Result, ResultPage, SchemaDiagram, SqlDialect,
    SqlDriver, TableQuery, TableRef, TableStructure, TableSummary, TlsMode, TransactionState,
    Value,
};
use mysql_async::{Conn, DriverError, OptsBuilder, SslOpts, prelude::Queryable};
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::{Mutex, MutexGuard};

use crate::{
    definition,
    error::{connection_error, query_error},
    execute::{self, Window, blocking},
    schema,
    tunnel::Forward,
    value,
};

// How long a stopped statement may take to answer before the session is given up.
const GRACE: Duration = Duration::from_secs(5);

// Rows of an export held in memory at once.
const BATCH: usize = 1_000;

/// Settings of a MySQL server, ready to open sessions.
#[derive(Clone)]
pub struct MysqlConnector {
    host: String,
    port: u16,
    database: String,
    user: String,
    password: Option<SecretString>,
    tls: TlsMode,
    root_certificate: Option<std::path::PathBuf>,
    read_only: bool,
    // `None` to connect directly.
    dialer: Option<Arc<dyn Dialer>>,
}

impl MysqlConnector {
    /// Prepares the settings without connecting. With `read_only`, sessions
    /// only accept queries and transaction control, and are read-only on the
    /// server so it also rejects writes made by functions.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if `params` are not for MySQL or are
    /// incomplete.
    pub fn new(
        params: &ConnectionParams,
        password: Option<&SecretString>,
        read_only: bool,
    ) -> Result<Self> {
        params.validate()?;
        let ConnectionParams::Mysql {
            host,
            port,
            database,
            user,
            tls,
            root_certificate,
        } = params
        else {
            return Err(Error::InvalidInput {
                message: "not a MySQL connection".into(),
            });
        };
        Ok(Self {
            host: host.clone(),
            port: *port,
            database: database.clone(),
            user: user.clone(),
            password: password.cloned(),
            tls: *tls,
            root_certificate: root_certificate.clone(),
            read_only,
            dialer: None,
        })
    }

    /// Reaches the server through `dialer`, such as an SSH tunnel. The host and
    /// port are then resolved on its far side. Each connection passes through
    /// a loopback port that closes once it is taken.
    #[must_use]
    pub fn through(mut self, dialer: Arc<dyn Dialer>) -> Self {
        self.dialer = Some(dialer);
        self
    }

    /// Opens a new session, independent of any other.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the server is unreachable or rejects the
    /// login or TLS, [`Error::Cancelled`] or [`Error::Timeout`].
    pub async fn connect(&self, context: &ExecutionContext) -> Result<MysqlDriver> {
        let session = context.run(self.open()).await?;
        Ok(MysqlDriver {
            session: Mutex::new(Some(session)),
            connector: self.clone(),
        })
    }

    async fn open(&self) -> Result<Session> {
        match self.attempt(self.tls != TlsMode::Disable).await? {
            Ok(session) => Ok(session),
            // `prefer` only goes without TLS when the server has none.
            Err(mysql_async::Error::Driver(DriverError::NoClientSslFlagFromServer))
                if self.tls == TlsMode::Prefer =>
            {
                self.attempt(false).await?.map_err(connection_error)
            }
            Err(error) => Err(connection_error(error)),
        }
    }

    // The outer error is of the tunnel, the inner one of the client.
    async fn attempt(&self, encrypt: bool) -> Result<mysql_async::Result<Session>> {
        let forward = match &self.dialer {
            Some(dialer) => {
                let host = self.host.clone();
                Some(Forward::open(dialer.clone(), host, self.port).await?)
            }
            None => None,
        };
        // Without backslash escapes, strings would not end where dbee reads them.
        let mut init =
            vec!["SET SESSION sql_mode = REPLACE(@@sql_mode, 'NO_BACKSLASH_ESCAPES', '')"];
        if self.read_only {
            init.push("SET SESSION TRANSACTION READ ONLY");
        }
        let (host, port) = match &forward {
            Some(forward) => ("127.0.0.1", forward.port()),
            None => (self.host.as_str(), self.port),
        };
        let password = self.password.as_ref().map(ExposeSecret::expose_secret);
        let options = OptsBuilder::default()
            .ip_or_hostname(host)
            .tcp_port(port)
            .user((!self.user.is_empty()).then_some(self.user.as_str()))
            .pass(password)
            .db_name((!self.database.is_empty()).then_some(self.database.as_str()))
            .prefer_socket(false)
            // Updates report the rows matched, not only the ones that differ.
            .client_found_rows(true)
            .init(init)
            .ssl_opts(encrypt.then(|| self.ssl()));
        Ok(Conn::new(options).await.map(|conn| Session {
            conn,
            _forward: forward,
            broken: false,
            locked: false,
        }))
    }

    fn ssl(&self) -> SslOpts {
        let mut ssl = SslOpts::default();
        if self.tls == TlsMode::VerifyFull {
            if let Some(path) = &self.root_certificate {
                ssl = ssl
                    .with_root_certs(vec![path.clone().into()])
                    .with_disable_built_in_roots(true);
            }
        } else {
            // Like `mysql`, only full verification authenticates the server.
            ssl = ssl
                .with_danger_accept_invalid_certs(true)
                .with_danger_skip_domain_validation(true);
        }
        if self.dialer.is_some() {
            // The certificate names the server, not the loopback.
            ssl = ssl.with_danger_tls_hostname_override(Some(self.host.clone()));
        }
        ssl
    }

    // Stops the `target` of a session: its statement or all of it. Best effort:
    // the caller already has its answer.
    async fn kill(&self, target: &str, id: u32) {
        let limit = ExecutionContext::default();
        let _ = limit
            .run(async {
                let mut session = self.open().await?;
                execute::command(&mut session.conn, &format!("KILL {target} {id}")).await?;
                session.conn.disconnect().await.map_err(connection_error)
            })
            .await;
    }
}

struct Session {
    conn: Conn,
    // Holds the tunnel open for as long as the connection.
    _forward: Option<Forward>,
    // A statement did not stop, so the protocol is in an unknown state.
    broken: bool,
    // Tables may be locked by the user; starting a transaction releases them.
    locked: bool,
}

/// One session on a MySQL server.
pub struct MysqlDriver {
    // `None` once closed. One request at a time uses the session, so a
    // cancellation can only hit the request that asked for it.
    session: Mutex<Option<Session>>,
    // Cancelling opens a second connection.
    connector: MysqlConnector,
}

impl MysqlDriver {
    // Waits for the session to be free, within the limits of `context`.
    async fn session(&self, context: &ExecutionContext) -> Result<MutexGuard<'_, Option<Session>>> {
        context.run(async { Ok(self.session.lock().await) }).await
    }

    // Runs `request` and, if it is cancelled or times out, has the server stop
    // it and waits for its answer. `stop` tells loops between statements.
    async fn watch<T>(
        &self,
        id: u32,
        context: &ExecutionContext,
        stop: &CancellationToken,
        request: impl Future<Output = Result<T>>,
    ) -> (Result<T>, bool) {
        let mut request = pin!(request);
        tokio::select! {
            // Checked first so a cancelled request never starts.
            biased;
            Err(error) = context.run(pending::<Result<()>>()) => {
                stop.cancel();
                self.connector.kill("QUERY", id).await;
                let stuck = tokio::time::timeout(GRACE, request).await.is_err();
                if stuck {
                    // Ends its transaction and releases its locks.
                    self.connector.kill("CONNECTION", id).await;
                }
                (Err(error), stuck)
            }
            outcome = &mut request => (outcome, false),
        }
    }

    // `watch` over the connection of `session`.
    async fn supervise<T>(
        &self,
        session: &mut Session,
        context: &ExecutionContext,
        request: impl AsyncFnOnce(&mut Conn) -> Result<T>,
    ) -> Result<T> {
        context.run(async { Ok(()) }).await?;
        let id = session.conn.id();
        let stop = CancellationToken::new();
        let (outcome, stuck) = self
            .watch(id, context, &stop, request(&mut session.conn))
            .await;
        session.broken |= stuck;
        outcome
    }

    // Only what cannot write is let through, and always in a read-only
    // transaction.
    async fn run_read_only(
        &self,
        session: &mut Session,
        sql: &str,
        params: &[Value],
        window: Window,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        // Not cancellable: stopping halfway could leave a transaction open.
        let setup = ExecutionContext::default();
        match SqlDialect::Mysql.first_keyword(sql).as_str() {
            "select" | "with" | "table" | "values" | "show" | "explain" | "describe" | "desc" => {
                if writes_files(sql) {
                    return Err(Error::ReadOnly);
                }
                let idle = self
                    .supervise(session, &setup, execute::transaction_state)
                    .await?
                    == TransactionState::Idle;
                if idle {
                    self.command(session, "START TRANSACTION READ ONLY").await?;
                }
                let outcome = self
                    .supervise(session, context, async |conn| {
                        execute::run(conn, sql, params, window).await
                    })
                    .await;
                if idle && !session.broken {
                    self.command(session, "ROLLBACK").await?;
                }
                outcome
            }
            // Their own statement could ask for a transaction that writes.
            "begin" | "start" => {
                self.command(session, "START TRANSACTION READ ONLY").await?;
                Ok(ResultPage {
                    rows_affected: Some(0),
                    ..ResultPage::default()
                })
            }
            "set" if only_sets_names(sql) => {
                self.supervise(session, context, async |conn| {
                    execute::run(conn, sql, params, window).await
                })
                .await
            }
            "commit" | "rollback" | "savepoint" | "release" | "use" => {
                self.supervise(session, context, async |conn| {
                    execute::run(conn, sql, params, window).await
                })
                .await
            }
            // Other `SET` can change the server or make the session writable.
            _ => Err(Error::ReadOnly),
        }
    }

    async fn command(&self, session: &mut Session, sql: &str) -> Result<()> {
        let setup = ExecutionContext::default();
        self.supervise(session, &setup, async |conn| {
            execute::command(conn, sql).await
        })
        .await
    }

    async fn run(
        &self,
        sql: &str,
        params: &[Value],
        window: Window,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        if self.connector.read_only {
            self.run_read_only(session, sql, params, window, context)
                .await
        } else {
            self.run_writable(session, sql, params, window, context)
                .await
        }
    }

    // Another page runs the statement again, so one is only offered when a
    // read-only transaction accepts it, which proves that it writes nothing.
    async fn run_writable(
        &self,
        session: &mut Session,
        sql: &str,
        params: &[Value],
        mut window: Window,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        if window.pageable {
            let setup = ExecutionContext::default();
            let wrap =
                !session.locked && self.supervise(session, &setup, execute::can_wrap).await?;
            if wrap {
                self.command(session, "START TRANSACTION READ ONLY").await?;
                let outcome = self
                    .supervise(session, context, async |conn| {
                        execute::run(conn, sql, params, window).await
                    })
                    .await;
                if !session.broken {
                    self.command(session, "ROLLBACK").await?;
                }
                // It writes, so it runs again where it can, only this once.
                if !matches!(outcome, Err(Error::ReadOnly)) {
                    return outcome;
                }
            }
            window = window.single_page();
        }
        let result = self
            .supervise(session, context, async |conn| {
                execute::run(conn, sql, params, window).await
            })
            .await?;
        match SqlDialect::Mysql.first_keyword(sql).as_str() {
            // `FLUSH TABLES .. WITH READ LOCK` locks them too.
            "lock" | "flush" => session.locked = true,
            "unlock" | "begin" | "start" => session.locked = false,
            _ => {}
        }
        Ok(result)
    }

    // Runs `request` atomically: its changes are kept only if `keep` says so.
    async fn atomically<T>(
        &self,
        session: &mut Session,
        context: &ExecutionContext,
        request: impl AsyncFnOnce(&mut Conn, &CancellationToken) -> Result<T>,
        keep: impl FnOnce(&T) -> bool,
    ) -> Result<T> {
        require_unlocked(session)?;
        // Not cancellable: stopping halfway could leave a transaction open.
        let setup = ExecutionContext::default();
        let scope = self
            .supervise(session, &setup, async |conn| {
                execute::begin(conn, false).await
            })
            .await?;
        context.run(async { Ok(()) }).await?;
        let id = session.conn.id();
        let stop = CancellationToken::new();
        let (outcome, stuck) = self
            .watch(id, context, &stop, request(&mut session.conn, &stop))
            .await;
        session.broken |= stuck;
        let succeeded = outcome.as_ref().is_ok_and(keep);
        // A broken session rolls back when its connection drops.
        let mut ended = Ok(());
        if !session.broken {
            ended = self
                .supervise(session, &setup, async |conn| {
                    execute::end(conn, scope, succeeded).await
                })
                .await;
            // A late cancellation can hit the clean-up instead of the statement.
            if ended.is_err() && !succeeded {
                ended = self
                    .supervise(session, &setup, async |conn| {
                        execute::end(conn, scope, false).await
                    })
                    .await;
            }
        }
        let value = outcome?;
        ended?;
        Ok(value)
    }

    // "All or nothing" cannot be promised for an engine without transactions.
    async fn require_transactions(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<()> {
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        let transactional = self
            .supervise(session, context, async |conn| {
                schema::is_transactional(conn, table).await
            })
            .await?;
        if transactional {
            Ok(())
        } else {
            Err(Error::InvalidInput {
                message: "the table does not support transactions, so changes cannot be undone"
                    .into(),
            })
        }
    }

    async fn catalog<T>(
        &self,
        context: &ExecutionContext,
        request: impl AsyncFnOnce(&mut Conn) -> Result<T>,
    ) -> Result<T> {
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        self.supervise(session, context, request).await
    }
}

// `INTO OUTFILE` writes on the server, even in a read-only transaction. A name
// holding these words is refused too, which only costs the user a retry.
fn writes_files(sql: &str) -> bool {
    let lower = sql.to_ascii_lowercase();
    lower.contains("outfile") || lower.contains("dumpfile")
}

// Only `SET NAMES charset [COLLATE collation]`: a comma could add any variable.
fn only_sets_names(sql: &str) -> bool {
    let lower = sql.trim().trim_end_matches(';').to_ascii_lowercase();
    let name = |word: &str| {
        word.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '\'' | '"' | '`'))
    };
    match lower.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["set", "names", charset] => name(charset),
        ["set", "names", charset, "collate", collation] => name(charset) && name(collation),
        _ => false,
    }
}

fn require_unlocked(session: &Session) -> Result<()> {
    if session.locked {
        return Err(Error::InvalidInput {
            message: "unlock the tables first, or this would release them".into(),
        });
    }
    Ok(())
}

fn open(session: &mut Option<Session>) -> Result<&mut Session> {
    session
        .as_mut()
        .filter(|session| !session.broken)
        .ok_or_else(|| Error::Connection {
            message: "the connection is closed".into(),
        })
}

#[async_trait]
impl Driver for MysqlDriver {
    async fn ping(&self, context: &ExecutionContext) -> Result<()> {
        self.catalog(context, async |conn| conn.ping().await.map_err(query_error))
            .await
    }

    async fn close(&self) -> Result<()> {
        let Some(session) = self.session.lock().await.take() else {
            return Ok(());
        };
        if session.broken {
            return Ok(());
        }
        // Tells the server goodbye; the tunnel closes after it.
        session.conn.disconnect().await.map_err(connection_error)
    }
}

#[async_trait]
impl SqlDriver for MysqlDriver {
    fn dialect(&self) -> SqlDialect {
        SqlDialect::Mysql
    }

    fn read_only(&self) -> bool {
        self.connector.read_only
    }

    async fn query_table(
        &self,
        query: &TableQuery,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let structure = self.describe_table(&query.table, context).await?;
        let plan = query.plan(&structure, self.dialect(), page)?;
        self.run(&plan.sql, &plan.params, Window::planned(page), context)
            .await
    }

    async fn count_table(&self, query: &TableQuery, context: &ExecutionContext) -> Result<u64> {
        let structure = self.describe_table(&query.table, context).await?;
        let plan = query.plan_count(&structure, self.dialect())?;
        let window = Window::planned(PageRequest::new(0, 1));
        self.run(&plan.sql, &plan.params, window, context)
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
            ExportSource::Query { sql }
                if matches!(
                    SqlDialect::Mysql.first_keyword(sql).as_str(),
                    "select" | "with" | "table" | "values"
                ) && !writes_files(sql) =>
            {
                PlannedStatement {
                    sql: sql.clone(),
                    params: Vec::new(),
                    targets_one_row: false,
                    preview: String::new(),
                }
            }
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
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        require_unlocked(session)?;
        let setup = ExecutionContext::default();
        // Rolled back afterwards, so exporting a query never writes.
        let scope = self
            .supervise(session, &setup, async |conn| {
                execute::begin(conn, true).await
            })
            .await?;
        let path = path.to_owned();
        let outcome = self
            .supervise(session, context, async |conn| {
                stream(conn, &plan, format, path).await
            })
            .await;
        let ended = if session.broken {
            Ok(())
        } else {
            self.supervise(session, &setup, async |conn| {
                execute::end(conn, scope, false).await
            })
            .await
        };
        let file = outcome?;
        ended?;
        blocking(move || file.finish()).await
    }

    async fn import_csv(
        &self,
        import: &CsvImport,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64> {
        if self.connector.read_only {
            return Err(Error::ReadOnly);
        }
        let structure = self.describe_table(&import.table, context).await?;
        self.require_transactions(&import.table, context).await?;
        let (import, path, dialect) = (import.clone(), path.to_owned(), self.dialect());
        let rows = blocking(move || ImportRows::open(&import, &path, &structure, dialect)).await?;
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        self.atomically(
            session,
            context,
            async |conn, stop| execute::insert_all(conn, rows, stop).await,
            |_| true,
        )
        .await
    }

    async fn apply_changes(&self, changes: &ChangeSet, context: &ExecutionContext) -> Result<u64> {
        if self.connector.read_only {
            return Err(Error::ReadOnly);
        }
        let plan = self.plan_changes(changes, context).await?;
        self.require_transactions(&changes.table, context).await?;
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        self.atomically(
            session,
            context,
            async |conn, _| execute::apply(conn, &plan).await,
            Option::is_some,
        )
        .await?
        .ok_or(Error::RowMismatch)
    }

    async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>> {
        self.catalog(context, schema::list_tables).await
    }

    async fn metadata(&self, context: &ExecutionContext) -> Result<Metadata> {
        self.catalog(context, async |conn| {
            schema::metadata(conn, Metadata::MAX_COLUMNS).await
        })
        .await
    }

    async fn describe_table(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<TableStructure> {
        self.catalog(context, async |conn| {
            schema::describe_table(conn, table).await
        })
        .await?
        .ok_or_else(|| Error::InvalidInput {
            message: "table does not exist".into(),
        })
    }

    async fn plan_description(
        &self,
        change: &DescriptionChange,
        context: &ExecutionContext,
    ) -> Result<String> {
        if self.connector.read_only {
            return Err(Error::ReadOnly);
        }
        let invalid = |message: &str| Error::InvalidInput {
            message: message.into(),
        };
        // `ALTER TABLE` would commit it.
        if self.transaction_state(context).await? != TransactionState::Idle {
            return Err(invalid(
                "MySQL commits the open transaction to change a table: end it first",
            ));
        }
        let dialect = self.dialect();
        let table = dialect.quote_table(&change.table)?;
        let create = self
            .catalog(context, async |conn| {
                schema::create_statement(conn, &change.table, &table).await
            })
            .await?
            .ok_or_else(|| invalid("only tables have descriptions in MySQL"))?;
        let text = change.text()?.map(|text| dialect.quote_text(text));
        let text = text.transpose()?;
        // `INPLACE` makes MySQL refuse instead of rewriting the rows.
        let Some(column) = &change.column else {
            let text = text.as_deref().unwrap_or("''");
            return Ok(format!(
                "ALTER TABLE {table} COMMENT = {text}, ALGORITHM = INPLACE"
            ));
        };
        let definition = definition::column_definition(&create, column)
            .ok_or_else(|| invalid("the definition of the column cannot be repeated exactly"))?;
        let column = dialect.quote_identifier(column)?;
        let comment = text.map_or_else(String::new, |text| format!(" COMMENT {text}"));
        Ok(format!(
            "ALTER TABLE {table} MODIFY COLUMN {column} {definition}{comment}, ALGORITHM = INPLACE"
        ))
    }

    async fn referencing_keys(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<Vec<ReferencingKey>> {
        self.catalog(context, async |conn| {
            schema::referencing_keys(conn, table).await
        })
        .await
    }

    async fn diagram(
        &self,
        schema: Option<&str>,
        context: &ExecutionContext,
    ) -> Result<SchemaDiagram> {
        self.catalog(context, async |conn| schema::diagram(conn, schema).await)
            .await
    }

    async fn transaction_state(&self, context: &ExecutionContext) -> Result<TransactionState> {
        self.catalog(context, execute::transaction_state).await
    }

    async fn execute(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        self.run(sql, params, Window::of(page, sql), context).await
    }

    async fn execute_expecting(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        expected: Option<u64>,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        if self.connector.read_only {
            return Err(Error::ReadOnly);
        }
        // Anything else could commit on its own, such as `DROP`.
        if !SqlDialect::Mysql.counts_changes(sql) {
            return Err(Error::InvalidInput {
                message: "only an UPDATE or DELETE can be undone".into(),
            });
        }
        let mut guard = self.session(context).await?;
        let session = open(&mut guard)?;
        // A trigger or join could write to any table, and it would stay written.
        let unsafe_to_undo = self
            .supervise(session, context, schema::has_non_transactional)
            .await?;
        if unsafe_to_undo {
            return match expected {
                // The count is unknown, and nothing runs.
                None => Ok(ResultPage::default()),
                Some(_) => Err(Error::InvalidInput {
                    message: "a table without transactions prevents undoing this statement".into(),
                }),
            };
        }
        let window = Window::of(page, sql);
        self.atomically(
            session,
            context,
            async |conn, _| execute::run(conn, sql, params, window).await,
            |result| expected.is_some() && result.rows_affected == expected,
        )
        .await
    }
}

// Copies the rows of `plan` into a file, still to be finished.
async fn stream(
    conn: &mut Conn,
    plan: &PlannedStatement,
    format: ExportFormat,
    path: std::path::PathBuf,
) -> Result<ExportFile> {
    let params: Vec<_> = plan.params.iter().map(value::parameter).collect();
    let mut result = conn
        .exec_iter(plan.sql.as_str(), params)
        .await
        .map_err(query_error)?;
    let fields = result.columns();
    let fields = fields.as_deref().unwrap_or_default();
    let columns: Vec<_> = fields.iter().map(value::column).collect();
    let mut file = blocking(move || ExportFile::create(&path, format, &columns)).await?;
    loop {
        let mut rows = Vec::with_capacity(BATCH);
        while rows.len() < BATCH
            && let Some(row) = result.next().await.map_err(query_error)?
        {
            let values: Vec<Value> = fields
                .iter()
                .zip(row.unwrap())
                .map(|(field, raw)| value::decode(field, raw))
                .collect();
            rows.push(values);
        }
        let last = rows.len() < BATCH;
        file = blocking(move || {
            rows.iter().try_for_each(|row| file.row(row))?;
            Ok(file)
        })
        .await?;
        if last {
            result.drop_result().await.map_err(query_error)?;
            return Ok(file);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod names_tests {
    use super::only_sets_names;

    #[test]
    fn set_names_cannot_carry_other_variables() {
        assert!(only_sets_names("SET NAMES utf8mb4;"));
        assert!(only_sets_names("set names 'utf8mb4' collate utf8mb4_bin"));
        for sql in [
            "SET NAMES utf8mb4, autocommit = 0",
            "SET NAMES utf8mb4,@@global.max_connections=1",
            "SET NAMES utf8mb4; SET GLOBAL max_connections = 1",
            "SET autocommit = 0",
        ] {
            assert!(!only_sets_names(sql), "{sql}");
        }
    }
}
