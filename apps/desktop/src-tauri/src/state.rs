//! What every command shares.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use dbee_core::{CancellationToken, Error, ExecutionContext, Result};
use dbee_storage::{ConnectionId, Credentials, Store};

use crate::{analysis::Permissions, session::Session};

/// Local data of the application and the operations that can be cancelled.
pub(crate) struct AppState {
    pub(crate) store: Arc<Store>,
    // A system without a credential store can still use dbee without secrets.
    credentials: Result<Arc<Credentials>>,
    pub(crate) known_hosts: PathBuf,
    operations: Mutex<HashMap<String, CancellationToken>>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    pub(crate) analysis: Permissions,
}

impl AppState {
    pub(crate) fn open(directory: &Path) -> Result<Self> {
        std::fs::create_dir_all(directory).map_err(|error| Error::Storage {
            message: error.to_string(),
        })?;
        Ok(Self {
            store: Arc::new(Store::open(&directory.join("dbee.db"))?),
            credentials: Credentials::system().map(Arc::new),
            known_hosts: directory.join("known_hosts"),
            operations: Mutex::default(),
            sessions: Mutex::default(),
            analysis: Permissions::default(),
        })
    }

    /// Local data in memory and no credential store, so a test never reaches
    /// that of the system.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Result<Self> {
        Ok(Self {
            store: Arc::new(Store::open_in_memory()?),
            credentials: Err(Error::Storage {
                message: "no credential store".into(),
            }),
            known_hosts: PathBuf::new(),
            operations: Mutex::default(),
            sessions: Mutex::default(),
            analysis: Permissions::default(),
        })
    }

    pub(crate) fn credentials(&self) -> Result<Arc<Credentials>> {
        self.credentials.clone()
    }

    /// Limits of an operation that [`AppState::cancel`] can stop by `id` while
    /// the returned value is alive.
    pub(crate) fn begin(&self, id: &str, context: ExecutionContext) -> Operation<'_> {
        self.operations()
            .insert(id.to_owned(), context.cancellation.clone());
        Operation {
            state: self,
            id: id.to_owned(),
            context,
        }
    }

    pub(crate) fn cancel(&self, id: &str) {
        if let Some(token) = self.operations().get(id) {
            token.cancel();
        }
    }

    pub(crate) fn session(&self, id: &str) -> Result<Arc<Session>> {
        self.sessions()
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Connection {
                message: "the connection is closed".into(),
            })
    }

    /// Keeps `session` open under `id`, replacing any other.
    pub(crate) fn add_session(&self, id: String, session: Session) {
        self.sessions().insert(id, Arc::new(session));
    }

    /// The connections, without repeats, with an open session that `matches`.
    pub(crate) fn open_connections(
        &self,
        matches: impl Fn(&Session) -> bool,
    ) -> HashSet<ConnectionId> {
        self.sessions()
            .values()
            .filter(|session| matches(session))
            .map(|session| session.connection.clone())
            .collect()
    }

    pub(crate) fn remove_session(&self, id: &str) -> Option<Arc<Session>> {
        self.sessions().remove(id)
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Session>>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn operations(&self) -> std::sync::MutexGuard<'_, HashMap<String, CancellationToken>> {
        self.operations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// A running operation, forgotten when dropped.
pub(crate) struct Operation<'a> {
    state: &'a AppState,
    id: String,
    pub(crate) context: ExecutionContext,
}

impl Drop for Operation<'_> {
    fn drop(&mut self) {
        self.state.operations().remove(&self.id);
    }
}
