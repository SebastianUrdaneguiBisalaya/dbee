//! MySQL driver: sessions, query execution and schema reading.

mod driver;
mod error;
mod execute;
mod schema;
mod tunnel;
mod value;

pub use driver::{MysqlConnector, MysqlDriver};
