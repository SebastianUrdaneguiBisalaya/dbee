//! Commands about Docker.

use std::{path::PathBuf, time::Duration};

use dbee_core::{Error, ExecutionContext, Result};
use dbee_docker::{Detection, Docker, Engine};
use dbee_storage::{
    Connection, ConnectionDraft, ConnectionId, SecretChange, SecretChanges, SecretString, Store,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;
use ts_rs::TS;

use crate::{
    commands::{blocking, with_store},
    connect::{self, Secrets},
    state::AppState,
};

// The CLI answers at once unless its engine is stuck.
const TIMEOUT: Duration = Duration::from_secs(10);
// A first start initializes the data, which is slow on some disks.
const START_TIMEOUT: Duration = Duration::from_secs(180);
// An image of more than a gigabyte on a slow network.
const PULL_TIMEOUT: Duration = Duration::from_secs(30 * 60);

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

/// The image a new database would run.
#[derive(Serialize, TS)]
pub(crate) struct ImageStatus {
    name: String,
    present: bool,
}

/// The password of a new database. Not `Debug`, so it cannot be logged.
#[derive(Deserialize, TS)]
#[serde(tag = "action", content = "value", rename_all = "camelCase")]
pub(crate) enum PasswordInput {
    Generate,
    Own(String),
}

/// What the creation of a database is doing.
#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CreationStage {
    Pulling,
    Starting,
    Waiting,
}

/// A database dbee created in Docker.
#[derive(Serialize, TS)]
pub(crate) struct LocalDatabase {
    container: String,
    engine: Engine,
    running: bool,
    connection: Option<ConnectionId>,
}

async fn docker(state: &AppState) -> Result<Docker> {
    let saved = with_store(state, Store::docker_path).await?;
    Docker::find(saved.as_deref())
}

#[tauri::command]
pub(crate) async fn docker_image(
    state: State<'_, AppState>,
    operation: String,
    engine: Engine,
) -> Result<ImageStatus> {
    let docker = docker(&state).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    Ok(ImageStatus {
        name: engine.image().into(),
        present: docker.has_image(engine, &running.context).await?,
    })
}

// `pull` is the user's confirmation to download the image.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn create_docker_database(
    state: State<'_, AppState>,
    operation: String,
    engine: Engine,
    name: String,
    password: PasswordInput,
    keep_data: bool,
    pull: bool,
    on_stage: Channel<CreationStage>,
) -> Result<Connection> {
    // Everything that can be refused is, before anything is created.
    if name.trim().is_empty() {
        return Err(Error::InvalidInput {
            message: "name is required".into(),
        });
    }
    let password = match password {
        PasswordInput::Generate => dbee_docker::generate_password(),
        PasswordInput::Own(password) => SecretString::from(password),
    };
    dbee_docker::check_password(engine, &password)?;
    let credentials = state.credentials()?;
    let docker = docker(&state).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let limit = |timeout| ExecutionContext {
        cancellation: running.context.cancellation.clone(),
        timeout,
    };
    // Losing a progress message must not stop the creation.
    let stage = |stage| drop(on_stage.send(stage));

    if !docker.has_image(engine, &running.context).await? {
        if !pull {
            return Err(Error::InvalidInput {
                message: format!("the image {} is not downloaded", engine.image()),
            });
        }
        stage(CreationStage::Pulling);
        docker.pull(engine, &limit(PULL_TIMEOUT)).await?;
        with_store(&state, move |store| {
            store.record_pulled_image(engine.image())
        })
        .await?;
    }

    stage(CreationStage::Starting);
    let starting = limit(START_TIMEOUT);
    let created = docker
        .create(engine, &password, keep_data, &starting)
        .await?;
    let settings = ConnectionDraft {
        name,
        color: None,
        environment: None,
        read_only: false,
        params: engine.params(created.port),
        ssh: None,
        query_timeout_seconds: u32::try_from(ExecutionContext::DEFAULT_TIMEOUT.as_secs()).ok(),
    };
    let outcome = async {
        stage(CreationStage::Waiting);
        dbee_docker::wait_until_ready(|| ping(&settings, &password, &starting), &starting).await?;
        let (container, volume) = (created.container.clone(), created.volume.clone());
        let secrets = SecretChanges {
            password: SecretChange::Set(password.clone()),
            ssh: SecretChange::Keep,
        };
        let settings = settings.clone();
        with_store(&state, move |store| {
            let connection = store.save_connection(None, settings, secrets, &credentials)?;
            let recorded = store.record_docker_database(
                &connection.id,
                &container,
                volume.as_deref(),
                engine.image(),
            );
            if let Err(error) = recorded {
                // The first failure is the one worth reporting.
                let _ = store.delete_connection(&connection.id, &credentials);
                return Err(error);
            }
            Ok(connection)
        })
        .await
    }
    .await;
    if outcome.is_err() {
        docker.discard(&created).await;
    }
    outcome
}

// One attempt to reach a database that is starting.
async fn ping(
    settings: &ConnectionDraft,
    password: &SecretString,
    starting: &ExecutionContext,
) -> Result<()> {
    let settings = settings.clone();
    let secrets = Secrets {
        password: Some(password.clone()),
        ssh: None,
    };
    let context = ExecutionContext {
        cancellation: starting.cancellation.clone(),
        timeout: TIMEOUT,
    };
    // See `test_connection`: this future cannot be proven `Send`.
    blocking(move || {
        // There is no SSH, so the known hosts are never read.
        tauri::async_runtime::block_on(connect::test(
            &settings,
            &secrets,
            std::path::Path::new(""),
            None,
            &context,
        ))
    })
    .await
}

#[tauri::command]
pub(crate) async fn list_docker_databases(
    state: State<'_, AppState>,
    operation: String,
) -> Result<Vec<LocalDatabase>> {
    let docker = docker(&state).await?;
    let recorded = with_store(&state, Store::docker_databases).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let containers = docker.containers(&running.context).await?;
    Ok(containers
        .into_iter()
        .map(|container| LocalDatabase {
            connection: recorded
                .iter()
                .find(|record| record.container == container.name)
                .map(|record| record.connection.clone()),
            container: container.name,
            engine: container.engine,
            running: container.running,
        })
        .collect())
}

#[tauri::command]
pub(crate) async fn start_docker_database(
    state: State<'_, AppState>,
    operation: String,
    container: String,
) -> Result<()> {
    let docker = docker(&state).await?;
    let running = state.begin(&operation, ExecutionContext::default());
    docker.start(&container, &running.context).await
}

#[tauri::command]
pub(crate) async fn stop_docker_database(
    state: State<'_, AppState>,
    operation: String,
    container: String,
) -> Result<()> {
    let docker = docker(&state).await?;
    let running = state.begin(&operation, ExecutionContext::default());
    docker.stop(&container, &running.context).await
}

#[tauri::command]
pub(crate) async fn remove_docker_database(
    state: State<'_, AppState>,
    operation: String,
    container: String,
    remove_volume: bool,
    confirmed: bool,
) -> Result<()> {
    let docker = docker(&state).await?;
    let running = state.begin(&operation, ExecutionContext::default());
    docker
        .remove(&container, remove_volume, confirmed, &running.context)
        .await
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
