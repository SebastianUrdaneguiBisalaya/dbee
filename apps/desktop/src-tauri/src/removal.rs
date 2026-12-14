//! Removing a database dbee created, with everything it created for it.
//!
//! What to delete is worked out from what exists now, so running it again after
//! a failure finishes the job.

use std::{collections::HashSet, path::PathBuf, time::Duration};

use dbee_core::{ConnectionParams, Error, ExecutionContext, Result};
use dbee_docker::Docker;
use dbee_storage::{ConnectionId, CreatedFile, DockerDatabase};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{
    commands::{blocking, with_store},
    docker::docker,
    state::AppState,
};

// Limit of each Docker call: removing a container waits for it to stop.
const TIMEOUT: Duration = Duration::from_secs(60);

/// What kind of thing a removal deletes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RemovalKind {
    /// The saved connection, with its secrets and history.
    Connection,
    Container,
    Volume,
    Image,
    File,
}

/// One thing to delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct RemovalItem {
    kind: RemovalKind,
    name: String,
}

/// Everything a removal would delete, in order.
#[derive(Serialize, TS)]
pub(crate) struct RemovalPlan {
    items: Vec<RemovalItem>,
    /// The connections that have it open. The user has to close them before it
    /// can be removed.
    open: HashSet<ConnectionId>,
    /// Names of other connections to the file, which stay without it.
    orphaned: Vec<String>,
}

/// How far a removal got.
#[derive(Serialize, TS)]
pub(crate) struct RemovalReport {
    removed: Vec<RemovalItem>,
    remaining: Vec<RemovalItem>,
    /// What stopped it, if it did not finish.
    error: Option<Error>,
}

// What dbee recorded creating for a connection.
enum Record {
    Docker(DockerDatabase),
    File(CreatedFile),
}

async fn record(state: &AppState, id: &ConnectionId) -> Result<Record> {
    let id = id.clone();
    with_store(state, move |store| {
        let container = store
            .docker_databases()?
            .into_iter()
            .find(|database| database.connection == id);
        if let Some(database) = container {
            return Ok(Record::Docker(database));
        }
        store
            .created_files()?
            .into_iter()
            .find(|file| file.connection == id)
            .map(Record::File)
            .ok_or_else(|| Error::InvalidInput {
                message: "dbee did not create this database".into(),
            })
    })
    .await
}

// The connection itself, and any other one on the same file.
fn opened_by(state: &AppState, id: &ConnectionId, record: &Record) -> HashSet<ConnectionId> {
    state.open_connections(|session| {
        session.connection == *id
            || matches!(
                (record, &session.settings.params),
                (Record::File(file), ConnectionParams::Sqlite { path }) if *path == file.path
            )
    })
}

async fn orphaned(state: &AppState, id: &ConnectionId, record: &Record) -> Result<Vec<String>> {
    let Record::File(file) = record else {
        return Ok(Vec::new());
    };
    let (id, path) = (id.clone(), file.path.clone());
    let saved = with_store(state, move |store| store.connections()).await?;
    Ok(saved
        .into_iter()
        .filter(|connection| {
            connection.id != id
                && matches!(
                    &connection.settings.params,
                    ConnectionParams::Sqlite { path: other } if *other == path
                )
        })
        .map(|connection| connection.settings.name)
        .collect())
}

fn item(kind: RemovalKind, name: impl Into<String>) -> RemovalItem {
    RemovalItem {
        kind,
        name: name.into(),
    }
}

// What is there now. Asking Docker first also means that nothing is deleted
// while it cannot be reached.
async fn plan(
    state: &AppState,
    id: &ConnectionId,
    record: &Record,
    docker: Option<&Docker>,
    context: &ExecutionContext,
) -> Result<Vec<RemovalItem>> {
    let connection = id.clone();
    let saved = with_store(state, move |store| store.connection(&connection)).await?;
    let mut items: Vec<RemovalItem> = saved
        .map(|saved| item(RemovalKind::Connection, saved.settings.name))
        .into_iter()
        .collect();
    match (record, docker) {
        (Record::Docker(database), Some(docker)) => {
            let name = &database.container;
            let containers = docker.containers(context).await?;
            if containers.iter().any(|container| container.name == *name) {
                items.push(item(RemovalKind::Container, name));
            }
            if let Some(volume) = &database.volume
                && docker.has_volume(volume, context).await?
            {
                items.push(item(RemovalKind::Volume, volume));
            }
            if let Some(image) = &database.image
                && docker.is_image_unused(image, Some(name), context).await?
            {
                items.push(item(RemovalKind::Image, image));
            }
        }
        (Record::File(file), _) => {
            for path in dbee_sqlite::database_files(&file.path, file.stamp) {
                items.push(item(RemovalKind::File, path.to_string_lossy()));
            }
        }
        (Record::Docker(_), None) => {}
    }
    Ok(items)
}

async fn delete(
    state: &AppState,
    id: &ConnectionId,
    target: &RemovalItem,
    docker: Option<&Docker>,
    context: &ExecutionContext,
) -> Result<bool> {
    let name = &target.name;
    match (target.kind, docker) {
        (RemovalKind::Connection, _) => {
            let credentials = state.credentials()?;
            let id = id.clone();
            with_store(state, move |store| {
                store.delete_connection(&id, &credentials)
            })
            .await?;
        }
        (RemovalKind::File, _) => {
            let path = PathBuf::from(name);
            blocking(move || dbee_sqlite::delete_file(&path)).await?;
        }
        (RemovalKind::Container, Some(docker)) => docker.remove_container(name, context).await?,
        (RemovalKind::Volume, Some(docker)) => docker.remove_volume(name, context).await?,
        (RemovalKind::Image, Some(docker)) => {
            // Kept if something started using it since it was listed.
            if !docker.remove_unused_image(name, context).await? {
                return Ok(false);
            }
            let image = name.clone();
            with_store(state, move |store| store.forget_pulled_image(&image)).await?;
        }
        (_, None) => return Ok(false),
    }
    Ok(true)
}

async fn forget(state: &AppState, id: &ConnectionId) -> Result<()> {
    let id = id.clone();
    with_store(state, move |store| {
        store.forget_docker_database(&id)?;
        store.forget_created_file(&id)
    })
    .await
}

async fn docker_for(state: &AppState, record: &Record) -> Result<Option<Docker>> {
    match record {
        Record::Docker(_) => docker(state).await.map(Some),
        Record::File(_) => Ok(None),
    }
}

#[tauri::command]
pub(crate) async fn plan_database_removal(
    state: State<'_, AppState>,
    operation: String,
    id: ConnectionId,
) -> Result<RemovalPlan> {
    let record = record(&state, &id).await?;
    let docker = docker_for(&state, &record).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let items = plan(&state, &id, &record, docker.as_ref(), &running.context).await?;
    Ok(RemovalPlan {
        items,
        open: opened_by(&state, &id, &record),
        orphaned: orphaned(&state, &id, &record).await?,
    })
}

#[tauri::command]
pub(crate) async fn remove_local_database(
    state: State<'_, AppState>,
    operation: String,
    id: ConnectionId,
    confirmed: bool,
) -> Result<RemovalReport> {
    if !confirmed {
        return Err(Error::InvalidInput {
            message: "removing a database needs confirmation".into(),
        });
    }
    let record = record(&state, &id).await?;
    // Closing sessions is left to the user, who may have unsaved work in them.
    if !opened_by(&state, &id, &record).is_empty() {
        return Err(Error::InvalidInput {
            message: "close the connection before removing its database".into(),
        });
    }
    let docker = docker_for(&state, &record).await?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let context = &running.context;
    let mut remaining = plan(&state, &id, &record, docker.as_ref(), context).await?;
    let mut removed = Vec::new();
    let mut error = None;
    while let Some(target) = remaining.first() {
        match delete(&state, &id, target, docker.as_ref(), context).await {
            Ok(deleted) => {
                let target = remaining.remove(0);
                if deleted {
                    removed.push(target);
                }
            }
            Err(failure) => {
                error = Some(failure);
                break;
            }
        }
    }
    // Kept until nothing is left, so that it can be tried again.
    if error.is_none() {
        forget(&state, &id).await?;
    }
    Ok(RemovalReport {
        removed,
        remaining,
        error,
    })
}
