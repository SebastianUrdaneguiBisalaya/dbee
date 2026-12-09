//! Updates from GitHub Releases, only when the user asks. The plugin refuses a
//! download not signed with the key of `tauri.conf.json`.

use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

use dbee_core::{Error, ExecutionContext, Result};
use serde::Serialize;
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};
use ts_rs::TS;

use crate::state::AppState;

// A slow link must still be able to finish.
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(15 * 60);

/// The update found by the last check, waiting to be installed.
#[derive(Default)]
pub(crate) struct Found(Mutex<Option<Update>>);

impl Found {
    fn set(&self, update: Option<Update>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    }

    fn get(&self) -> Option<Update> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateStatus {
    /// Version that is running.
    current: String,
    /// Newer version, or `None` if there is none.
    available: Option<String>,
    /// Release notes of the newer version.
    notes: Option<String>,
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct DownloadProgress {
    /// Bytes received so far.
    downloaded: u64,
    /// Size of the update, if the server says.
    total: Option<u64>,
}

fn failed(error: tauri_plugin_updater::Error) -> Error {
    Error::Connection {
        message: error.to_string(),
    }
}

#[tauri::command]
pub(crate) async fn check_update(
    app: AppHandle,
    state: State<'_, AppState>,
    found: State<'_, Found>,
    operation: String,
) -> Result<UpdateStatus> {
    let running = state.begin(&operation, ExecutionContext::default());
    let updater = app.updater().map_err(failed)?;
    let update = running
        .context
        .run(async { updater.check().await.map_err(failed) })
        .await?;
    let status = UpdateStatus {
        current: app.package_info().version.to_string(),
        available: update.as_ref().map(|update| update.version.clone()),
        notes: update.as_ref().and_then(|update| update.body.clone()),
    };
    found.set(update);
    Ok(status)
}

/// Downloads the update, installs it and restarts. Only the download can be
/// cancelled: stopping an installation would leave the application broken.
#[tauri::command]
pub(crate) async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    found: State<'_, Found>,
    operation: String,
    on_progress: Channel<DownloadProgress>,
) -> Result<()> {
    let update = found.get().ok_or_else(|| Error::InvalidInput {
        message: "check for updates first".into(),
    })?;
    let running = state.begin(
        &operation,
        ExecutionContext::with_timeout(Some(DOWNLOAD_LIMIT)),
    );
    let mut downloaded = 0;
    let bytes = running
        .context
        .run(async {
            update
                .download(
                    |chunk, total| {
                        downloaded += chunk as u64;
                        // Losing a progress report is harmless.
                        let _ = on_progress.send(DownloadProgress { downloaded, total });
                    },
                    || {},
                )
                .await
                .map_err(failed)
        })
        .await?;
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|error| Error::Storage {
            message: error.to_string(),
        })?
        .map_err(|error| Error::Storage {
            message: error.to_string(),
        })?;
    app.restart()
}
