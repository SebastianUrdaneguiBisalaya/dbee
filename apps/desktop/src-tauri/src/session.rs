//! Open database sessions, one per tab, and what their commands share.

use std::time::Instant;

use dbee_core::{Error, ExecutionContext, MetadataCache, Result};
use dbee_storage::{ConnectionDraft, ConnectionId, NewHistoryEntry};
use tauri::State;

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
        let database = tauri::async_runtime::block_on(connect::open(
            &settings,
            database,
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
