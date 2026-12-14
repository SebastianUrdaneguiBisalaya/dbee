//! Runs one statement and decodes its result.

use std::path::Path;

use dbee_core::{
    CancellationToken, Column, Error, ExportFile, ExportFormat, PageRequest, PlannedStatement,
    Result, ResultPage, Value,
};
use rusqlite::{
    Batch, Connection, Row, Statement, fallible_iterator::FallibleIterator, params_from_iter,
    types::ValueRef,
};

use crate::changes::bind;

/// Executes `sql`, which must hold a single statement with one value in
/// `params` for each of its parameters.
///
/// Only a statement that does not write reports `has_more`, so paging can never
/// run a write twice.
pub(crate) fn execute(
    connection: &Connection,
    sql: &str,
    params: &[Value],
    page: PageRequest,
) -> rusqlite::Result<ResultPage> {
    let mut statement = single(connection, sql)?;
    // Unbound parameters would silently become NULL.
    if statement.parameter_count() != params.len() {
        return Err(rusqlite::Error::InvalidParameterCount(
            params.len(),
            statement.parameter_count(),
        ));
    }
    for (index, value) in params.iter().enumerate() {
        statement.raw_bind_parameter(index + 1, bind(value))?;
    }
    let columns = columns(&statement);
    let writes = !statement.readonly();
    // `changes()` keeps its old value after DDL; the total tells them apart.
    let before = connection.total_changes();

    let mut result = ResultPage {
        columns,
        ..ResultPage::default()
    };
    if result.columns.is_empty() {
        statement.raw_execute()?;
    } else {
        let width = result.columns.len();
        let limit = page.limit() as usize;
        let mut skip = page.offset();
        let mut rows = statement.raw_query();
        while let Some(row) = rows.next()? {
            if skip > 0 {
                skip -= 1;
            } else if result.rows.len() < limit {
                result.rows.push(decode(row, width)?);
            } else if !writes {
                result.has_more = true;
                break;
            }
            // A write with RETURNING is stepped to the end so it completes.
        }
    }
    if writes {
        result.rows_affected = Some(if connection.total_changes() == before {
            0
        } else {
            connection.changes()
        });
    }
    Ok(result)
}

// Not `prepare`, which compiles what follows the first statement and reports
// its errors, such as a table that the first one has yet to create.
fn single<'a>(connection: &'a Connection, sql: &str) -> rusqlite::Result<Statement<'a>> {
    let mut statements = Batch::new(connection, sql);
    let first = statements.next()?.ok_or(rusqlite::Error::Empty)?;
    // An error here also means that something follows.
    if !matches!(statements.next(), Ok(None)) {
        return Err(rusqlite::Error::MultipleStatement);
    }
    Ok(first)
}

/// Executes a write as [`execute`] does, and undoes it unless it affects
/// `expected` rows.
pub(crate) fn execute_expecting(
    connection: &Connection,
    sql: &str,
    params: &[Value],
    page: PageRequest,
    expected: Option<u64>,
) -> rusqlite::Result<ResultPage> {
    // A savepoint is a transaction of its own, or part of the open one.
    connection.execute_batch("SAVEPOINT dbee_expected")?;
    let outcome = execute(connection, sql, params, page).and_then(|result| {
        let keep = expected.is_some() && result.rows_affected == expected;
        if keep {
            // A deferred constraint is only checked here.
            connection.execute_batch("RELEASE dbee_expected")?;
        }
        Ok((result, keep))
    });
    if let Ok((result, true)) = outcome {
        return Ok(result);
    }
    let undone = connection.execute_batch("ROLLBACK TO dbee_expected; RELEASE dbee_expected");
    // After an error, SQLite may already have rolled everything back.
    let (result, _) = outcome?;
    undone?;
    Ok(result)
}

/// Runs a generated query that asks for one row more than `page` holds.
pub(crate) fn select(
    connection: &Connection,
    plan: &PlannedStatement,
    page: PageRequest,
) -> rusqlite::Result<ResultPage> {
    let mut statement = connection.prepare(&plan.sql)?;
    let mut result = ResultPage {
        columns: columns(&statement),
        ..ResultPage::default()
    };
    let width = result.columns.len();
    let mut rows = statement.query(params_from_iter(plan.params.iter().map(bind)))?;
    while let Some(row) = rows.next()? {
        if result.rows.len() < page.limit() as usize {
            result.rows.push(decode(row, width)?);
        } else {
            result.has_more = true;
        }
    }
    Ok(result)
}

/// Streams every row of a statement that only reads into a file. The inner
/// result holds the failures that are not SQLite's.
pub(crate) fn export(
    connection: &Connection,
    plan: &PlannedStatement,
    format: ExportFormat,
    path: &Path,
    cancellation: &CancellationToken,
) -> rusqlite::Result<Result<u64>> {
    let mut statement = connection.prepare(&plan.sql)?;
    // Unbound parameters would silently become NULL.
    if statement.parameter_count() != plan.params.len() {
        return Err(rusqlite::Error::InvalidParameterCount(
            plan.params.len(),
            statement.parameter_count(),
        ));
    }
    let columns = columns(&statement);
    if !statement.readonly() || columns.is_empty() {
        return Ok(Err(Error::InvalidInput {
            message: "only queries can be exported".into(),
        }));
    }
    let mut file = match ExportFile::create(path, format, &columns) {
        Ok(file) => file,
        Err(error) => return Ok(Err(error)),
    };
    let mut rows = statement.query(params_from_iter(plan.params.iter().map(bind)))?;
    while let Some(row) = rows.next()? {
        if let Err(error) = file.row(&decode(row, columns.len())?) {
            return Ok(Err(error));
        }
    }
    // The caller already gave up, so the destination must not change.
    if cancellation.is_cancelled() {
        return Ok(Err(Error::Cancelled));
    }
    Ok(file.finish())
}

fn columns(statement: &Statement<'_>) -> Vec<Column> {
    statement
        .columns()
        .map(|column| Column {
            name: column.name().to_owned(),
            // Expressions have no declared type.
            type_name: column.decl_type().unwrap_or_default().to_owned(),
        })
        .collect()
}

fn decode(row: &Row<'_>, width: usize) -> rusqlite::Result<Vec<Value>> {
    (0..width)
        .map(|index| {
            Ok(match row.get_ref(index)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(number) => Value::Int(number),
                ValueRef::Real(number) => Value::Float(number),
                // SQLite does not enforce UTF-8: keep the bytes rather than alter them.
                ValueRef::Text(text) => match std::str::from_utf8(text) {
                    Ok(text) => Value::Text(text.to_owned()),
                    Err(_) => Value::Bytes(text.to_vec()),
                },
                ValueRef::Blob(bytes) => Value::Bytes(bytes.to_vec()),
            })
        })
        .collect()
}
