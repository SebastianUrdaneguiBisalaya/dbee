//! PostgreSQL driver of dbee: TLS connections, sessions, schema exploration and queries.
//!
//! A [`PostgresConnector`] holds the settings of a server and opens any number
//! of independent sessions, each a [`PostgresDriver`].

mod changes;
mod driver;
mod error;
mod execute;
mod schema;
mod tls;
mod value;

pub use driver::{PostgresConnector, PostgresDriver};
