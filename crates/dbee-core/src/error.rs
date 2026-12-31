//! The error type shared by all crates.

use serde::Serialize;
use ts_rs::TS;

use crate::{Destructive, DestructiveStatement};

/// Result of a dbee operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why an operation failed.
///
/// Serializable so it can reach the interface. Messages must never contain
/// credentials or connection strings.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Error {
    /// The server or database file could not be reached or opened.
    #[error("connection failed: {message}")]
    Connection {
        /// Description safe to show to the user.
        message: String,
    },
    /// An SSH server seen for the first time. It can be trusted by approving
    /// its fingerprint.
    #[error("unknown SSH host key of {host}:{port}: {fingerprint}")]
    UnknownHostKey {
        /// SSH server.
        host: String,
        /// Its port.
        port: u16,
        /// SHA-256 fingerprint of the key it presented.
        fingerprint: String,
    },
    /// An SSH server presented a different key than before, which may mean
    /// someone is intercepting the connection.
    #[error("the SSH host key of {host}:{port} changed to {fingerprint}")]
    HostKeyChanged {
        /// SSH server.
        host: String,
        /// Its port.
        port: u16,
        /// SHA-256 fingerprint of the new key.
        fingerprint: String,
    },
    /// The database rejected a statement.
    #[error("query failed: {message}")]
    Query {
        /// Message reported by the database.
        message: String,
        /// Database error code, such as a PostgreSQL SQLSTATE.
        code: Option<String>,
    },
    /// The caller passed a value that cannot be used.
    #[error("invalid input: {message}")]
    InvalidInput {
        /// What is wrong with the input.
        message: String,
    },
    /// Local data of dbee could not be read or written.
    #[error("storage failed: {message}")]
    Storage {
        /// What went wrong.
        message: String,
    },
    /// A file is already where a new one would be created.
    #[error("a file already exists there")]
    FileExists,
    /// There is no Docker command line program.
    #[error("Docker is not installed")]
    DockerNotInstalled,
    /// The Docker engine does not answer.
    #[error("Docker is not running")]
    DockerNotRunning,
    /// Docker could not do what was asked.
    #[error("Docker failed: {message}")]
    Docker {
        /// What Docker or the system reported.
        message: String,
    },
    /// The AI provider does not accept the API key.
    #[error("the AI provider rejected the API key")]
    AiKeyRejected,
    /// The account of the user reached a limit of the AI provider, or has no
    /// credit left.
    #[error("the AI provider reached a limit of the account")]
    AiLimited,
    /// The AI provider could not be reached.
    #[error("the AI provider could not be reached")]
    AiUnreachable,
    /// The AI provider could not do what was asked. What it says is left out,
    /// since it can quote the API key.
    #[error("the AI provider failed")]
    AiFailed {
        /// Its HTTP status, or `None` if the answer made no sense.
        status: Option<u16>,
    },
    /// Several statements where only one can run, so none did.
    #[error("only one statement can run at a time")]
    MultipleStatements,
    /// A row of an imported file is invalid, so nothing was imported.
    #[error("line {line}: {message}")]
    ImportRow {
        /// Line of the file where the row starts.
        line: u64,
        /// What is wrong with it.
        message: String,
    },
    /// A row being edited no longer matches exactly one row.
    #[error("the row was changed or removed, so nothing was applied")]
    RowMismatch,
    /// The statement would write through a read-only connection.
    #[error("the connection is read-only")]
    ReadOnly,
    /// The statement destroys data and the user has not confirmed it.
    #[error("the statement needs confirmation")]
    Unconfirmed {
        /// What it would destroy.
        reason: Destructive,
        /// Rows it would update or delete, or `None` if that is not known.
        rows: Option<u64>,
    },
    /// A script holds statements that destroy data and the user has not
    /// confirmed them, so none of it ran.
    #[error("the script needs confirmation")]
    UnconfirmedScript {
        /// Every one of them, in order.
        statements: Vec<DestructiveStatement>,
    },
    /// The user cancelled the operation.
    #[error("operation cancelled")]
    Cancelled,
    /// The operation exceeded its time limit.
    #[error("operation timed out")]
    Timeout,
}
