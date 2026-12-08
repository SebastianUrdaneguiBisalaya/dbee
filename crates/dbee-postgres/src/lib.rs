//! PostgreSQL driver of dbee: TLS connections and sessions.
//!
//! A [`PostgresConnector`] holds the settings of a server and opens any number
//! of independent sessions, each a [`PostgresDriver`].

mod driver;
mod error;
mod tls;

pub use driver::{PostgresConnector, PostgresDriver};
