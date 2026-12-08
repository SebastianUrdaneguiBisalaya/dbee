//! What every command shares.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use dbee_core::{CancellationToken, Error, ExecutionContext, Result};
use dbee_storage::{Credentials, Store};

/// Local data of the application and the operations that can be cancelled.
pub(crate) struct AppState {
    pub(crate) store: Arc<Store>,
    // A system without a credential store can still use dbee without secrets.
    credentials: Result<Arc<Credentials>>,
    pub(crate) known_hosts: PathBuf,
    operations: Mutex<HashMap<String, CancellationToken>>,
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
        })
    }

    pub(crate) fn credentials(&self) -> Result<Arc<Credentials>> {
        self.credentials.clone()
    }

    /// Limits of an operation that [`AppState::cancel`] can stop by `id` while
    /// the returned value is alive.
    pub(crate) fn begin(&self, id: &str) -> Operation<'_> {
        let context = ExecutionContext::default();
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
