//! The databases dbee created, as they are now.

use std::{collections::HashMap, time::Duration};

use dbee_core::{ConnectionParams, Error, ExecutionContext, Result};
use dbee_docker::{Container, Engine};
use dbee_storage::{Connection, ConnectionId, CreatedFile, DockerDatabase};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{
    commands::{blocking, with_store},
    docker::docker,
    state::AppState,
};

const TIMEOUT: Duration = Duration::from_secs(10);

/// How the container of a database is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ContainerStatus {
    Running,
    Stopped,
    /// Removed without dbee.
    Missing,
    /// Docker could not be asked.
    Unknown,
}

/// A database that runs in Docker.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
pub(crate) struct DockerEntry {
    connection: ConnectionId,
    /// Of its connection, or of its container once that was deleted.
    name: String,
    /// Unknown if neither the connection nor the container is left.
    engine: Option<Engine>,
    container: String,
    status: ContainerStatus,
}

/// A database file.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
pub(crate) struct FileEntry {
    connection: ConnectionId,
    /// Of its connection, or of the file once that was deleted.
    name: String,
    path: String,
    missing: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LocalDatabases {
    docker: Vec<DockerEntry>,
    files: Vec<FileEntry>,
    /// Why the containers could not be asked about.
    docker_error: Option<Error>,
}

// `containers` is `None` when Docker could not be asked.
fn docker_entry(
    record: DockerDatabase,
    connection: Option<&Connection>,
    containers: Option<&[Container]>,
) -> DockerEntry {
    let found = containers.and_then(|all| all.iter().find(|c| c.name == record.container));
    let status = match (containers, found) {
        (None, _) => ContainerStatus::Unknown,
        (_, None) => ContainerStatus::Missing,
        (_, Some(container)) if container.running => ContainerStatus::Running,
        _ => ContainerStatus::Stopped,
    };
    let saved = connection.and_then(|connection| match connection.settings.params {
        ConnectionParams::Postgres { .. } => Some(Engine::Postgres),
        ConnectionParams::Mysql { .. } => Some(Engine::Mysql),
        ConnectionParams::Redis { .. } => Some(Engine::Redis),
        ConnectionParams::Sqlite { .. } => None,
    });
    DockerEntry {
        name: connection.map_or_else(
            || record.container.clone(),
            |connection| connection.settings.name.clone(),
        ),
        engine: found.map(|container| container.engine).or(saved),
        connection: record.connection,
        container: record.container,
        status,
    }
}

fn file_entry(file: CreatedFile, connection: Option<&Connection>) -> FileEntry {
    let path = file.path.to_string_lossy().into_owned();
    FileEntry {
        name: connection.map_or_else(
            || {
                let name = file.path.file_name();
                name.map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned())
            },
            |connection| connection.settings.name.clone(),
        ),
        missing: !file.path.is_file(),
        connection: file.connection,
        path,
    }
}

#[tauri::command]
pub(crate) async fn list_local_databases(
    state: State<'_, AppState>,
    operation: String,
) -> Result<LocalDatabases> {
    let (containers, files, connections) = with_store(&state, |store| {
        let connections: HashMap<ConnectionId, Connection> = store
            .connections()?
            .into_iter()
            .map(|connection| (connection.id.clone(), connection))
            .collect();
        Ok((
            store.docker_databases()?,
            store.created_files()?,
            connections,
        ))
    })
    .await?;
    // Files are listed even if Docker fails, and Docker is not needed for them.
    let (running_containers, docker_error) = if containers.is_empty() {
        (None, None)
    } else {
        let asked = async {
            let docker = docker(&state).await?;
            let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
            docker.containers(&running.context).await
        };
        match asked.await {
            Ok(found) => (Some(found), None),
            Err(error) => (None, Some(error)),
        }
    };
    let docker = containers
        .into_iter()
        .map(|record| {
            let connection = connections.get(&record.connection);
            docker_entry(record, connection, running_containers.as_deref())
        })
        .collect();
    // Looking for the files blocks.
    let files = blocking(move || {
        Ok(files
            .into_iter()
            .map(|file| {
                let connection = connections.get(&file.connection);
                file_entry(file, connection)
            })
            .collect())
    })
    .await?;
    Ok(LocalDatabases {
        docker,
        files,
        docker_error,
    })
}

#[cfg(test)]
mod tests {
    use dbee_docker::{Container, Engine};
    use dbee_storage::{ConnectionId, CreatedFile, DockerDatabase};

    use super::{ContainerStatus, docker_entry, file_entry};

    #[test]
    fn entries_say_what_is_left_of_each_database() {
        let record = || DockerDatabase {
            connection: ConnectionId("c".into()),
            container: "dbee-a".into(),
            volume: None,
            image: None,
        };
        let container = |running| Container {
            name: "dbee-a".into(),
            engine: Engine::Redis,
            running,
        };
        let status =
            |containers: Option<&[Container]>| docker_entry(record(), None, containers).status;
        assert_eq!(status(None), ContainerStatus::Unknown);
        assert_eq!(status(Some(&[])), ContainerStatus::Missing);
        assert_eq!(status(Some(&[container(true)])), ContainerStatus::Running);
        assert_eq!(status(Some(&[container(false)])), ContainerStatus::Stopped);
        // Without its connection it is still listed, to finish removing it.
        assert_eq!(docker_entry(record(), None, None).name, "dbee-a");

        let file = CreatedFile {
            connection: ConnectionId("f".into()),
            path: "/nowhere/a.db".into(),
            stamp: None,
        };
        let entry = file_entry(file, None);
        assert_eq!((entry.name.as_str(), entry.missing), ("a.db", true));
    }
}
