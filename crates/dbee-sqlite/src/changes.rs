//! Applies planned row changes atomically.

use dbee_core::{PlannedStatement, Value};
use rusqlite::{Connection, params_from_iter, types};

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
