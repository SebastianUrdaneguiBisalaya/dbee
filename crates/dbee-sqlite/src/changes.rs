//! Applies planned row changes atomically.

use dbee_core::{Error, ImportRows, PlannedStatement, Result, Value};
use rusqlite::{Connection, ErrorCode, params_from_iter, types};

use crate::worker::query_error;

/// Returns the rows affected, or `None` if a statement that targets one row
/// matched another number. Nothing is kept then, nor on error.
pub(crate) fn apply(
    connection: &Connection,
    plan: &[PlannedStatement],
) -> rusqlite::Result<Option<u64>> {
    // A savepoint is a transaction of its own, or part of the open one.
    connection.execute_batch("SAVEPOINT dbee_changes")?;
    let outcome = run(connection, plan).and_then(|affected| {
        if affected.is_some() {
            connection.execute_batch("RELEASE dbee_changes")?;
        }
        Ok(affected)
    });
    if !matches!(outcome, Ok(Some(_))) {
        // Fails when SQLite already rolled everything back, which is fine.
        let _ = connection.execute_batch("ROLLBACK TO dbee_changes; RELEASE dbee_changes");
    }
    outcome
}

/// Inserts every row, keeping none if one fails.
pub(crate) fn import(
    connection: &Connection,
    mut rows: ImportRows,
    stop: &dyn Fn() -> Result<()>,
) -> Result<u64> {
    stop()?;
    connection
        .execute_batch("SAVEPOINT dbee_import")
        .map_err(failure)?;
    let outcome = insert_all(connection, &mut rows, stop).and_then(|count| {
        // A deferred constraint is only checked here.
        connection
            .execute_batch("RELEASE dbee_import")
            .map_err(failure)?;
        Ok(count)
    });
    if outcome.is_err() {
        // Fails when SQLite already rolled everything back, which is fine.
        let _ = connection.execute_batch("ROLLBACK TO dbee_import; RELEASE dbee_import");
    }
    outcome
}

fn insert_all(
    connection: &Connection,
    rows: &mut ImportRows,
    stop: &dyn Fn() -> Result<()>,
) -> Result<u64> {
    let mut statement = connection.prepare(&rows.sql).map_err(failure)?;
    let mut count = 0;
    while let Some((line, values)) = rows.next_row()? {
        stop()?;
        statement
            .execute(params_from_iter(values.iter().map(bind)))
            .map_err(|error| match failure(error) {
                Error::Query { message, .. } => Error::ImportRow { line, message },
                other => other,
            })?;
        count += 1;
    }
    Ok(count)
}

fn failure(error: rusqlite::Error) -> Error {
    if error.sqlite_error_code() == Some(ErrorCode::ReadOnly) {
        Error::ReadOnly
    } else {
        query_error(error)
    }
}

fn run(connection: &Connection, plan: &[PlannedStatement]) -> rusqlite::Result<Option<u64>> {
    let mut total = 0;
    for statement in plan {
        let affected = connection.execute(
            &statement.sql,
            params_from_iter(statement.params.iter().map(bind)),
        )? as u64;
        if statement.targets_one_row && affected != 1 {
            return Ok(None);
        }
        total += affected;
    }
    Ok(Some(total))
}

// Column affinity converts text into numbers where the column expects them.
pub(crate) fn bind(value: &Value) -> types::Value {
    match value {
        Value::Null => types::Value::Null,
        Value::Bool(flag) => types::Value::Integer((*flag).into()),
        Value::Int(number) => types::Value::Integer(*number),
        Value::Float(number) => types::Value::Real(*number),
        Value::Decimal(text)
        | Value::Text(text)
        | Value::Json(text)
        | Value::Temporal(text)
        | Value::Other(text) => types::Value::Text(text.clone()),
        Value::Bytes(bytes) => types::Value::Blob(bytes.clone()),
    }
}
