//! Commands of the PostgreSQL and SQLite sessions.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use dbee_core::{
    ChangeSet, Column, CsvImport, Error, ExecutionContext, ExportFormat, ExportSource, Metadata,
    PageRequest, PlannedStatement, ReferencingKey, Result, ResultPage, SchemaDiagram,
    ScriptOutcome, ScriptStatement, SqlDialect, SqlDriver, StatementRun, TableQuery, TableRef,
    TableStructure, TableSummary, TransactionState, Value, run_script,
};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};
use ts_rs::TS;

use crate::{
    commands::blocking,
    connect::Database,
    descriptions,
    session::{Session, record},
    state::AppState,
};

// Rows per channel message, so a large page does not freeze the interface.
const CHUNK: usize = 500;

// Longest wait for the rows a statement would affect. Its locks are held
// meanwhile, and the user can decide without the number.
const COUNT_TIMEOUT: Duration = Duration::from_secs(5);

/// Runs `sql` in `driver`. Refuses a destructive statement that the user has not confirmed, and
/// sends the values of its named parameters apart from it. An update or
/// delete confirmed for `expected_rows` is undone and asked about again if
/// it affects another number.
pub(crate) async fn execute_confirmed(
    driver: &dyn SqlDriver,
    sql: &str,
    parameters: &BTreeMap<String, String>,
    page: PageRequest,
    confirmed: bool,
    expected_rows: Option<u64>,
    context: &ExecutionContext,
) -> Result<ResultPage> {
    let dialect = driver.dialect();
    // The checks below only see the first one.
    if dialect.statements(sql).len() > 1 {
        return Err(Error::MultipleStatements);
    }
    let (bound, params) = dialect.bind_parameters(sql, parameters)?;
    let Some(reason) = dialect.destructive(sql) else {
        return driver.execute(&bound, &params, page, context).await;
    };
    let countable = dialect.counts_changes(sql);
    if !confirmed {
        let mut rows = None;
        if countable {
            let brief = ExecutionContext {
                cancellation: context.cancellation.clone(),
                timeout: context.timeout.min(COUNT_TIMEOUT),
            };
            let counted = driver
                .execute_expecting(&bound, &params, page, None, &brief)
                .await;
            rows = match counted {
                Ok(result) => result.rows_affected,
                Err(Error::Timeout) => None,
                // It would fail the same way once confirmed.
                Err(error) => return Err(error),
            };
        }
        return Err(Error::Unconfirmed { reason, rows });
    }
    if !countable || expected_rows.is_none() {
        return driver.execute(&bound, &params, page, context).await;
    }
    let result = driver
        .execute_expecting(&bound, &params, page, expected_rows, context)
        .await?;
    if result.rows_affected != expected_rows {
        let rows = result.rows_affected;
        return Err(Error::Unconfirmed { reason, rows });
    }
    Ok(result)
}

impl Session {
    async fn execute(
        &self,
        sql: &str,
        parameters: &BTreeMap<String, String>,
        page: PageRequest,
        confirmed: bool,
        expected_rows: Option<u64>,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let driver = self.database.sql()?;
        execute_confirmed(
            driver,
            sql,
            parameters,
            page,
            confirmed,
            expected_rows,
            context,
        )
        .await
    }

    // The statements of `script`, once the user has confirmed those that
    // destroy something. Nothing has run if it fails.
    fn prepare_script(
        &self,
        script: &str,
        parameters: &BTreeMap<String, String>,
        confirmed: bool,
    ) -> Result<Vec<ScriptStatement>> {
        let dialect = self.database.sql()?.dialect();
        let bound = dialect.bind_script(script, parameters)?;
        let statements = dialect.destructive_statements(script);
        if !confirmed && !statements.is_empty() {
            return Err(Error::UnconfirmedScript { statements });
        }
        Ok(bound)
    }
}

/// The SQL variant a statement is read in, as the interface names it.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Dialect {
    Postgres,
    Sqlite,
    Mysql,
}

/// The named parameters of `sql`, such as `email` for `:email`, which the
/// interface asks values for before it runs the statement.
#[tauri::command]
pub(crate) async fn statement_parameters(dialect: Dialect, sql: String) -> Vec<String> {
    match dialect {
        Dialect::Postgres => SqlDialect::Postgres,
        Dialect::Sqlite => SqlDialect::Sqlite,
        Dialect::Mysql => SqlDialect::Mysql,
    }
    .parameters(&sql)
}

/// A piece of a result. `Done` is always the last one.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ResultEvent {
    Columns {
        columns: Vec<Column>,
    },
    Rows {
        rows: Vec<Vec<Value>>,
    },
    Done {
        has_more: bool,
        rows_affected: Option<u64>,
        /// From the call to the last row, in milliseconds.
        duration_ms: u64,
    },
}

/// What happens while a script runs. `Done` is always the last one.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ScriptEvent {
    /// Its statements as they were written. The others refer to their position.
    Started {
        statements: Vec<String>,
    },
    Finished {
        index: usize,
        rows_affected: Option<u64>,
        duration_ms: u64,
    },
    /// The script stopped here, and the statements after this one did not run.
    Failed {
        index: usize,
        error: Error,
    },
    /// The statement whose rows follow, the last one that returned any.
    Result {
        index: usize,
        columns: Vec<Column>,
        has_more: bool,
    },
    Rows {
        rows: Vec<Vec<Value>>,
    },
    Done,
}

fn chunks(rows: Vec<Vec<Value>>) -> impl Iterator<Item = Vec<Vec<Value>>> {
    let mut rows = rows.into_iter();
    std::iter::from_fn(move || {
        let chunk: Vec<_> = rows.by_ref().take(CHUNK).collect();
        (!chunk.is_empty()).then_some(chunk)
    })
}

// What is left to tell once the statements have run.
fn script_events(outcome: ScriptOutcome) -> impl Iterator<Item = ScriptEvent> {
    let failed = outcome
        .failure
        .map(|(index, error)| ScriptEvent::Failed { index, error });
    let result = outcome.result.into_iter().flat_map(|(index, page)| {
        std::iter::once(ScriptEvent::Result {
            index,
            columns: page.columns,
            has_more: page.has_more,
        })
        .chain(chunks(page.rows).map(|rows| ScriptEvent::Rows { rows }))
    });
    failed
        .into_iter()
        .chain(result)
        .chain(std::iter::once(ScriptEvent::Done))
}

pub(crate) fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

pub(crate) fn undelivered(error: &tauri::Error) -> Error {
    Error::Connection {
        message: error.to_string(),
    }
}

pub(crate) fn events(page: ResultPage, duration_ms: u64) -> impl Iterator<Item = ResultEvent> {
    let chunks = chunks(page.rows).map(|rows| ResultEvent::Rows { rows });
    std::iter::once(ResultEvent::Columns {
        columns: page.columns,
    })
    .chain(chunks)
    .chain(std::iter::once(ResultEvent::Done {
        has_more: page.has_more,
        rows_affected: page.rows_affected,
        duration_ms,
    }))
}

// The time the user waited, so it includes reaching the database.
fn send(channel: &Channel<ResultEvent>, page: ResultPage, started: Instant) -> Result<()> {
    events(page, milliseconds(started.elapsed()))
        .try_for_each(|event| channel.send(event).map_err(|error| undelivered(&error)))
}

// `None` keeps the timeout of the connection and `Some(0)` removes the limit,
// so the editor can change it for one statement without saving the connection.
fn statement_context(session: &Session, timeout_seconds: Option<u32>) -> ExecutionContext {
    match timeout_seconds {
        None => session.settings.query_context(),
        Some(0) => ExecutionContext::with_timeout(None),
        Some(seconds) => ExecutionContext::with_timeout(Some(Duration::from_secs(seconds.into()))),
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn execute(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    sql: String,
    parameters: BTreeMap<String, String>,
    page: PageRequest,
    confirmed: bool,
    expected_rows: Option<u64>,
    timeout_seconds: Option<u32>,
    on_result: Channel<ResultEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, statement_context(&session, timeout_seconds));
    let started = Instant::now();
    // History keeps the names, never the values.
    let outcome = session
        .execute(
            &sql,
            &parameters,
            page,
            confirmed,
            expected_rows,
            &running.context,
        )
        .await;
    // Later pages repeat a statement already recorded. An unconfirmed one was
    // not applied, and neither was a script, which the interface then runs as one.
    let applied = !matches!(
        outcome,
        Err(Error::Unconfirmed { .. } | Error::MultipleStatements)
    );
    if page.offset() == 0 && applied {
        record(&state, &session, sql, started, outcome.is_ok()).await;
    }
    send(&on_result, outcome?, started)
}

/// Runs a query the user did not write, such as one of a model, without asking.
/// It is refused as [`Error::ReadOnly`] unless it only reads.
#[tauri::command]
pub(crate) async fn read_query(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    sql: String,
    page: PageRequest,
    timeout_seconds: Option<u32>,
    on_result: Channel<ResultEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, statement_context(&session, timeout_seconds));
    let started = Instant::now();
    let result = session.read(&state, &sql, page, &running.context).await?;
    send(&on_result, result, started)
}

/// Runs the statements of `sql` in order until one fails, which is an event and
/// not an error of the command: the ones before it already ran.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn execute_script(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    sql: String,
    parameters: BTreeMap<String, String>,
    page_size: u32,
    confirmed: bool,
    timeout_seconds: Option<u32>,
    on_event: Channel<ScriptEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, statement_context(&session, timeout_seconds));
    let statements = session.prepare_script(&sql, &parameters, confirmed)?;
    let driver = session.database.sql()?;
    let written = driver.dialect().statements(&sql);
    on_event
        .send(ScriptEvent::Started {
            statements: written.into_iter().map(str::to_owned).collect(),
        })
        .map_err(|error| undelivered(&error))?;
    let started = Instant::now();
    let finished = |run: StatementRun| {
        // Without a window to tell, the script still runs as confirmed.
        let _ = on_event.send(ScriptEvent::Finished {
            index: run.index,
            rows_affected: run.rows_affected,
            duration_ms: milliseconds(run.duration),
        });
    };
    let outcome = run_script(driver, &statements, page_size, &running.context, finished).await;
    record(&state, &session, sql, started, outcome.failure.is_none()).await;
    script_events(outcome)
        .try_for_each(|event| on_event.send(event).map_err(|error| undelivered(&error)))
}

#[tauri::command]
pub(crate) async fn query_table(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    query: TableQuery,
    page: PageRequest,
    on_result: Channel<ResultEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.sql()?;
    let started = Instant::now();
    send(
        &on_result,
        driver.query_table(&query, page, &running.context).await?,
        started,
    )
}

#[tauri::command]
pub(crate) async fn count_table(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    query: TableQuery,
) -> Result<u64> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.sql()?;
    driver.count_table(&query, &running.context).await
}

// Exports and imports take as long as the data needs, but can be cancelled.
#[tauri::command]
pub(crate) async fn export_rows(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    source: ExportSource,
    format: ExportFormat,
    path: PathBuf,
) -> Result<u64> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(None));
    let driver = session.database.sql()?;
    driver
        .export(&source, format, &path, &running.context)
        .await
}

/// Exports a query of a conversation in the read-only session.
#[tauri::command]
pub(crate) async fn export_query(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    sql: String,
    format: ExportFormat,
    path: PathBuf,
) -> Result<u64> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(None));
    session
        .export(&state, &sql, format, &path, &running.context)
        .await
}

#[tauri::command]
pub(crate) async fn import_csv(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    import: CsvImport,
    path: PathBuf,
) -> Result<u64> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(None));
    let driver = session.database.sql()?;
    driver.import_csv(&import, &path, &running.context).await
}

#[tauri::command]
pub(crate) async fn csv_sample(path: PathBuf, limit: usize) -> Result<Vec<Vec<Option<String>>>> {
    blocking(move || dbee_core::read_csv_sample(&path, limit)).await
}

#[tauri::command]
pub(crate) async fn plan_changes(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    changes: ChangeSet,
) -> Result<Vec<PlannedStatement>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    driver.plan_changes(&changes, &running.context).await
}

#[tauri::command]
pub(crate) async fn apply_changes(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    changes: ChangeSet,
) -> Result<u64> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let driver = session.database.sql()?;
    driver.apply_changes(&changes, &running.context).await
}

// A SQLite file has no other databases, and MySQL lists its own as schemas.
#[tauri::command]
pub(crate) async fn list_databases(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<Vec<String>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    match &session.database {
        Database::Postgres(driver) => driver.list_databases(&running.context).await,
        Database::Sqlite(_) | Database::Mysql(_) => Ok(Vec::new()),
        Database::Redis(_) => Err(Error::InvalidInput {
            message: "Redis does not speak SQL".into(),
        }),
    }
}

// SQLite resolves unqualified names to `temp`, then `main`, then the attached
// databases, and cannot change that order: it has no default schema. MySQL
// resolves them to the database of the connection, which dbee does not change.
#[tauri::command]
pub(crate) async fn current_schema(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<Option<String>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    match &session.database {
        Database::Postgres(driver) => driver.current_schema(&running.context).await,
        Database::Sqlite(_) | Database::Mysql(_) => Ok(None),
        Database::Redis(_) => Err(Error::InvalidInput {
            message: "Redis does not speak SQL".into(),
        }),
    }
}

#[tauri::command]
pub(crate) async fn set_schema(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    schema: String,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    match &session.database {
        Database::Postgres(driver) => driver.set_schema(&schema, &running.context).await,
        _ => Err(Error::InvalidInput {
            message: "only PostgreSQL has a default schema".into(),
        }),
    }
}

// SQLite and MySQL name their schemas in `list_tables`. `system` adds PostgreSQL's own.
#[tauri::command]
pub(crate) async fn list_schemas(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    system: bool,
) -> Result<Vec<String>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    match &session.database {
        Database::Postgres(driver) => {
            let mut schemas = driver.list_schemas(&running.context).await?;
            if system {
                schemas.extend(driver.list_system_schemas(&running.context).await?);
            }
            Ok(schemas)
        }
        Database::Sqlite(_) | Database::Mysql(_) => Ok(Vec::new()),
        Database::Redis(_) => Err(Error::InvalidInput {
            message: "Redis does not speak SQL".into(),
        }),
    }
}

#[tauri::command]
pub(crate) async fn list_tables(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    system: bool,
) -> Result<Vec<TableSummary>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    let mut tables = driver.list_tables(&running.context).await?;
    if let Database::Postgres(driver) = &session.database
        && system
    {
        tables.extend(driver.list_system_tables(&running.context).await?);
    }
    Ok(tables)
}

#[tauri::command]
pub(crate) async fn describe_table(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    table: TableRef,
) -> Result<TableStructure> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    descriptions::describe(&state, &session, &table, &running.context).await
}

#[tauri::command]
pub(crate) async fn referencing_keys(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    table: TableRef,
) -> Result<Vec<ReferencingKey>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    driver.referencing_keys(&table, &running.context).await
}

// `schema` defaults to the current one, `main` in SQLite.
#[tauri::command]
pub(crate) async fn diagram(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    schema: Option<String>,
) -> Result<SchemaDiagram> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    driver.diagram(schema.as_deref(), &running.context).await
}

#[tauri::command]
pub(crate) async fn row_key(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    table: TableRef,
) -> Result<Option<Vec<String>>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    Ok(driver
        .describe_table(&table, &running.context)
        .await?
        .row_key())
}

#[tauri::command]
pub(crate) async fn metadata(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    refresh: bool,
) -> Result<Metadata> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let (cache, driver) = (&session.metadata, session.database.sql()?);
    let metadata = if refresh {
        cache.refresh(driver, &running.context).await
    } else {
        cache.get(driver, &running.context).await
    }?;
    Ok(Metadata::clone(&metadata))
}

#[tauri::command]
pub(crate) async fn transaction_state(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<TransactionState> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    let driver = session.database.sql()?;
    driver.transaction_state(&running.context).await
}

#[tauri::command]
pub(crate) async fn begin_transaction(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    session.database.sql()?.begin(&running.context).await
}

#[tauri::command]
pub(crate) async fn commit_transaction(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    session.database.sql()?.commit(&running.context).await
}

#[tauri::command]
pub(crate) async fn rollback_transaction(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    session.database.sql()?.rollback(&running.context).await
}

#[cfg(test)]
mod tests {
    use dbee_core::{
        ConnectionParams, Destructive, Error, ExecutionContext, MetadataCache, PageRequest,
        ResultPage, ScriptOutcome, Value,
    };
    use dbee_storage::{ConnectionDraft, ConnectionId};

    use super::{CHUNK, ResultEvent, ScriptEvent, Session, events, script_events};
    use crate::{
        connect::{self, Secrets},
        session::Reader,
    };

    #[tokio::test]
    async fn destructive_statements_wait_for_confirmation() {
        let path = std::env::temp_dir().join(format!("dbee-confirm-{}.db", std::process::id()));
        std::fs::File::create(&path).unwrap();
        let settings = ConnectionDraft {
            name: "file".into(),
            color: None,
            environment: None,
            read_only: false,
            params: ConnectionParams::Sqlite { path: path.clone() },
            ssh: None,
            query_timeout_seconds: None,
        };
        let context = ExecutionContext::default();
        let database = connect::open(
            &settings,
            None,
            false,
            &Secrets::default(),
            &path,
            None,
            &context,
        )
        .await
        .unwrap();
        let session = Session {
            connection: ConnectionId("1".into()),
            settings,
            database,
            metadata: MetadataCache::default(),
            reader: Reader::default(),
        };
        let none = std::collections::BTreeMap::new();
        let page = PageRequest::default();
        let expect =
            |sql, expected| session.execute(sql, &none, page, true, Some(expected), &context);
        let run = |sql, confirmed| session.execute(sql, &none, page, confirmed, None, &context);
        run("CREATE TABLE t (a)", false).await.unwrap();
        assert_eq!(
            run("DROP TABLE t", false).await,
            Err(Error::Unconfirmed {
                reason: Destructive::Drop,
                rows: None,
            })
        );
        run("SELECT a FROM t", false).await.unwrap();

        run("INSERT INTO t VALUES (1), (2), (3)", false)
            .await
            .unwrap();
        let update = "UPDATE t SET a = 9 WHERE a > 1";
        let asks = |rows| {
            Err(Error::Unconfirmed {
                reason: Destructive::Update,
                rows: Some(rows),
            })
        };
        assert_eq!(run(update, false).await, asks(2));
        // Another row matches by the time the user confirms.
        run("INSERT INTO t VALUES (4)", false).await.unwrap();
        assert_eq!(expect(update, 2).await, asks(3));
        let nines = "SELECT count(*) FROM t WHERE a = 9";
        let count = run(nines, false).await.unwrap();
        assert_eq!(count.rows, [[Value::Int(0)]]);
        assert_eq!(expect(update, 3).await.unwrap().rows_affected, Some(3));
        let count = run(nines, false).await.unwrap();
        assert_eq!(count.rows, [[Value::Int(3)]]);

        let script = "INSERT INTO t VALUES (5); DELETE FROM t; DROP TABLE t";
        // Only the first one would have been checked.
        assert_eq!(run(script, true).await, Err(Error::MultipleStatements));
        let Err(Error::UnconfirmedScript { statements }) =
            session.prepare_script(script, &none, false)
        else {
            panic!("the script was not confirmed");
        };
        let positions: Vec<_> = statements.iter().map(|found| found.index).collect();
        assert_eq!(positions, [1, 2]);
        assert_eq!(
            session.prepare_script(script, &none, true).unwrap().len(),
            3
        );
        assert!(
            session
                .prepare_script("SELECT 1; SELECT 2", &none, false)
                .is_ok()
        );

        run("DROP TABLE t", true).await.unwrap();
        session.database.driver().close().await.unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_failed_script_tells_what_stopped_it_and_keeps_the_last_rows() {
        let outcome = ScriptOutcome {
            result: Some((
                0,
                ResultPage {
                    rows: vec![vec![Value::Null]; CHUNK + 1],
                    ..ResultPage::default()
                },
            )),
            failure: Some((2, Error::Cancelled)),
        };
        let events: Vec<_> = script_events(outcome).collect();
        assert!(matches!(
            events.as_slice(),
            [
                ScriptEvent::Failed { index: 2, .. },
                ScriptEvent::Result { index: 0, .. },
                ScriptEvent::Rows { .. },
                ScriptEvent::Rows { .. },
                ScriptEvent::Done
            ]
        ));
    }

    #[test]
    fn no_row_is_lost_between_chunks() {
        let page = ResultPage {
            rows: vec![vec![Value::Null]; CHUNK + 1],
            has_more: true,
            ..ResultPage::default()
        };
        let sizes: Vec<_> = events(page, 0)
            .filter_map(|event| match event {
                ResultEvent::Rows { rows } => Some(rows.len()),
                _ => None,
            })
            .collect();
        assert_eq!(sizes, [CHUNK, 1]);
    }
}
