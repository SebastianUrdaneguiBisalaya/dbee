//! Creating SQLite database files.

use std::path::PathBuf;

use dbee_core::{ConnectionParams, Driver, Error, ExecutionContext, Result};
use dbee_sqlite::{SqliteDriver, creation_stamp};
use dbee_storage::{Connection, ConnectionDraft};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::{
    commands::{blocking, with_store},
    state::AppState,
};

const EXTENSIONS: &[&str] = &["db", "sqlite", "sqlite3"];

// The path is picked here, so the interface cannot write anywhere.
/// Asks where to save a new database, creates it and saves its connection.
/// `None` if dismissed.
#[tauri::command]
pub(crate) async fn create_sqlite_database(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<Option<Connection>> {
    // Refused before the user is asked for a path.
    if name.trim().is_empty() {
        return Err(Error::InvalidInput {
            message: "name is required".into(),
        });
    }
    let suggested = format!("{}.db", name.trim().replace(['/', '\\'], "-"));
    let Some(path) = blocking(move || pick(&app, &suggested)).await? else {
        return Ok(None);
    };
    let created = path.clone();
    let driver = blocking(move || SqliteDriver::create(&created)).await?;
    let context = ExecutionContext::default();
    let ready = context.run(driver.ping(&context)).await;
    // The ping decides the result; a failing close would only hide it.
    let _ = context.run(driver.close()).await;
    let saved = match ready {
        Ok(()) => {
            let settings = ConnectionDraft {
                name,
                color: None,
                environment: None,
                read_only: false,
                params: ConnectionParams::Sqlite { path: path.clone() },
                ssh: None,
                query_timeout_seconds: u32::try_from(ExecutionContext::DEFAULT_TIMEOUT.as_secs())
                    .ok(),
            };
            let stamp = creation_stamp(&path);
            with_store(&state, move |store| {
                store.create_file_connection(settings, stamp)
            })
            .await
        }
        Err(error) => Err(error),
    };
    if saved.is_err() {
        // Created just now and still empty; the first failure is reported.
        let _ = blocking(move || {
            let _ = std::fs::remove_file(path);
            Ok(())
        })
        .await;
    }
    saved.map(Some)
}

fn pick(app: &AppHandle, suggested: &str) -> Result<Option<PathBuf>> {
    let mut dialog = app
        .dialog()
        .file()
        .set_file_name(suggested)
        .add_filter("SQLite", EXTENSIONS);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(file) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    file.into_path()
        .map(Some)
        .map_err(|error| Error::InvalidInput {
            message: error.to_string(),
        })
}
