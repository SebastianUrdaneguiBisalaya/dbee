//! Cancellation and time limits.

use std::{future::Future, time::Duration};

use tokio_util::sync::CancellationToken;

use crate::{Error, Result};

/// Limits under which an operation runs.
#[derive(Debug, Clone)]
pub struct ExecutionContext {
    /// Cancels the operation when triggered.
    pub cancellation: CancellationToken,
    /// Longest time the operation may take.
    pub timeout: Duration,
}

impl ExecutionContext {
    /// Time limit used by [`ExecutionContext::default`].
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

    /// Creates a context that can be cancelled, with `timeout` as its time
    /// limit or none at all.
    pub fn with_timeout(timeout: Option<Duration>) -> Self {
        Self {
            cancellation: CancellationToken::new(),
            // Too far in the future to ever be reached.
            timeout: timeout.unwrap_or(Duration::MAX),
        }
    }

    /// Runs `operation` until it finishes, is cancelled or times out.
    ///
    /// Stopping only drops the future. A driver must also tell its database
    /// to abort the statement when it receives either of those errors.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Cancelled`], [`Error::Timeout`] or the error of
    /// `operation`.
    pub async fn run<T>(&self, operation: impl Future<Output = Result<T>>) -> Result<T> {
        tokio::select! {
            // Checked first so a cancelled operation never starts.
            biased;
            () = self.cancellation.cancelled() => Err(Error::Cancelled),
            outcome = tokio::time::timeout(self.timeout, operation) => {
                outcome.unwrap_or(Err(Error::Timeout))
            }
        }
    }
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self {
            cancellation: CancellationToken::new(),
            timeout: Self::DEFAULT_TIMEOUT,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use super::ExecutionContext;
    use crate::{Error, Result};

    #[tokio::test(start_paused = true)]
    async fn stops_on_timeout() {
        let outcome = ExecutionContext::default()
            .run(pending::<Result<()>>())
            .await;
        assert_eq!(outcome, Err(Error::Timeout));
    }

    #[tokio::test(start_paused = true)]
    async fn no_limit_waits_but_can_still_be_cancelled() {
        let context = ExecutionContext::with_timeout(None);
        let token = context.cancellation.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(86_400)).await;
            token.cancel();
        });
        let outcome = context.run(pending::<Result<()>>()).await;
        assert_eq!(outcome, Err(Error::Cancelled));
    }

    #[tokio::test]
    async fn cancelled_operation_never_runs() {
        let context = ExecutionContext::default();
        context.cancellation.cancel();
        let outcome = context.run(async { Err::<(), _>(Error::Timeout) }).await;
        assert_eq!(outcome, Err(Error::Cancelled));
    }
}
