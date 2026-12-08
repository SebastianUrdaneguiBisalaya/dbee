//! Contracts implemented by the database drivers.
//!
//! Connecting is a constructor of each driver, because every database needs
//! different options. An implementation is therefore always connected.

use async_trait::async_trait;

use crate::{
    ExecutionContext, PageRequest, Result, ResultPage, TableRef, TableStructure, TableSummary,
};

/// What every database connection can do.
#[async_trait]
pub trait Driver: Send + Sync {
    /// Checks that the connection is usable.
    ///
    /// # Errors
    ///
    /// Fails if the database does not answer within `context`.
    async fn ping(&self, context: &ExecutionContext) -> Result<()>;

    /// Closes the connection and releases its resources.
    ///
    /// # Errors
    ///
    /// Fails if the connection cannot be closed cleanly.
    async fn close(&self) -> Result<()>;
}

/// A connection to a relational database.
#[async_trait]
pub trait SqlDriver: Driver {
    /// Lists tables and views.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>>;

    /// Describes the columns, indexes and foreign keys of a table.
    ///
    /// # Errors
    ///
    /// Fails if the table does not exist or cannot be read within `context`.
    async fn describe_table(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<TableStructure>;

    /// Executes one statement and returns the requested page of its result.
    ///
    /// Asking for a later page runs the statement again, so callers must only
    /// do that for statements that do not write.
    ///
    /// # Errors
    ///
    /// Fails if the statement is rejected, cancelled or times out.
    async fn execute(
        &self,
        sql: &str,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage>;
}
