//! Translates client errors.

use std::error::Error as _;

use dbee_core::Error;
use tokio_postgres::error::SqlState;

pub(crate) fn connection_error(error: tokio_postgres::Error) -> Error {
    Error::Connection {
        message: describe(&error),
    }
}

pub(crate) fn query_error(error: tokio_postgres::Error) -> Error {
    // Reported as such wherever the write was attempted from.
    if error.code() == Some(&SqlState::READ_ONLY_SQL_TRANSACTION) {
        return Error::ReadOnly;
    }
    Error::Query {
        code: error.code().map(|state| state.code().to_owned()),
        message: describe(&error),
    }
}

// The client's own message is only "db error"; the cause says what happened.
fn describe(error: &tokio_postgres::Error) -> String {
    if let Some(database) = error.as_db_error() {
        return database.message().to_owned();
    }
    let mut message = error.to_string();
    let mut cause = error.source();
    while let Some(current) = cause {
        message = format!("{message}: {current}");
        cause = current.source();
    }
    message
}
