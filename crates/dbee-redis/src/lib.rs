//! Redis driver of dbee.
//!
//! The socket and TLS are set up here, not by the client library, so servers can
//! also be reached through a [`Dialer`](dbee_core::Dialer).

mod command;
mod console;
mod driver;
mod edits;
mod keys;
mod tls;
mod ttl;
mod values;

pub use command::Command;
pub use console::{CommandReply, Reply};
pub use driver::{RedisConnector, RedisDriver};
pub use edits::{NewValue, ValueEdit};
pub use keys::{KeyEntry, KeyKind, KeyPage};
pub use ttl::Ttl;
pub use values::{Content, HashEntry, ScoredMember, StreamEntry, ValuePage};
