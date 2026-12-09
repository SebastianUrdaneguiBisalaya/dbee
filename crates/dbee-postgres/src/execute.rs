//! Runs one statement and reads one page of its result.
//!
//! Every statement runs to completion. Reads go through a server-side cursor
//! that is moved to the end, so only one page crosses the network while any
//! function with side effects still runs for every row. Large results are
//! therefore as slow as the server takes to compute them.

use std::pin::pin;

use dbee_core::{
    Column, PageRequest, PlannedStatement, ResultPage, SqlDialect, TransactionState, Value,
};
use futures_util::StreamExt;
use tokio_postgres::{Client, Error, SimpleQueryMessage, Statement, error::SqlState, types::Type};

use crate::{changes, value};

const CURSOR: &str = "dbee_page";

/// Whether `sql` looks like a read that a cursor can serve.
pub(crate) fn may_use_cursor(sql: &str) -> bool {
    matches!(
        SqlDialect::Postgres.first_keyword(sql).as_str(),
        "select" | "values" | "table" | "with"
    )
}

/// The transaction that holds a cursor.
#[derive(Clone, Copy)]
pub(crate) enum Scope {
    /// Opened here, so it is ended here.
    Transaction,
    /// A savepoint inside the user's transaction, which must stay open.
    Savepoint,
}

pub(crate) async fn transaction_state(client: &Client) -> Result<TransactionState, Error> {
    // Both timestamps match unless an earlier statement opened a transaction.
    let answer = client
        .simple_query("SELECT transaction_timestamp() <> statement_timestamp()")
        .await;
    match answer {
        Ok(messages) if is_true(&messages) => Ok(TransactionState::Active),
        Ok(_) => Ok(TransactionState::Idle),
        Err(error) if error.code() == Some(&SqlState::IN_FAILED_SQL_TRANSACTION) => {
            Ok(TransactionState::Failed)
        }
        Err(error) => Err(error),
    }
}

pub(crate) async fn begin(client: &Client) -> Result<Scope, Error> {
    // In a failed transaction the savepoint reports the server's own error.
    let (command, scope) = if transaction_state(client).await? == TransactionState::Idle {
        ("BEGIN", Scope::Transaction)
    } else {
        ("SAVEPOINT dbee_page", Scope::Savepoint)
    };
    client.batch_execute(command).await?;
    Ok(scope)
}

pub(crate) async fn end(client: &Client, scope: Scope, succeeded: bool) -> Result<(), Error> {
    let command = match (scope, succeeded) {
        (Scope::Transaction, true) => "COMMIT",
        (Scope::Transaction, false) => "ROLLBACK",
        (Scope::Savepoint, true) => "CLOSE dbee_page; RELEASE SAVEPOINT dbee_page",
        (Scope::Savepoint, false) => "ROLLBACK TO SAVEPOINT dbee_page; RELEASE SAVEPOINT dbee_page",
    };
    client.batch_execute(command).await
}

// Makes the open transaction read-only for good: after its first query the
// server refuses to switch it back.
pub(crate) async fn lock_read_only(client: &Client) -> Result<(), Error> {
    client
        .batch_execute("SET TRANSACTION READ ONLY; SELECT 1")
        .await
}

// A transaction gets an ID when it first writes. In a user's transaction that
// had already written, a later write cannot be told apart.
async fn has_written(client: &Client) -> Result<bool, Error> {
    let messages = client
        .simple_query("SELECT txid_current_if_assigned() IS NOT NULL")
        .await?;
    Ok(is_true(&messages))
}

fn is_true(messages: &[SimpleQueryMessage]) -> bool {
    messages
        .iter()
        .any(|message| matches!(message, SimpleQueryMessage::Row(row) if row.get(0) == Some("t")))
}

/// Reads a page through a cursor and runs the statement to its end. `None` means the server cannot make a cursor
/// for this statement, such as a `WITH` that writes; nothing has run then.
///
/// `sql` must already have been prepared, which proves it is one statement,
/// and `params` hold a value for each of its placeholders.
pub(crate) async fn fetch(
    client: &Client,
    sql: &str,
    params: &[Value],
    statement: &Statement,
    page: PageRequest,
) -> Result<Option<ResultPage>, Error> {
    let wrote_before = has_written(client).await?;
    let declare = format!("DECLARE {CURSOR} NO SCROLL CURSOR FOR {sql}");
    let declared = if params.is_empty() {
        client.batch_execute(&declare).await
    } else {
        changes::execute_text(client, &declare, params)
            .await
            .map(|_| ())
    };
    if let Err(error) = declared {
        return match error.code() {
            Some(code) if *code != SqlState::QUERY_CANCELED => Ok(None),
            _ => Err(error),
        };
    }
    if page.offset() > 0 {
        // MOVE takes a signed 64-bit count.
        let offset = page.offset().min(i64::MAX as u64);
        client
            .batch_execute(&format!("MOVE FORWARD {offset} IN {CURSOR}"))
            .await?;
    }
    // One extra row tells whether another page exists.
    let wanted = u64::from(page.limit()) + 1;
    let (mut result, _) = read(
        client,
        &format!("FETCH FORWARD {wanted} FROM {CURSOR}"),
        statement,
        page.limit(),
    )
    .await?;
    // Computes the remaining rows on the server without sending them.
    client
        .batch_execute(&format!("MOVE FORWARD ALL IN {CURSOR}"))
        .await?;
    // Another page would run the statement again, so a write gets none.
    let wrote = !wrote_before && has_written(client).await?;
    result.has_more = !wrote && result.rows.len() > page.limit() as usize;
    result.rows.truncate(page.limit() as usize);
    Ok(Some(result))
}

/// Rows of an export held in memory at once.
const BATCH: u32 = 1_000;

/// Opens the cursor an export reads from.
pub(crate) async fn declare(client: &Client, plan: &PlannedStatement) -> Result<(), Error> {
    let declare = format!("DECLARE {CURSOR} NO SCROLL CURSOR FOR {}", plan.sql);
    changes::execute_text(client, &declare, &plan.params).await?;
    Ok(())
}

/// The next rows of the cursor, and whether there may be more.
pub(crate) async fn next_batch(
    client: &Client,
    statement: &Statement,
) -> Result<(Vec<Vec<Value>>, bool), Error> {
    let fetch = format!("FETCH FORWARD {BATCH} FROM {CURSOR}");
    let (result, _) = read(client, &fetch, statement, BATCH).await?;
    let more = result.rows.len() == BATCH as usize;
    Ok((result.rows, more))
}

pub(crate) fn columns(statement: &Statement) -> Vec<Column> {
    statement
        .columns()
        .iter()
        .map(|column| Column {
            name: column.name().to_owned(),
            type_name: value::type_name(column.type_()),
        })
        .collect()
}

/// Reads a generated query that asks for one row more than `page` holds. A
/// cursor lets its parameters be bound while the rows still arrive as text.
pub(crate) async fn select(
    client: &Client,
    plan: &PlannedStatement,
    statement: &Statement,
    page: PageRequest,
) -> Result<ResultPage, Error> {
    let declare = format!("DECLARE {CURSOR} NO SCROLL CURSOR FOR {}", plan.sql);
    changes::execute_text(client, &declare, &plan.params).await?;
    let fetch = format!("FETCH ALL FROM {CURSOR}");
    let (mut result, _) = read(client, &fetch, statement, page.limit()).await?;
    result.has_more = result.rows.len() > page.limit() as usize;
    result.rows.truncate(page.limit() as usize);
    Ok(result)
}

/// Runs `sql` as it is. Keeps the first rows and never reports more pages,
/// because asking for them would run the statement again.
pub(crate) async fn run(
    client: &Client,
    sql: &str,
    statement: &Statement,
    page: PageRequest,
) -> Result<ResultPage, Error> {
    let (mut result, affected) = read(client, sql, statement, page.limit() - 1).await?;
    result.rows.truncate(page.limit() as usize);
    let writes = result.columns.is_empty()
        || matches!(
            SqlDialect::Postgres.first_keyword(sql).as_str(),
            "insert" | "update" | "delete" | "merge" | "with"
        );
    result.rows_affected = writes.then_some(affected);
    Ok(result)
}

/// Runs `sql` with `params`, for a statement a cursor cannot serve and that
/// returns no rows: rows of a statement with parameters would arrive in the
/// binary format, which is not decoded.
pub(crate) async fn run_with(
    client: &Client,
    sql: &str,
    params: &[Value],
) -> Result<ResultPage, Error> {
    let affected = changes::execute_text(client, sql, params).await?;
    Ok(ResultPage {
        rows_affected: Some(affected),
        ..ResultPage::default()
    })
}

// Reads every message, keeping at most `limit + 1` rows.
async fn read(
    client: &Client,
    sql: &str,
    statement: &Statement,
    limit: u32,
) -> Result<(ResultPage, u64), Error> {
    let types: Vec<&Type> = statement.columns().iter().map(|c| c.type_()).collect();
    let mut result = ResultPage {
        columns: columns(statement),
        ..ResultPage::default()
    };
    let mut affected = 0;
    let mut messages = pin!(client.simple_query_raw(sql).await?);
    while let Some(message) = messages.next().await {
        match message? {
            SimpleQueryMessage::Row(row) if result.rows.len() <= limit as usize => {
                let values = types
                    .iter()
                    .enumerate()
                    .map(|(index, kind)| Ok(value::decode(kind, row.try_get(index)?)))
                    .collect::<Result<Vec<Value>, Error>>()?;
                result.rows.push(values);
            }
            SimpleQueryMessage::CommandComplete(count) => affected = count,
            _ => {}
        }
    }
    Ok((result, affected))
}
