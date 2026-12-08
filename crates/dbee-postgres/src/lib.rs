//! PostgreSQL driver of dbee: TLS connections, sessions and schema exploration.
//!
//! A [`PostgresConnector`] holds the settings of a server and opens any number
//! of independent sessions, each a [`PostgresDriver`].

mod driver;
mod error;
mod schema;
mod tls;

pub use driver::{PostgresConnector, PostgresDriver};
