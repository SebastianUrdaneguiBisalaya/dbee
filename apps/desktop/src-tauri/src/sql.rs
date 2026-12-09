//! Commands of the PostgreSQL and SQLite sessions.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use dbee_core::{
    ChangeSet, Column, CsvImport, Error, ExecutionContext, ExportFormat, ExportSource, Metadata,
    PageRequest, PlannedStatement, ReferencingKey, Result, ResultPage, SchemaDiagram, SqlDialect,
    TableQuery, TableRef, TableStructure, TableSummary, TransactionState, Value,
};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};
use ts_rs::TS;

use crate::{
    commands::blocking,
    connect::Database,
    session::{Session, record},
    state::AppState,
};

// Rows per channel message, so a large page does not freeze the interface.
const CHUNK: usize = 500;

impl Session {
    // Refuses a destructive statement that the user has not confirmed, and
    // sends the values of its named parameters apart from it.
    async fn execute(
        &self,
        sql: &str,
        parameters: &BTreeMap<String, String>,
        page: PageRequest,
        confirmed: bool,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let driver = self.database.sql()?;
        let dialect = driver.dialect();
        if let (Some(reason), false) = (dialect.destructive(sql), confirmed) {
            return Err(Error::Unconfirmed { reason });
        }
        let (bound, params) = dialect.bind_parameters(sql, parameters)?;
        driver.execute(&bound, &params, page, context).await
    }
}

/// The SQL variant a statement is read in, as the interface names it.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Dialect {
    Postgres,
    Sqlite,
}

/// The named parameters of `sql`, such as `email` for `:email`, which the
/// interface asks values for before it runs the statement.
#[tauri::command]
pub(crate) async fn statement_parameters(dialect: Dialect, sql: String) -> Vec<String> {
    match dialect {
        Dialect::Postgres => SqlDialect::Postgres,
        Dialect::Sqlite => SqlDialect::Sqlite,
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

fn events(page: ResultPage, duration_ms: u64) -> impl Iterator<Item = ResultEvent> {
    let mut rows = page.rows.into_iter();
    let chunks = std::iter::from_fn(move || {
        let chunk: Vec<_> = rows.by_ref().take(CHUNK).collect();
        (!chunk.is_empty()).then_some(ResultEvent::Rows { rows: chunk })
    });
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
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    events(page, duration_ms).try_for_each(|event| {
        channel.send(event).map_err(|error| Error::Connection {
            message: error.to_string(),
        })
    })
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
    timeout_seconds: Option<u32>,
    on_result: Channel<ResultEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, statement_context(&session, timeout_seconds));
    let started = Instant::now();
    // History keeps the names, never the values.
    let outcome = session
        .execute(&sql, &parameters, page, confirmed, &running.context)
        .await;
    // Later pages repeat a statement already recorded, and an unconfirmed one
    // never ran.
    if page.offset() == 0 && !matches!(outcome, Err(Error::Unconfirmed { .. })) {
        record(&state, &session, sql, started, outcome.is_ok()).await;
    }
    send(&on_result, outcome?, started)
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

// A SQLite file has no other databases.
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
        Database::Sqlite(_) => Ok(Vec::new()),
        Database::Redis(_) => Err(Error::InvalidInput {
            message: "Redis does not speak SQL".into(),
        }),
    }
}

// SQLite resolves unqualified names to `temp`, then `main`, then the attached
// databases, and cannot change that order: it has no default schema.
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
        Database::Sqlite(_) => Ok(None),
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

// SQLite names its schemas in `list_tables`. `system` adds PostgreSQL's own.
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
        Database::Sqlite(_) => Ok(Vec::new()),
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
    let driver = session.database.sql()?;
    driver.describe_table(&table, &running.context).await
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
        ResultPage, Value,
    };
    use dbee_storage::{ConnectionDraft, ConnectionId};

    use super::{CHUNK, ResultEvent, Session, events};
    use crate::connect::{self, Secrets};

    #[tokio::test]
    async fn destructive_statements_wait_for_confirmation() {
        let path = std::env::temp_dir().join(format!("dbee-confirm-{}.db", std::process::id()));
        std::fs::File::create(&path).unwrap();
        let settings = ConnectionDraft {
            name: "file".into(),
            color: None,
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
        };
        let none = std::collections::BTreeMap::new();
        let run = |sql, confirmed| {
            session.execute(sql, &none, PageRequest::default(), confirmed, &context)
        };
        run("CREATE TABLE t (a)", false).await.unwrap();
        assert_eq!(
            run("DROP TABLE t", false).await,
            Err(Error::Unconfirmed {
                reason: Destructive::Drop
            })
        );
        run("SELECT a FROM t", false).await.unwrap();
        run("DROP TABLE t", true).await.unwrap();
        session.database.driver().close().await.unwrap();
        std::fs::remove_file(path).unwrap();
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
