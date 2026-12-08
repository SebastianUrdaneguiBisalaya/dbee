//! Contracts implemented by the database drivers.
//!
//! Connecting is a constructor of each driver, because every database needs
//! different options. An implementation is therefore always connected.

use std::future::Future;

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
