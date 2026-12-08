//! Local persistence of dbee: saved connections.
//!
//! Everything lives in one SQLite file. Credentials are never stored in it.
//! The API is blocking; async callers must use a blocking task.

mod connections;
mod store;

pub use connections::{Connection, ConnectionDraft, ConnectionId, EnvironmentColor};
pub use store::Store;
