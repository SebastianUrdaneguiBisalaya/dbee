//! SQLite driver of dbee: connection, schema exploration and queries.

mod driver;
mod execute;
mod schema;
mod worker;

pub use driver::SqliteDriver;
