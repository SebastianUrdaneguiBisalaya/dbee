//! The commands the interface can call. Secrets go in and never come out.

use dbee_core::{Error, ExecutionContext, PageRequest, Result};
use dbee_storage::{
    Connection, ConnectionDraft, ConnectionId, Credentials, HistoryEntry, NodePosition, SavedQuery,
    SecretChange, SecretChanges, SecretString, Store,
};
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::{
    connect::{self, Secrets},
    state::AppState,
};

/// What to do with a secret. Not `Debug`, so it cannot be logged.
#[derive(Default, Deserialize, TS)]
#[serde(tag = "action", content = "value", rename_all = "camelCase")]
pub(crate) enum SecretInput {
    #[default]
    Keep,
    Set(String),
    Remove,
}

impl From<SecretInput> for SecretChange {
    fn from(input: SecretInput) -> Self {
        match input {
            SecretInput::Keep => Self::Keep,
            SecretInput::Set(secret) => Self::Set(secret.into()),
            SecretInput::Remove => Self::Remove,
        }
    }
}

/// Which secrets of a connection are saved.
#[derive(Serialize, TS)]
pub(crate) struct SavedSecrets {
    password: bool,
    ssh: bool,
}

// Storage and the credential store block.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| Error::Storage {
            message: error.to_string(),
        })?
}

pub(crate) async fn with_store<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(&Store) -> Result<T> + Send + 'static,
) -> Result<T> {
    let store = state.store.clone();
    blocking(move || work(&store)).await
}

#[tauri::command]
pub(crate) async fn list_connections(state: State<'_, AppState>) -> Result<Vec<Connection>> {
    with_store(&state, Store::connections).await
}

#[tauri::command]
pub(crate) async fn save_connection(
    state: State<'_, AppState>,
    id: Option<ConnectionId>,
    settings: ConnectionDraft,
    password: SecretInput,
    ssh_secret: SecretInput,
) -> Result<Connection> {
    let credentials = state.credentials()?;
    let secrets = SecretChanges {
        password: password.into(),
        ssh: ssh_secret.into(),
    };
    let saved = with_store(&state, move |store| {
        store.save_connection(id.as_ref(), settings, secrets, &credentials)
    })
    .await?;
    // It goes back to private mode if it now reaches another database.
    if saved.analysis.is_none() {
        state.analysis.stop(&saved.id);
    }
    Ok(saved)
}

#[tauri::command]
pub(crate) async fn delete_connection(state: State<'_, AppState>, id: ConnectionId) -> Result<()> {
    let credentials = state.credentials()?;
    with_store(&state, move |store| {
        store.delete_connection(&id, &credentials)
    })
    .await
}

// Saved straight away, so the password in the URL never returns to the interface.
#[tauri::command]
pub(crate) async fn import_connection(
    state: State<'_, AppState>,
    url: String,
) -> Result<Connection> {
    let imported = dbee_storage::parse_connection_url(&url)?;
    let credentials = state.credentials()?;
    let secrets = SecretChanges {
        password: imported
            .password
            .map_or(SecretChange::Keep, SecretChange::Set),
        ssh: SecretChange::Keep,
    };
    with_store(&state, move |store| {
        store.save_connection(None, imported.draft, secrets, &credentials)
    })
    .await
}

#[tauri::command]
pub(crate) async fn saved_secrets(
    state: State<'_, AppState>,
    id: ConnectionId,
) -> Result<SavedSecrets> {
    let credentials = state.credentials()?;
    blocking(move || {
        Ok(SavedSecrets {
            password: credentials.password(&id)?.is_some(),
            ssh: credentials.ssh_secret(&id)?.is_some(),
        })
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn test_connection(
    state: State<'_, AppState>,
    operation: String,
    id: Option<ConnectionId>,
    settings: ConnectionDraft,
    password: SecretInput,
    ssh_secret: SecretInput,
    approved_fingerprint: Option<String>,
) -> Result<()> {
    let credentials = state.credentials();
    let secrets = with_store(&state, move |store| {
        let saved = match &id {
            Some(id) => store.connection(id)?,
            None => None,
        };
        secrets_to_test(&settings, saved, password, ssh_secret, credentials)
            .map(|secrets| (settings, secrets))
    })
    .await?;
    let (settings, secrets) = secrets;
    let running = state.begin(&operation, ExecutionContext::default());
    let (context, known_hosts) = (running.context.clone(), state.known_hosts.clone());
    // The compiler cannot prove this future `Send` (rust-lang/rust#102211), so a
    // blocking thread drives it without having to move it.
    blocking(move || {
        tauri::async_runtime::block_on(connect::test(
            &settings,
            &secrets,
            &known_hosts,
            approved_fingerprint.as_deref(),
            &context,
        ))
    })
    .await
}

// A saved secret is only used for the server it was saved for, so that editing
// the host cannot send it somewhere else.
fn secrets_to_test(
    settings: &ConnectionDraft,
    saved: Option<Connection>,
    password: SecretInput,
    ssh: SecretInput,
    credentials: Result<std::sync::Arc<Credentials>>,
) -> Result<Secrets> {
    let same_database = saved.as_ref().is_some_and(|saved| {
        saved.settings.params == settings.params && saved.settings.ssh == settings.ssh
    });
    let same_ssh = saved
        .as_ref()
        .is_some_and(|saved| saved.settings.ssh == settings.ssh);
    let resolve = |input, same: bool, read: fn(&Credentials, &ConnectionId) -> _| match input {
        SecretInput::Set(secret) => Ok(Some(SecretString::from(secret))),
        SecretInput::Remove => Ok(None),
        SecretInput::Keep => match &saved {
            Some(saved) if same => read(&*credentials.clone()?, &saved.id),
            _ => Ok(None),
        },
    };
    Ok(Secrets {
        password: resolve(password, same_database, Credentials::password)?,
        ssh: resolve(ssh, same_ssh, Credentials::ssh_secret)?,
    })
}

#[tauri::command]
pub(crate) async fn cancel_operation(state: State<'_, AppState>, operation: String) -> Result<()> {
    state.cancel(&operation);
    Ok(())
}

#[tauri::command]
pub(crate) async fn list_history(
    state: State<'_, AppState>,
    id: ConnectionId,
    page: PageRequest,
) -> Result<Vec<HistoryEntry>> {
    with_store(&state, move |store| store.history(&id, page)).await
}

#[tauri::command]
pub(crate) async fn clear_history(
    state: State<'_, AppState>,
    id: Option<ConnectionId>,
) -> Result<()> {
    with_store(&state, move |store| store.clear_history(id.as_ref())).await
}

#[tauri::command]
pub(crate) async fn list_saved_queries(
    state: State<'_, AppState>,
    id: ConnectionId,
) -> Result<Vec<SavedQuery>> {
    with_store(&state, move |store| store.saved_queries(&id)).await
}

#[tauri::command]
pub(crate) async fn save_query(
    state: State<'_, AppState>,
    id: ConnectionId,
    name: String,
    statement: String,
) -> Result<SavedQuery> {
    with_store(&state, move |store| {
        store.save_query(&id, &name, &statement)
    })
    .await
}

#[tauri::command]
pub(crate) async fn diagram_positions(
    state: State<'_, AppState>,
    id: ConnectionId,
    schema: String,
) -> Result<Vec<NodePosition>> {
    with_store(&state, move |store| store.diagram_positions(&id, &schema)).await
}

#[tauri::command]
pub(crate) async fn save_diagram_positions(
    state: State<'_, AppState>,
    id: ConnectionId,
    schema: String,
    positions: Vec<NodePosition>,
) -> Result<()> {
    with_store(&state, move |store| {
        store.save_diagram_positions(&id, &schema, &positions)
    })
    .await
}

#[tauri::command]
pub(crate) async fn delete_saved_query(
    state: State<'_, AppState>,
    id: ConnectionId,
    query: i64,
) -> Result<()> {
    with_store(&state, move |store| store.delete_saved_query(&id, query)).await
}
