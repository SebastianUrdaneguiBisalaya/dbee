//! Open database sessions, one per tab, and what their commands share.

use std::{path::Path, sync::Arc, time::Instant};

use dbee_core::{
    Error, ExecutionContext, ExportFormat, MetadataCache, PageRequest, Result, ResultPage,
    export_read, run_read,
};
use dbee_storage::{ConnectionDraft, ConnectionId, Credentials, NewHistoryEntry};
use tauri::State;
use tokio::sync::Mutex;

use crate::{
    commands::{blocking, with_store},
    connect::{self, Database, Secrets},
    state::AppState,
};

/// A database session and the connection it was opened from.
pub(crate) struct Session {
    pub(crate) connection: ConnectionId,
    pub(crate) settings: ConnectionDraft,
    pub(crate) database: Database,
    pub(crate) metadata: MetadataCache,
    pub(crate) reader: Reader,
}

/// The read-only session of an open one, for queries the user did not write.
/// Opened with the first of them and closed with the session it belongs to.
#[derive(Default)]
pub(crate) struct Reader(Mutex<ReaderState>);

#[derive(Default)]
enum ReaderState {
    #[default]
    Idle,
    Open(Arc<Database>),
    // Nothing would close another one.
    Closed,
}

impl Session {
    /// Runs `sql` in the read-only session if it only reads, whether or not the
    /// connection can write; see [`run_read`].
    pub(crate) async fn read(
        &self,
        state: &AppState,
        sql: &str,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage> {
        let database = self.reader(state, context).await?;
        let outcome = run_read(database.sql()?, sql, page, context).await;
        self.check_reader(&database, &outcome).await;
        outcome
    }

    /// Writes every row of `sql` to a file, under the same rules as
    /// [`Session::read`].
    pub(crate) async fn export(
        &self,
        state: &AppState,
        sql: &str,
        format: ExportFormat,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64> {
        // Only the rows can take any time, not the connection.
        let opening = ExecutionContext {
            cancellation: context.cancellation.clone(),
            ..ExecutionContext::default()
        };
        let database = self.reader(state, &opening).await?;
        let outcome = export_read(database.sql()?, sql, format, path, context).await;
        self.check_reader(&database, &outcome).await;
        outcome
    }

    /// Forgets the read-only session if `outcome` tells it was lost, so that
    /// the next query opens another one instead of failing too.
    pub(crate) async fn check_reader<T>(&self, reader: &Arc<Database>, outcome: &Result<T>) {
        if matches!(outcome, Err(Error::Connection { .. })) {
            self.forget_reader(reader).await;
        }
    }

    /// The read-only session, opened if it is not yet.
    pub(crate) async fn reader(
        &self,
        state: &AppState,
        context: &ExecutionContext,
    ) -> Result<Arc<Database>> {
        // Only relational databases have one.
        self.database.sql()?;
        let mut reader = context
            .run(async { Ok(self.reader.0.lock().await) })
            .await?;
        match &*reader {
            ReaderState::Open(database) => return Ok(database.clone()),
            ReaderState::Closed => {
                return Err(Error::Connection {
                    message: "the connection is closed".into(),
                });
            }
            ReaderState::Idle => {}
        }
        let database = Arc::new(self.open_another(state, true, context).await?);
        *reader = ReaderState::Open(database.clone());
        Ok(database)
    }

    /// Opens another session of the same connection, which the caller closes.
    pub(crate) async fn open_another(
        &self,
        state: &AppState,
        read_only: bool,
        context: &ExecutionContext,
    ) -> Result<Database> {
        let connection = self.connection.clone();
        let credentials = state.credentials();
        let secrets = blocking(move || saved_secrets(credentials, &connection)).await?;
        // The user approved the SSH host when the session was opened.
        let read_only = read_only || self.settings.read_only;
        connect(
            state,
            &self.settings,
            None,
            read_only,
            secrets,
            None,
            context,
        )
        .await
    }

    async fn forget_reader(&self, broken: &Arc<Database>) {
        let mut reader = self.reader.0.lock().await;
        if matches!(&*reader, ReaderState::Open(current) if Arc::ptr_eq(current, broken)) {
            *reader = ReaderState::Idle;
        }
    }

    async fn close(&self) -> Result<()> {
        let context = ExecutionContext::default();
        // A failure to close one must not leave the other open.
        let reader = context
            .run(async {
                let mut reader = self.reader.0.lock().await;
                match std::mem::replace(&mut *reader, ReaderState::Closed) {
                    ReaderState::Open(database) => database.driver().close().await,
                    ReaderState::Idle | ReaderState::Closed => Ok(()),
                }
            })
            .await;
        let session = context.run(self.database.driver().close()).await;
        session.and(reader)
    }
}

// Without a credential store there is nothing saved to read.
fn saved_secrets(credentials: Result<Arc<Credentials>>, id: &ConnectionId) -> Result<Secrets> {
    match credentials {
        Ok(credentials) => Ok(Secrets {
            password: credentials.password(id)?,
            ssh: credentials.ssh_secret(id)?,
        }),
        Err(_) => Ok(Secrets::default()),
    }
}

async fn connect(
    state: &AppState,
    settings: &ConnectionDraft,
    database: Option<u8>,
    read_only: bool,
    secrets: Secrets,
    approved: Option<String>,
    context: &ExecutionContext,
) -> Result<Database> {
    let (settings, context) = (settings.clone(), context.clone());
    let known_hosts = state.known_hosts.clone();
    // See `test_connection`: this future cannot be proven `Send`.
    blocking(move || {
        tauri::async_runtime::block_on(connect::open(
            &settings,
            database,
            read_only,
            &secrets,
            &known_hosts,
            approved.as_deref(),
            &context,
        ))
    })
    .await
}

/// Adds a statement to the history of its connection.
pub(crate) async fn record(
    state: &AppState,
    session: &Session,
    statement: String,
    started: Instant,
    succeeded: bool,
) {
    let (connection, duration) = (session.connection.clone(), started.elapsed());
    // Losing a history entry must not hide the result of the statement.
    let _ = with_store(state, move |store| {
        store.record_history(NewHistoryEntry {
            connection: &connection,
            statement: &statement,
            duration,
            succeeded,
        })
    })
    .await;
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn open_session(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    id: ConnectionId,
    database: Option<u8>,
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
        Ok((saved.settings, saved_secrets(credentials, &connection)?))
    })
    .await?;
    let running = state.begin(&operation, ExecutionContext::default());
    let database = connect(
        &state,
        &settings,
        database,
        settings.read_only,
        secrets,
        approved_fingerprint,
        &running.context,
    )
    .await?;
    let opened = Session {
        connection: id,
        settings,
        database,
        metadata: MetadataCache::default(),
        reader: Reader::default(),
    };
    state.add_session(session, opened);
    Ok(())
}

#[tauri::command]
pub(crate) async fn close_session(state: State<'_, AppState>, session: String) -> Result<()> {
    let Some(session) = state.remove_session(&session) else {
        return Ok(());
    };
    session.close().await
}

#[cfg(test)]
mod tests {
    use dbee_core::{
        ConnectionParams, Error, ExecutionContext, ExportFormat, MetadataCache, PageRequest, Value,
    };
    use dbee_storage::{ConnectionDraft, ConnectionId};

    use super::{Reader, Session, connect};
    use crate::{connect::Secrets, state::AppState};

    #[tokio::test]
    async fn queries_of_others_only_read_and_end_with_the_session() {
        let path = std::env::temp_dir().join(format!("dbee-reader-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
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
        let state = AppState::for_tests().unwrap();
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        let secrets = Secrets::default();
        let database = connect(&state, &settings, None, false, secrets, None, &context)
            .await
            .unwrap();
        let session = Session {
            connection: ConnectionId("1".into()),
            settings,
            database,
            metadata: MetadataCache::default(),
            reader: Reader::default(),
        };
        // The connection of the user can write.
        for sql in ["CREATE TABLE t (n)", "INSERT INTO t VALUES (1)"] {
            let driver = session.database.sql().unwrap();
            driver.execute(sql, &[], page, &context).await.unwrap();
        }
        let read = |sql| session.read(&state, sql, page, &context);
        let count = "SELECT count(*) FROM t";
        assert_eq!(read(count).await.unwrap().rows, [[Value::Int(1)]]);
        for sql in [
            "INSERT INTO t VALUES (2)",
            "DROP TABLE t",
            "PRAGMA user_version = 3",
        ] {
            assert_eq!(read(sql).await, Err(Error::ReadOnly), "{sql}");
        }
        assert_eq!(
            read("SELECT 1; DELETE FROM t").await,
            Err(Error::MultipleStatements)
        );
        let file = path.with_extension("csv");
        let export = async |sql| {
            session
                .export(&state, sql, ExportFormat::Csv, &file, &context)
                .await
        };
        assert_eq!(
            export("DELETE FROM t RETURNING n").await,
            Err(Error::ReadOnly)
        );
        assert_eq!(
            export("SELECT 1; DELETE FROM t").await,
            Err(Error::MultipleStatements)
        );
        assert!(!file.exists());
        assert_eq!(export("SELECT n FROM t").await, Ok(1));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "n\r\n1\r\n");
        std::fs::remove_file(file).unwrap();
        // Without the check of the text, the session itself still refuses.
        let reader = session.reader(&state, &context).await.unwrap();
        let driver = reader.sql().unwrap();
        let written = driver.execute("DELETE FROM t", &[], page, &context).await;
        assert_eq!(written, Err(Error::ReadOnly));

        session.close().await.unwrap();
        assert!(driver.execute(count, &[], page, &context).await.is_err());
        assert!(matches!(read(count).await, Err(Error::Connection { .. })));
        std::fs::remove_file(path).unwrap();
    }
}
