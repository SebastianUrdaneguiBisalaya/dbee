//! The thread that owns a SQLite connection.
//!
//! SQLite calls block, so they run one at a time on a dedicated thread. A
//! progress handler stops a statement that is cancelled or out of time, which
//! affects only that statement and not the ones queued behind it.

use std::{
    sync::{Mutex, PoisonError, mpsc},
    thread,
    time::Instant,
};

use dbee_core::{Error, ExecutionContext, Result, SqlDialect};
use rusqlite::{Connection, ErrorCode, functions::FunctionFlags, types::ValueRef};
use tokio::sync::oneshot;

// SQLite instructions between two checks for cancellation.
const CHECK_EVERY: i32 = 1_000;

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

enum Message {
    Run(Job),
    Close(oneshot::Sender<()>),
}

pub(crate) struct Worker {
    // `None` once closed.
    queue: Mutex<Option<mpsc::Sender<Message>>>,
}

impl Worker {
    /// Moves `connection` to its own thread.
    pub(crate) fn spawn(mut connection: Connection) -> Result<Self> {
        add_functions(&connection).map_err(|error| Error::Connection {
            message: error.to_string(),
        })?;
        let (queue, messages) = mpsc::channel();
        thread::Builder::new()
            .name("dbee-sqlite".into())
            .spawn(move || {
                // Ends when every sender is gone or on `Close`.
                for message in messages {
                    match message {
                        Message::Run(job) => job(&mut connection),
                        Message::Close(done) => {
                            drop(connection);
                            let _ = done.send(());
                            return;
                        }
                    }
                }
            })
            .map_err(|error| Error::Connection {
                message: error.to_string(),
            })?;
        Ok(Self {
            queue: Mutex::new(Some(queue)),
        })
    }

    /// Runs `operation` on the connection within the limits of `context`.
    pub(crate) async fn run<T: Send + 'static>(
        &self,
        context: &ExecutionContext,
        operation: impl FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T> {
        self.run_interruptible(context, |_| true, operation).await
    }

    /// Like [`Worker::run`], but `operation` is only interrupted if
    /// `interruptible` allows it. Otherwise the caller still gets its answer in
    /// time, while the connection stays busy until `operation` ends.
    pub(crate) async fn run_interruptible<T: Send + 'static>(
        &self,
        context: &ExecutionContext,
        interruptible: impl FnOnce(&Connection) -> bool + Send + 'static,
        operation: impl FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T> {
        let (reply, outcome) = oneshot::channel();
        let token = context.cancellation.clone();
        let deadline = Instant::now().checked_add(context.timeout);
        let expired = move || deadline.is_some_and(|deadline| Instant::now() >= deadline);
        let job: Job = Box::new(move |connection| {
            let stop = {
                let token = token.clone();
                move || token.is_cancelled() || expired()
            };
            // The caller may have given up while this job was queued.
            let result = if stop() {
                Err(stopped(token.is_cancelled()))
            } else {
                let stop = interruptible(connection).then_some(stop);
                connection
                    .progress_handler(CHECK_EVERY, stop)
                    .and_then(|()| operation(connection))
                    .map_err(|error| match error.sqlite_error_code() {
                        Some(ErrorCode::OperationInterrupted) => stopped(token.is_cancelled()),
                        Some(ErrorCode::ReadOnly) => Error::ReadOnly,
                        _ => query_error(error),
                    })
            };
            let _ = connection.progress_handler(0, None::<fn() -> bool>);
            let _ = reply.send(result);
        });
        self.send(Message::Run(job))?;
        context
            .run(async { outcome.await.unwrap_or_else(|_| Err(closed())) })
            .await
    }

    /// Runs a write that must report what really happened: it is not abandoned
    /// when `context` expires, so `operation` has to check `stop` itself and
    /// undo its work.
    pub(crate) async fn run_to_end<T: Send + 'static>(
        &self,
        context: &ExecutionContext,
        operation: impl FnOnce(&Connection, &dyn Fn() -> Result<()>) -> T + Send + 'static,
    ) -> Result<T> {
        let (reply, outcome) = oneshot::channel();
        let token = context.cancellation.clone();
        let deadline = Instant::now().checked_add(context.timeout);
        let job: Job = Box::new(move |connection| {
            let stop = || {
                let expired = deadline.is_some_and(|deadline| Instant::now() >= deadline);
                if token.is_cancelled() || expired {
                    Err(stopped(token.is_cancelled()))
                } else {
                    Ok(())
                }
            };
            let _ = reply.send(operation(connection, &stop));
        });
        self.send(Message::Run(job))?;
        outcome.await.map_err(|_| closed())
    }

    /// Closes the connection after the queued work.
    pub(crate) async fn close(&self) -> Result<()> {
        let Some(queue) = self.queue().take() else {
            return Ok(());
        };
        let (done, finished) = oneshot::channel();
        queue.send(Message::Close(done)).map_err(|_| closed())?;
        finished.await.map_err(|_| closed())
    }

    fn send(&self, message: Message) -> Result<()> {
        self.queue()
            .as_ref()
            .ok_or_else(closed)?
            .send(message)
            .map_err(|_| closed())
    }

    fn queue(&self) -> std::sync::MutexGuard<'_, Option<mpsc::Sender<Message>>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// Used by the searches that dbee generates.
fn add_functions(connection: &Connection) -> rusqlite::Result<()> {
    connection.create_scalar_function(
        SqlDialect::SQLITE_LOWER,
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |arguments| {
            Ok(match arguments.get_raw(0) {
                ValueRef::Text(text) => Some(String::from_utf8_lossy(text).to_lowercase()),
                _ => None,
            })
        },
    )
}

fn stopped(cancelled: bool) -> Error {
    if cancelled {
        Error::Cancelled
    } else {
        Error::Timeout
    }
}

fn closed() -> Error {
    Error::Connection {
        message: "the connection is closed".into(),
    }
}

pub(crate) fn query_error(error: rusqlite::Error) -> Error {
    if matches!(error, rusqlite::Error::MultipleStatement) {
        return Error::MultipleStatements;
    }
    Error::Query {
        code: error
            .sqlite_error()
            .map(|cause| cause.extended_code.to_string()),
        message: error.to_string(),
    }
}
