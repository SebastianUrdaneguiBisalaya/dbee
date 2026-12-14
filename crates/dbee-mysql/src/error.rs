//! Translates client errors.

use std::error::Error as _;

use dbee_core::Error;

// `ER_CANT_EXECUTE_IN_READ_ONLY_TRANSACTION`.
const READ_ONLY: u16 = 1792;

pub(crate) fn connection_error(error: mysql_async::Error) -> Error {
    Error::Connection {
        message: describe(&error),
    }
}

pub(crate) fn query_error(error: mysql_async::Error) -> Error {
    match &error {
        mysql_async::Error::Server(server) if server.code == READ_ONLY => Error::ReadOnly,
        mysql_async::Error::Server(server) => Error::Query {
            message: server.message.clone(),
            code: Some(server.state.clone()),
        },
        // The session cannot be used after these.
        _ => connection_error(error),
    }
}

fn describe(error: &mysql_async::Error) -> String {
    if let mysql_async::Error::Server(server) = error {
        return server.message.clone();
    }
    let mut message = error.to_string();
    let mut cause = error.source();
    while let Some(current) = cause {
        let text = current.to_string();
        if !message.contains(&text) {
            message = format!("{message}: {text}");
        }
        cause = current.source();
    }
    message
}
