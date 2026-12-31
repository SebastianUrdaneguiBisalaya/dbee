//! Local persistence of dbee: saved connections, query history, saved queries,
//! diagram layouts, descriptions, AI conversations, preferences, created containers and files, and secrets.
//!
//! Settings live in one SQLite file. Secrets are never written to it: they go to
//! the operating system's credential store.
//! The API is blocking; async callers must use a blocking task.

mod ai;
mod changes;
mod connections;
mod conversations;
mod credentials;
mod descriptions;
mod diagram;
mod docker;
mod files;
mod history;
mod redact;
mod saved;
mod settings;
mod store;
mod url_import;

pub use ai::AiChoice;
pub use changes::ChangeId;
pub use connections::{
    Connection, ConnectionDraft, ConnectionId, Environment, EnvironmentColor, SecretChange,
    SecretChanges,
};
pub use conversations::{
    AnswerEnd, AnswerPart, Change, Conversation, Message, MessageContent, NewQuestion,
};
pub use credentials::Credentials;
pub use diagram::NodePosition;
pub use docker::DockerDatabase;
pub use files::CreatedFile;
pub use history::{HistoryEntry, NewHistoryEntry};
pub use saved::{MAX_SAVED_QUERIES, SavedQuery};
pub use secrecy::SecretString;
pub use store::Store;
pub use url_import::{ImportedConnection, parse_connection_url};
