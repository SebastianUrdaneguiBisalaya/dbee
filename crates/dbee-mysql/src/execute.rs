//! Runs statements and reads their results.
//!
//! The client has no server-side cursors, so every row crosses the network and
//! only the requested page is kept.

use dbee_core::{
    CancellationToken, Error, ImportRows, PageRequest, PlannedStatement, Result, ResultPage,
    SqlDialect, TransactionState, Value,
};
use mysql_async::{
    Conn, Params, QueryResult,
    consts::StatusFlags,
    prelude::{Protocol, Queryable},
};

use crate::{error::query_error, value};

// `ER_UNSUPPORTED_PS`: statements such as `BEGIN` or `USE`.
const NOT_PREPARABLE: u16 = 1295;

const SAVEPOINT: &str = "dbee_page";

/// What `run` does with the rows of a statement.
#[derive(Clone, Copy)]
pub(crate) struct Window {
    offset: u64,
    limit: u32,
    // Whether asking for the next page is safe, as it runs the statement again.
    pub(crate) pageable: bool,
}

impl Window {
    pub(crate) fn of(page: PageRequest, sql: &str) -> Self {
        Self {
            offset: page.offset(),
            limit: page.limit(),
            pageable: matches!(
                SqlDialect::Mysql.first_keyword(sql).as_str(),
                "select" | "with" | "table" | "values" | "show"
            ),
        }
    }

    // For a generated query, which already skips rows and asks for one more.
    pub(crate) fn planned(page: PageRequest) -> Self {
        Self {
            offset: 0,
            limit: page.limit(),
            pageable: true,
        }
    }

    // For a statement that cannot be shown to be free of writes.
    pub(crate) fn single_page(self) -> Self {
        Self {
            pageable: false,
            ..self
        }
    }
}

fn params(values: &[Value]) -> Params {
    if values.is_empty() {
        Params::Empty
    } else {
        Params::Positional(values.iter().map(value::parameter).collect())
    }
}

/// Runs one statement and reads one page of its result.
pub(crate) async fn run(
    conn: &mut Conn,
    sql: &str,
    values: &[Value],
    window: Window,
) -> Result<ResultPage> {
    // Preparing also rejects several statements at once.
    let statement = match conn.prep(sql).await {
        Ok(statement) => statement,
        Err(mysql_async::Error::Server(error))
            if error.code == NOT_PREPARABLE && values.is_empty() =>
        {
            let result = conn.query_iter(sql).await.map_err(query_error)?;
            return page(result, window).await;
        }
        Err(error) => return Err(query_error(error)),
    };
    if usize::from(statement.num_params()) != values.len() {
        return Err(Error::InvalidInput {
            message: "the statement's parameters do not match their values".into(),
        });
    }
    let result = conn
        .exec_iter(statement, params(values))
        .await
        .map_err(query_error)?;
    page(result, window).await
}

async fn page<P: Protocol>(
    mut result: QueryResult<'_, '_, P>,
    window: Window,
) -> Result<ResultPage> {
    let fields = result.columns();
    let fields = fields.as_deref().unwrap_or_default();
    let mut page = ResultPage {
        columns: fields.iter().map(value::column).collect(),
        ..ResultPage::default()
    };
    if fields.is_empty() {
        page.rows_affected = Some(result.affected_rows());
    } else {
        let mut skip = window.offset;
        let kept = window.limit as usize + 1;
        while let Some(row) = result.next().await.map_err(query_error)? {
            if skip > 0 {
                skip -= 1;
            } else if page.rows.len() < kept {
                let values = fields
                    .iter()
                    .zip(row.unwrap())
                    .map(|(field, raw)| value::decode(field, raw))
                    .collect();
                page.rows.push(values);
            }
        }
        page.has_more = window.pageable && page.rows.len() > window.limit as usize;
        page.rows.truncate(window.limit as usize);
    }
    // A procedure can return more results, which are not shown.
    result.drop_result().await.map_err(query_error)?;
    Ok(page)
}

/// Sends a statement of dbee itself.
pub(crate) async fn command(conn: &mut Conn, sql: &str) -> Result<()> {
    conn.query_drop(sql).await.map_err(query_error)
}

// The answer of a ping carries the status of the session.
async fn status(conn: &mut Conn) -> Result<StatusFlags> {
    conn.ping().await.map_err(query_error)?;
    Ok(conn
        .last_ok_packet()
        .map_or_else(StatusFlags::empty, |ok| ok.status_flags()))
}

/// Whether a transaction can be opened around a statement without touching one
/// of the user's, which without autocommit any statement starts.
pub(crate) async fn can_wrap(conn: &mut Conn) -> Result<bool> {
    let status = status(conn).await?;
    Ok(status.contains(StatusFlags::SERVER_STATUS_AUTOCOMMIT)
        && !status.contains(StatusFlags::SERVER_STATUS_IN_TRANS))
}

pub(crate) async fn transaction_state(conn: &mut Conn) -> Result<TransactionState> {
    // A failed statement never leaves a transaction unusable in MySQL.
    let open = status(conn)
        .await?
        .contains(StatusFlags::SERVER_STATUS_IN_TRANS);
    Ok(if open {
        TransactionState::Active
    } else {
        TransactionState::Idle
    })
}

/// How a group of statements is made atomic.
#[derive(Clone, Copy)]
pub(crate) enum Scope {
    /// Opened here, so it is ended here.
    Transaction,
    /// A savepoint inside the user's transaction, which must stay open.
    Savepoint,
}

pub(crate) async fn begin(conn: &mut Conn, read_only: bool) -> Result<Scope> {
    if transaction_state(conn).await? == TransactionState::Idle {
        let start = if read_only {
            "START TRANSACTION READ ONLY"
        } else {
            "START TRANSACTION"
        };
        command(conn, start).await?;
        Ok(Scope::Transaction)
    } else {
        command(conn, &format!("SAVEPOINT {SAVEPOINT}")).await?;
        Ok(Scope::Savepoint)
    }
}

pub(crate) async fn end(conn: &mut Conn, scope: Scope, succeeded: bool) -> Result<()> {
    match scope {
        Scope::Transaction => command(conn, if succeeded { "COMMIT" } else { "ROLLBACK" }).await,
        Scope::Savepoint => {
            if !succeeded {
                command(conn, &format!("ROLLBACK TO SAVEPOINT {SAVEPOINT}")).await?;
            }
            command(conn, &format!("RELEASE SAVEPOINT {SAVEPOINT}")).await
        }
    }
}

/// Applies planned changes. `None` if a statement that targets one row matched
/// another number; the caller rolls back then.
pub(crate) async fn apply(conn: &mut Conn, plan: &[PlannedStatement]) -> Result<Option<u64>> {
    let mut total = 0;
    for planned in plan {
        conn.exec_drop(planned.sql.as_str(), params(&planned.params))
            .await
            .map_err(query_error)?;
        let affected = conn.affected_rows();
        if planned.targets_one_row && affected != 1 {
            return Ok(None);
        }
        total += affected;
    }
    Ok(Some(total))
}

/// Inserts every row inside the open transaction, until `stop` is triggered.
pub(crate) async fn insert_all(
    conn: &mut Conn,
    mut rows: ImportRows,
    stop: &CancellationToken,
) -> Result<u64> {
    let statement = conn.prep(rows.sql.as_str()).await.map_err(query_error)?;
    let mut count = 0;
    loop {
        if stop.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let (row, reader) = blocking(move || Ok((rows.next_row()?, rows))).await?;
        rows = reader;
        let Some((line, values)) = row else {
            return Ok(count);
        };
        conn.exec_drop(&statement, params(&values))
            .await
            .map_err(|error| match query_error(error) {
                Error::Query { message, .. } => Error::ImportRow { line, message },
                other => other,
            })?;
        count += conn.affected_rows();
    }
}

// Keeps file access off the async threads.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Storage {
            message: error.to_string(),
        })?
}
