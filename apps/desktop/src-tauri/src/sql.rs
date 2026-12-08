//! Commands of the PostgreSQL and SQLite sessions, one session per query tab.

use std::{path::PathBuf, time::Instant};

use dbee_core::{
    ChangeSet, Column, CsvImport, Error, ExecutionContext, ExportFormat, ExportSource, Metadata,
    MetadataCache, PageRequest, PlannedStatement, Result, ResultPage, TableQuery, TableRef,
    TableStructure, TableSummary, TransactionState, Value,
};
use dbee_storage::{ConnectionDraft, ConnectionId, NewHistoryEntry};
use serde::Serialize;
use tauri::{State, ipc::Channel};
use ts_rs::TS;

use crate::{
    commands::{blocking, with_store},
    connect::{self, Secrets, SqlSession},
    state::AppState,
};

// Rows per channel message, so a large page does not freeze the interface.
const CHUNK: usize = 500;

/// A database session and the connection it was opened from.
pub(crate) struct Session {
    connection: ConnectionId,
    settings: ConnectionDraft,
    database: SqlSession,
    metadata: MetadataCache,
}

impl Session {
    // Refuses a destructive statement that the user has not confirmed.
    async fn execute(
        &self,
        sql: &str,
        page: PageRequest,
        confirmed: bool,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let driver = self.database.driver();
        match driver.dialect().destructive(sql) {
            Some(reason) if !confirmed => Err(Error::Unconfirmed { reason }),
            _ => driver.execute(sql, page, context).await,
        }
    }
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
    },
}

fn events(page: ResultPage) -> impl Iterator<Item = ResultEvent> {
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
    }))
}

fn send(channel: &Channel<ResultEvent>, page: ResultPage) -> Result<()> {
    events(page).try_for_each(|event| {
        channel.send(event).map_err(|error| Error::Connection {
            message: error.to_string(),
        })
    })
}

#[tauri::command]
pub(crate) async fn open_session(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    id: ConnectionId,
    approved_fingerprint: Option<String>,
) -> Result<()> {
    let credentials = state.credentials();
    let connection = id.clone();
    let (settings, secrets) = with_store(&state, move |store| {
        let saved = store
            .connection(&connection)?
            .ok_or_else(|| Error::InvalidInput {
                message: "the connection does not exist".into(),
            })?;
        // Without a credential store there is nothing saved to read.
        let secrets = match credentials {
            Ok(credentials) => Secrets {
                password: credentials.password(&connection)?,
                ssh: credentials.ssh_secret(&connection)?,
            },
            Err(_) => Secrets::default(),
        };
        Ok((saved.settings, secrets))
    })
    .await?;
    let running = state.begin(&operation, ExecutionContext::default());
    let (context, known_hosts) = (running.context.clone(), state.known_hosts.clone());
    // See `test_connection`: this future cannot be proven `Send`.
    let opened = blocking(move || {
        let database = tauri::async_runtime::block_on(connect::open_sql(
            &settings,
            settings.read_only,
            &secrets,
            &known_hosts,
            approved_fingerprint.as_deref(),
            &context,
        ))?;
        Ok(Session {
            connection: id,
            settings,
            database,
            metadata: MetadataCache::default(),
        })
    })
    .await?;
    state.add_session(session, opened);
    Ok(())
}

#[tauri::command]
pub(crate) async fn close_session(state: State<'_, AppState>, session: String) -> Result<()> {
    let Some(session) = state.remove_session(&session) else {
        return Ok(());
    };
    let context = ExecutionContext::default();
    context.run(session.database.driver().close()).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn execute(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    sql: String,
    page: PageRequest,
    confirmed: bool,
    on_result: Channel<ResultEvent>,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    let started = Instant::now();
    let outcome = session
        .execute(&sql, page, confirmed, &running.context)
        .await;
    // Later pages repeat a statement already recorded, and an unconfirmed one
    // never ran.
    if page.offset() == 0 && !matches!(outcome, Err(Error::Unconfirmed { .. })) {
        let (duration, succeeded) = (started.elapsed(), outcome.is_ok());
        let connection = session.connection.clone();
        // Losing a history entry must not hide the result of the statement.
        let _ = with_store(&state, move |store| {
            store.record_history(NewHistoryEntry {
                connection: &connection,
                statement: &sql,
                duration,
                succeeded,
            })
        })
        .await;
    }
    send(&on_result, outcome?)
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
    let driver = session.database.driver();
    send(
        &on_result,
        driver.query_table(&query, page, &running.context).await?,
    )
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
    let driver = session.database.driver();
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
    let driver = session.database.driver();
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
    let driver = session.database.driver();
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
    let driver = session.database.driver();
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
        SqlSession::Postgres(driver) => driver.list_databases(&running.context).await,
        SqlSession::Sqlite(_) => Ok(Vec::new()),
    }
}

// SQLite names its schemas in `list_tables`.
#[tauri::command]
pub(crate) async fn list_schemas(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<Vec<String>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    match &session.database {
        SqlSession::Postgres(driver) => driver.list_schemas(&running.context).await,
        SqlSession::Sqlite(_) => Ok(Vec::new()),
    }
}

#[tauri::command]
pub(crate) async fn list_tables(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<Vec<TableSummary>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, ExecutionContext::default());
    session
        .database
        .driver()
        .list_tables(&running.context)
        .await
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
    let driver = session.database.driver();
    driver.describe_table(&table, &running.context).await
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
    let (cache, driver) = (&session.metadata, session.database.driver());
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
    let driver = session.database.driver();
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
    session.database.driver().begin(&running.context).await
}

#[tauri::command]
pub(crate) async fn commit_transaction(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    session.database.driver().commit(&running.context).await
}

#[tauri::command]
pub(crate) async fn rollback_transaction(
    state: State<'_, AppState>,
    operation: String,
    session: String,
) -> Result<()> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    session.database.driver().rollback(&running.context).await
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
        let database =
            connect::open_sql(&settings, false, &Secrets::default(), &path, None, &context)
                .await
                .unwrap();
        let session = Session {
            connection: ConnectionId("1".into()),
            settings,
            database,
            metadata: MetadataCache::default(),
        };
        let run =
            |sql, confirmed| session.execute(sql, PageRequest::default(), confirmed, &context);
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
        let sizes: Vec<_> = events(page)
            .filter_map(|event| match event {
                ResultEvent::Rows { rows } => Some(rows.len()),
                _ => None,
            })
            .collect();
        assert_eq!(sizes, [CHUNK, 1]);
    }
}
