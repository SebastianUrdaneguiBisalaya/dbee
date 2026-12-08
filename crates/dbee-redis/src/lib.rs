//! Redis driver of dbee.
//!
//! The socket and TLS are set up here, not by the client library, so servers can
//! also be reached through a [`Dialer`](dbee_core::Dialer).

mod driver;
mod keys;
mod tls;

pub use driver::{RedisConnector, RedisDriver};
pub use keys::{KeyEntry, KeyKind, KeyPage};
