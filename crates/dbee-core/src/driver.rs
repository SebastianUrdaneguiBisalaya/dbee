//! Contracts implemented by the database drivers.
//!
//! Connecting is a constructor of each driver, because every database needs
//! different options. An implementation is therefore always connected.
//!
//! One driver is one database session. Each query tab owns its own, so its
//! transaction is independent and ends with it.

use std::{future::Future, path::Path};
use ts_rs::TS;

use async_trait::async_trait;
use serde::Serialize;

use crate::{
    ChangeSet, CsvImport, DescriptionChange, Error, ExecutionContext, ExportFormat, ExportSource,
    Metadata, PageRequest, PlannedStatement, ReferencingKey, Result, ResultPage, SchemaDiagram,
    SqlDialect, TableQuery, TableRef, TableStructure, TableSummary, Value,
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

    /// Closes the connection and releases its resources. An open transaction
    /// is rolled back.
    ///
    /// # Errors
    ///
    /// Fails if the connection cannot be closed cleanly.
    async fn close(&self) -> Result<()>;
}

/// Checks that a database can be reached: connects with `connect`, pings and
/// closes, all within `context`.
///
/// # Errors
///
/// Returns the first failure of connecting or pinging, [`Error::Cancelled`] or
/// [`Error::Timeout`].
///
/// [`Error::Cancelled`]: crate::Error::Cancelled
/// [`Error::Timeout`]: crate::Error::Timeout
pub async fn test_connection<D: Driver>(
    connect: impl Future<Output = Result<D>>,
    context: &ExecutionContext,
) -> Result<()> {
    let driver = context.run(connect).await?;
    let outcome = context.run(driver.ping(context)).await;
    // The ping decides the result; a failing close would only hide it.
    let _ = context.run(driver.close()).await;
    outcome
}

/// Where a session stands with respect to transactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TransactionState {
    /// No transaction: each statement commits on its own.
    Idle,
    /// A transaction is open.
    Active,
    /// A statement failed and the transaction can only be rolled back.
    Failed,
}

/// A connection to a relational database.
#[async_trait]
pub trait SqlDriver: Driver {
    /// The SQL variant this database speaks.
    fn dialect(&self) -> SqlDialect;

    /// Whether the session was opened as read-only, so that the database
    /// itself rejects every write.
    fn read_only(&self) -> bool;

    /// Reads one page of a table with its filters and sorting.
    ///
    /// # Errors
    ///
    /// See [`TableQuery::plan`]; also fails if the database rejects a value for
    /// its column, or the query is cancelled or times out.
    async fn query_table(
        &self,
        query: &TableQuery,
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage>;

    /// Counts the rows of a table that match the filters of `query`. Kept apart
    /// from [`SqlDriver::query_table`] so a slow count never delays the rows.
    ///
    /// # Errors
    ///
    /// See [`TableQuery::plan_count`]; also fails if the query is cancelled or
    /// times out.
    async fn count_table(&self, query: &TableQuery, context: &ExecutionContext) -> Result<u64>;

    /// Writes every row of `source` to the file at `path`, streaming them, and
    /// returns how many. Large exports need a context without a time limit.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for a statement that writes or returns no
    /// rows, [`Error::Storage`] if the file cannot be written, and the errors of
    /// running the query. The destination is left as it was then.
    async fn export(
        &self,
        source: &ExportSource,
        format: ExportFormat,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64>;

    /// Inserts every row of the CSV file at `path`, all or none, and returns
    /// how many. Inside an open transaction they become part of it. Large files
    /// need a context without a time limit.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ImportRow`] with the line of the first invalid row, and
    /// [`Error::InvalidInput`] for a mapping that does not match the table.
    async fn import_csv(
        &self,
        import: &CsvImport,
        path: &Path,
        context: &ExecutionContext,
    ) -> Result<u64>;

    /// Generates the statements of `changes` without running them.
    ///
    /// # Errors
    ///
    /// See [`ChangeSet::plan`]; also fails if the table cannot be described.
    async fn plan_changes(
        &self,
        changes: &ChangeSet,
        context: &ExecutionContext,
    ) -> Result<Vec<PlannedStatement>> {
        let structure = self.describe_table(&changes.table, context).await?;
        changes.plan(&structure, self.dialect())
    }

    /// Applies `changes` all together and returns the rows affected. Inside an
    /// open transaction they become part of it, not yet committed.
    ///
    /// # Errors
    ///
    /// Nothing is applied if any statement fails, or if an update or delete
    /// does not affect exactly one row.
    async fn apply_changes(&self, changes: &ChangeSet, context: &ExecutionContext) -> Result<u64>;

    /// Lists tables and views.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    async fn list_tables(&self, context: &ExecutionContext) -> Result<Vec<TableSummary>>;

    /// Reads every name an editor can complete. Use [`MetadataCache`] to avoid
    /// reading the catalog again.
    ///
    /// [`MetadataCache`]: crate::MetadataCache
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    async fn metadata(&self, context: &ExecutionContext) -> Result<Metadata>;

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

    /// Reads what the user wrote about the database in use. `None` if there is
    /// nothing, or the database cannot hold it, as in MySQL and SQLite.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    async fn database_comment(&self, _context: &ExecutionContext) -> Result<Option<String>> {
        Ok(None)
    }

    /// Generates the statement that saves a description as a comment, without
    /// running it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if the database cannot hold it, as in
    /// SQLite, or the table or column does not exist, and [`Error::ReadOnly`]
    /// on a read-only connection.
    async fn plan_description(
        &self,
        _change: &DescriptionChange,
        _context: &ExecutionContext,
    ) -> Result<String> {
        Err(invalid("this database has no comments"))
    }

    /// Runs the statement of a description only if it is still `approved`, the
    /// one that the user saw. In PostgreSQL it becomes part of an open
    /// transaction.
    ///
    /// # Errors
    ///
    /// See [`SqlDriver::plan_description`]; also fails if the statement is
    /// another one by now, or the database rejects it.
    async fn apply_description(
        &self,
        change: &DescriptionChange,
        approved: &str,
        context: &ExecutionContext,
    ) -> Result<()> {
        if self.plan_description(change, context).await? != approved {
            return Err(invalid("the table changed, so review the SQL again"));
        }
        self.execute(approved, &[], PageRequest::default(), context)
            .await?;
        Ok(())
    }

    /// Lists the foreign keys that point at a table. Apart from
    /// [`SqlDriver::describe_table`], because reading rows does not need them.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    async fn referencing_keys(
        &self,
        table: &TableRef,
        context: &ExecutionContext,
    ) -> Result<Vec<ReferencingKey>>;

    /// Reads the tables, columns and foreign keys of `schema`, or of the
    /// default one, for an entity-relationship diagram. Bounded by the limits
    /// of [`SchemaDiagram`].
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read within `context`.
    async fn diagram(
        &self,
        schema: Option<&str>,
        context: &ExecutionContext,
    ) -> Result<SchemaDiagram>;

    /// Executes one statement and returns the requested page of its result.
    /// `params` fill its placeholders in order, as text the database converts;
    /// see [`SqlDialect::bind_parameters`](crate::SqlDialect::bind_parameters).
    ///
    /// Asking for a later page runs the statement again, so callers must only
    /// do that for statements that do not write.
    ///
    /// # Errors
    ///
    /// Fails if the statement is rejected, cancelled or times out, or if
    /// `params` do not match its placeholders.
    async fn execute(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        context: &ExecutionContext,
    ) -> Result<ResultPage>;

    /// Executes an `UPDATE` or `DELETE` and keeps its changes only if it
    /// affects `expected` rows; the result tells how many it did. With `None`
    /// nothing is kept, which tells how many rows it would affect. Inside an
    /// open transaction only this statement is undone.
    ///
    /// Undoing does not reach what a trigger did outside the database, nor
    /// PostgreSQL sequences.
    ///
    /// # Errors
    ///
    /// See [`SqlDriver::execute`]; also fails on a read-only connection.
    /// Nothing is kept then.
    async fn execute_expecting(
        &self,
        sql: &str,
        params: &[Value],
        page: PageRequest,
        expected: Option<u64>,
        context: &ExecutionContext,
    ) -> Result<ResultPage>;

    /// Asks the database whether a transaction is open, including one started
    /// by typing `BEGIN`.
    ///
    /// # Errors
    ///
    /// Fails if the database does not answer within `context`.
    async fn transaction_state(&self, context: &ExecutionContext) -> Result<TransactionState>;

    /// Starts a transaction.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if one is already open.
    async fn begin(&self, context: &ExecutionContext) -> Result<()> {
        if self.transaction_state(context).await? != TransactionState::Idle {
            return Err(invalid("a transaction is already open"));
        }
        self.execute("BEGIN", &[], PageRequest::default(), context)
            .await?;
        Ok(())
    }

    /// Commits the open transaction.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if none is open or it has failed, and
    /// the database's error if it refuses to commit.
    async fn commit(&self, context: &ExecutionContext) -> Result<()> {
        match self.transaction_state(context).await? {
            TransactionState::Active => {}
            TransactionState::Idle => return Err(invalid("there is no transaction to commit")),
            // PostgreSQL would answer `COMMIT` by rolling back without an error.
            TransactionState::Failed => {
                return Err(invalid(
                    "the transaction failed and can only be rolled back",
                ));
            }
        }
        self.execute("COMMIT", &[], PageRequest::default(), context)
            .await?;
        Ok(())
    }

    /// Rolls back the open transaction. Succeeds if there is none.
    ///
    /// # Errors
    ///
    /// Fails if the database does not roll back within `context`.
    async fn rollback(&self, context: &ExecutionContext) -> Result<()> {
        if self.transaction_state(context).await? != TransactionState::Idle {
            self.execute("ROLLBACK", &[], PageRequest::default(), context)
                .await?;
        }
        Ok(())
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    use async_trait::async_trait;

    use super::{Driver, test_connection};
    use crate::{Error, ExecutionContext, Result};

    struct Unreachable(Arc<AtomicBool>);

    #[async_trait]
    impl Driver for Unreachable {
        async fn ping(&self, _: &ExecutionContext) -> Result<()> {
            Err(Error::Connection {
                message: "refused".into(),
            })
        }

        async fn close(&self) -> Result<()> {
            self.0.store(true, Ordering::Relaxed);
            Ok(())
        }
    }

    #[tokio::test]
    async fn failed_test_reports_the_error_and_closes() {
        let closed = Arc::new(AtomicBool::new(false));
        let driver = Unreachable(closed.clone());
        let outcome = test_connection(async { Ok(driver) }, &ExecutionContext::default()).await;
        assert!(matches!(outcome, Err(Error::Connection { .. })));
        assert!(closed.load(Ordering::Relaxed));
    }
}
