//! Commands about Docker.

use std::{path::PathBuf, time::Duration};

use dbee_core::{Error, ExecutionContext, Result};
use dbee_docker::Detection;
use dbee_storage::Store;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::{
    commands::{blocking, with_store},
    state::AppState,
};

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

// The program that will be run is picked here, so the interface cannot name one.
/// Asks the user for the Docker CLI and saves it. `None` if dismissed.
#[tauri::command]
pub(crate) async fn pick_docker_path(
    app: AppHandle,
    state: State<'_, AppState>,
    operation: String,
) -> Result<Option<Detection>> {
    let Some(path) = blocking(move || pick(&app)).await? else {
        return Ok(None);
    };
    // Started once the dialog closes, so choosing a file does not use up the time.
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let detection = dbee_docker::validate(&path, &running.context).await?;
    with_store(&state, move |store| store.set_docker_path(&path)).await?;
    Ok(Some(detection))
}

#[tauri::command]
pub(crate) async fn clear_docker_path(state: State<'_, AppState>) -> Result<()> {
    with_store(&state, Store::clear_docker_path).await
}

fn pick(app: &AppHandle) -> Result<Option<PathBuf>> {
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    file.into_path()
        .map(Some)
        .map_err(|error| Error::InvalidInput {
            message: error.to_string(),
        })
}
