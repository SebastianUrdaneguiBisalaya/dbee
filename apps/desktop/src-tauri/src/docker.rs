//! Commands about Docker.

use std::{path::PathBuf, time::Duration};

use dbee_core::{ExecutionContext, Result};
use dbee_docker::Detection;
use dbee_storage::Store;
use tauri::State;

use crate::{commands::with_store, state::AppState};

// The CLI answers at once unless its engine is stuck.
const TIMEOUT: Duration = Duration::from_secs(10);

#[tauri::command]
pub(crate) async fn detect_docker(
    state: State<'_, AppState>,
    operation: String,
) -> Result<Detection> {
    let saved = with_store(&state, Store::docker_path).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    dbee_docker::detect(saved.as_deref(), &running.context).await
}

#[tauri::command]
pub(crate) async fn set_docker_path(
    state: State<'_, AppState>,
    operation: String,
    path: PathBuf,
) -> Result<Detection> {
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let detection = dbee_docker::validate(&path, &running.context).await?;
    with_store(&state, move |store| store.set_docker_path(&path)).await?;
    Ok(detection)
}
