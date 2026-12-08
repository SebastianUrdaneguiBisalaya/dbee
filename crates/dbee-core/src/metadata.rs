//! The names an SQL editor completes, and their cache.

use std::sync::Arc;
use ts_rs::TS;

use serde::Serialize;
use tokio::sync::Mutex;

use crate::{ExecutionContext, Result, SqlDriver, TableKind, TableRef};

/// A column that can be completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MetadataColumn {
    /// Column name.
    pub name: String,
    /// Declared type.
    pub type_name: String,
}

/// A table or view with its columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct MetadataTable {
    /// The table or view.
    pub table: TableRef,
    /// Whether it is a table or a view.
    pub kind: TableKind,
    /// Whether it can be named without its schema.
    pub unqualified: bool,
    /// Columns in table order. Empty for a view that no longer resolves.
    pub columns: Vec<MetadataColumn>,
}

/// A function or procedure stored in the database. Overloads share one entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct MetadataFunction {
    /// Schema that owns it.
    pub schema: String,
    /// Function name, unquoted.
    pub name: String,
    /// Whether it can be called without its schema.
    pub unqualified: bool,
}

/// Everything of a database that can be completed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct Metadata {
    /// Schema names, including empty ones.
    pub schemas: Vec<String>,
    /// Tables and views, ordered by schema and name.
    pub tables: Vec<MetadataTable>,
    /// Stored functions, ordered by schema and name. Built-in ones are left to
    /// the editor, and SQLite stores none.
    pub functions: Vec<MetadataFunction>,
    /// Whether the catalog was too large and some names are missing.
    pub truncated: bool,
}

impl Metadata {
    /// Most columns kept, so a huge catalog cannot exhaust memory.
    pub const MAX_COLUMNS: usize = 100_000;
    /// Most functions kept, for the same reason.
    pub const MAX_FUNCTIONS: usize = 10_000;
}

/// The metadata of one connection, shared by all its sessions.
#[derive(Debug, Default)]
pub struct MetadataCache {
    // Held while loading, so concurrent requests read the catalog once.
    value: Mutex<Option<Arc<Metadata>>>,
}

impl MetadataCache {
    /// Returns the cached metadata, reading it through `driver` the first time.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    pub async fn get(
        &self,
        driver: &dyn SqlDriver,
        context: &ExecutionContext,
    ) -> Result<Arc<Metadata>> {
        self.load(driver, context, false).await
    }

    /// Reads the metadata again. The cached one is kept if that fails.
    ///
    /// # Errors
    ///
    /// Same as [`MetadataCache::get`].
    pub async fn refresh(
        &self,
        driver: &dyn SqlDriver,
        context: &ExecutionContext,
    ) -> Result<Arc<Metadata>> {
        self.load(driver, context, true).await
    }

    async fn load(
        &self,
        driver: &dyn SqlDriver,
        context: &ExecutionContext,
        reload: bool,
    ) -> Result<Arc<Metadata>> {
        let mut value = context.run(async { Ok(self.value.lock().await) }).await?;
        if let Some(cached) = value.as_ref().filter(|_| !reload) {
            return Ok(cached.clone());
        }
        // The driver applies `context` itself and aborts on the server.
        let fresh = Arc::new(driver.metadata(context).await?);
        *value = Some(fresh.clone());
        Ok(fresh)
    }
}
