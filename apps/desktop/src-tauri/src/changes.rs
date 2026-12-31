//! Commands about the changes that a model proposes. Only these run one, for
//! the statement that the user saw, and a model cannot call them.

use std::{collections::BTreeMap, time::Instant};

use dbee_core::{ChangeState, Error, ExecutionContext, PageRequest, Result};
use dbee_storage::ChangeId;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::{
    commands::with_store,
    session::{Session, record},
    sql::execute_confirmed,
    state::AppState,
};

/// A change as the user saw it, with the values of its parameters. They are
/// never saved nor sent to a provider.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Approval {
    /// The answer that proposed it.
    answer: i64,
    /// Its position among the changes of the answer.
    number: u32,
    /// The statement that the user saw.
    sql: String,
    /// The value of each named parameter.
    parameters: BTreeMap<String, String>,
}

/// How an attempt to apply a change ended.
#[derive(Debug, PartialEq, Serialize, TS)]
pub(crate) struct Applied {
    /// Where the change stands now.
    state: ChangeState,
    /// Rows it affected, if the database tells.
    rows: Option<u64>,
    /// Why it was not applied, or why that is not known.
    error: Option<Error>,
}

impl Approval {
    fn id(&self, session: &Session) -> ChangeId {
        ChangeId {
            connection: session.connection.clone(),
            answer: self.answer,
            number: self.number,
            approved: self.sql.clone(),
        }
    }
}

/// How many rows a change would affect, or `None` if that is not known. It runs
/// and is undone, so only the user asks for it.
#[tauri::command]
pub(crate) async fn count_change(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    approval: Approval,
) -> Result<Option<u64>> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    count(&state, &session, &approval, &running.context).await
}

/// Applies a change that the user approved, in a session of its own. One whose
/// rows can be counted needs `expected_rows`, and is undone if it affects
/// another number.
#[tauri::command]
pub(crate) async fn apply_change(
    state: State<'_, AppState>,
    operation: String,
    session: String,
    approval: Approval,
    expected_rows: Option<u64>,
) -> Result<Applied> {
    let session = state.session(&session)?;
    let running = state.begin(&operation, session.settings.query_context());
    apply(&state, &session, &approval, expected_rows, &running.context).await
}

/// Rejects a change, which cannot run afterwards.
#[tauri::command]
pub(crate) async fn reject_change(
    state: State<'_, AppState>,
    session: String,
    approval: Approval,
) -> Result<()> {
    let session = state.session(&session)?;
    let id = approval.id(&session);
    with_store(&state, move |store| store.reject_change(&id)).await
}

async fn count(
    state: &AppState,
    session: &Session,
    approval: &Approval,
    context: &ExecutionContext,
) -> Result<Option<u64>> {
    if session.settings.read_only {
        return Err(Error::ReadOnly);
    }
    if !session
        .database
        .sql()?
        .dialect()
        .counts_changes(&approval.sql)
    {
        return Err(Error::InvalidInput {
            message: "the rows of this change cannot be counted".into(),
        });
    }
    let id = approval.id(session);
    with_store(state, move |store| store.check_change(&id)).await?;
    let database = session
        .open_another(state, false, &opening(context))
        .await?;
    let outcome = execute_confirmed(
        database.sql()?,
        &approval.sql,
        &approval.parameters,
        PageRequest::default(),
        false,
        None,
        context,
    )
    .await;
    // What it did was already undone.
    let _ = opening(context).run(database.driver().close()).await;
    match outcome {
        Err(Error::Unconfirmed { rows, .. }) => Ok(rows),
        // Without a confirmation it never gets this far.
        Ok(_) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn apply(
    state: &AppState,
    session: &Session,
    approval: &Approval,
    expected: Option<u64>,
    context: &ExecutionContext,
) -> Result<Applied> {
    if session.settings.read_only {
        return Err(Error::ReadOnly);
    }
    let dialect = session.database.sql()?.dialect();
    // A missing value is told before anything starts.
    dialect.bind_parameters(&approval.sql, &approval.parameters)?;
    let counted = dialect.counts_changes(&approval.sql);
    if counted && expected.is_none() {
        // The number has to be shown first, unless the database cannot tell it.
        let rows = count(state, session, approval, context).await?;
        if let (Some(_), Some(reason)) = (rows, dialect.destructive(&approval.sql)) {
            return Ok(Applied {
                state: ChangeState::Pending,
                rows: None,
                error: Some(Error::Unconfirmed { reason, rows }),
            });
        }
    }
    let id = approval.id(session);
    let started = id.clone();
    with_store(state, move |store| store.start_change(&started)).await?;

    let clock = Instant::now();
    let opened = session.open_another(state, false, &opening(context)).await;
    let (ended, rows, error) = match opened {
        // Nothing ran.
        Err(error) => (ChangeState::Pending, None, Some(error)),
        Ok(database) => {
            let outcome = match database.sql() {
                Ok(driver) => {
                    execute_confirmed(
                        driver,
                        &approval.sql,
                        &approval.parameters,
                        PageRequest::default(),
                        true,
                        expected,
                        context,
                    )
                    .await
                }
                Err(error) => Err(error),
            };
            let _ = opening(context).run(database.driver().close()).await;
            match outcome {
                Ok(page) => (ChangeState::Applied, page.rows_affected, None),
                Err(error) => {
                    let undone = counted && expected.is_some();
                    (state_after(&error, undone), None, Some(error))
                }
            }
        }
    };
    // What is not known stays as started. If this cannot be saved it does too,
    // so it never runs twice.
    if ended != ChangeState::Started {
        let _ = with_store(state, move |store| store.end_change(&id, ended, rows)).await;
    }
    if ended != ChangeState::Pending {
        let succeeded = ended == ChangeState::Applied;
        record(state, session, approval.sql.clone(), clock, succeeded).await;
    }
    Ok(Applied {
        state: ended,
        rows,
        error,
    })
}

// Where a change stands after `error`. `undone` tells that anything that did
// not end with the expected rows was rolled back.
fn state_after(error: &Error, undone: bool) -> ChangeState {
    match error {
        Error::Unconfirmed { .. } => ChangeState::Pending,
        Error::Cancelled | Error::Timeout if undone => ChangeState::Pending,
        Error::Query { .. }
        | Error::InvalidInput { .. }
        | Error::ReadOnly
        | Error::MultipleStatements => ChangeState::Failed,
        // The database could have applied it before the answer was lost.
        _ => ChangeState::Started,
    }
}

// Opening and closing a session take little, whatever the statement may take.
fn opening(context: &ExecutionContext) -> ExecutionContext {
    ExecutionContext {
        cancellation: context.cancellation.clone(),
        ..ExecutionContext::default()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use dbee_core::{
        AiProvider, ChangeState, ConnectionParams, Destructive, Error, ExecutionContext,
        MetadataCache, PageRequest, SqlDialect, Usage, Value,
    };
    use dbee_storage::{AiChoice, AnswerPart, Change, ConnectionDraft, ConnectionId, NewQuestion};

    use super::{Applied, Approval, apply, count, state_after};
    use crate::{
        connect::{self, Secrets},
        session::{Reader, Session},
        state::AppState,
    };

    struct File(PathBuf);

    impl Drop for File {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    async fn open(name: &str, read_only: bool) -> (File, AppState, Session) {
        let name = format!("dbee-change-{name}-{}.db", std::process::id());
        let file = File(std::env::temp_dir().join(name));
        if !read_only {
            std::fs::File::create(&file.0).unwrap();
        }
        let path = file.0.clone();
        let settings = ConnectionDraft {
            name: "file".into(),
            color: None,
            environment: None,
            read_only,
            params: ConnectionParams::Sqlite { path: path.clone() },
            ssh: None,
            query_timeout_seconds: None,
        };
        let context = ExecutionContext::default();
        let secrets = Secrets::default();
        let database = connect::open(&settings, None, read_only, &secrets, &path, None, &context)
            .await
            .unwrap();
        let session = Session {
            connection: ConnectionId("1".into()),
            settings,
            database,
            metadata: MetadataCache::default(),
            reader: Reader::default(),
        };
        (file, AppState::for_tests().unwrap(), session)
    }

    // Saves an answer that proposes `statements`.
    fn propose(state: &AppState, statements: &[&str]) -> Vec<Approval> {
        let choice = AiChoice {
            provider: AiProvider::Groq,
            model: "m".into(),
        };
        let (_, answer) = state
            .store
            .begin_answer(NewQuestion {
                connection: &ConnectionId("1".into()),
                conversation: None,
                text: Some("Do it"),
                choice: &choice,
                analysis: false,
            })
            .unwrap();
        let (parts, approvals): (Vec<_>, Vec<_>) = (0..)
            .zip(statements)
            .map(|(number, sql)| {
                let change = Change {
                    number,
                    proposal: SqlDialect::Sqlite.propose(sql).unwrap(),
                    state: ChangeState::Pending,
                    rows: None,
                };
                let approval = Approval {
                    answer,
                    number,
                    sql: (*sql).into(),
                    parameters: Default::default(),
                };
                (AnswerPart::Change { change }, approval)
            })
            .unzip();
        state
            .store
            .save_answer(answer, &parts, None, Usage::NONE)
            .unwrap();
        approvals
    }

    async fn run(session: &Session, sql: &str) -> Vec<Vec<Value>> {
        let driver = session.database.sql().unwrap();
        let context = ExecutionContext::default();
        let page = PageRequest::default();
        driver.execute(sql, &[], page, &context).await.unwrap().rows
    }

    fn applied(rows: u64) -> Applied {
        Applied {
            state: ChangeState::Applied,
            rows: Some(rows),
            error: None,
        }
    }

    #[tokio::test]
    async fn only_what_the_user_approved_is_applied_and_once() {
        let (_file, state, session) = open("once", false).await;
        let context = ExecutionContext::default();
        run(&session, "CREATE TABLE t (a UNIQUE)").await;
        run(&session, "INSERT INTO t VALUES (1), (2)").await;
        let changes = propose(
            &state,
            &[
                "DELETE FROM t WHERE a > 1",
                "INSERT INTO t VALUES (:a)",
                "DROP TABLE t",
            ],
        );
        let [delete, insert, drop] = &changes[..] else {
            panic!("they are three");
        };
        let total = "SELECT count(*) FROM t";

        assert_eq!(count(&state, &session, delete, &context).await, Ok(Some(1)));
        assert_eq!(run(&session, total).await, [[Value::Int(2)]]);
        assert!(count(&state, &session, drop, &context).await.is_err());

        // Another row matches by the time the user approves.
        run(&session, "INSERT INTO t VALUES (3)").await;
        let asks = Applied {
            state: ChangeState::Pending,
            rows: None,
            error: Some(Error::Unconfirmed {
                reason: Destructive::Delete,
                rows: Some(2),
            }),
        };
        for expected in [Some(1), None] {
            let outcome = apply(&state, &session, delete, expected, &context).await;
            assert_eq!(outcome.as_ref(), Ok(&asks));
            assert_eq!(run(&session, total).await, [[Value::Int(3)]]);
        }
        let other = Approval {
            sql: "DELETE FROM t".into(),
            ..delete.clone()
        };
        assert!(
            apply(&state, &session, &other, Some(3), &context)
                .await
                .is_err()
        );

        // Two clicks at once: only one of them runs it.
        let (one, two) = tokio::join!(
            apply(&state, &session, delete, Some(2), &context),
            apply(&state, &session, delete, Some(2), &context),
        );
        let ran = [&one, &two].map(|outcome| outcome.as_ref().is_ok_and(|a| *a == applied(2)));
        assert_ne!(ran[0], ran[1], "{one:?} {two:?}");
        assert_eq!(run(&session, total).await, [[Value::Int(1)]]);

        assert!(
            apply(&state, &session, insert, None, &context)
                .await
                .is_err()
        );
        let fill = |value: &str| Approval {
            parameters: [("a".to_owned(), value.to_owned())].into(),
            ..insert.clone()
        };
        run(&session, "INSERT INTO t VALUES ('secret')").await;
        let failed = apply(&state, &session, &fill("secret"), None, &context).await;
        assert_eq!(failed.unwrap().state, ChangeState::Failed);
        let retried = apply(&state, &session, &fill("new"), None, &context).await;
        assert_eq!(retried, Ok(applied(1)));

        state.store.reject_change(&drop.id(&session)).unwrap();
        assert!(apply(&state, &session, drop, None, &context).await.is_err());
        assert_eq!(run(&session, total).await, [[Value::Int(3)]]);

        let history = state
            .store
            .history(&session.connection, PageRequest::default())
            .unwrap();
        let history: Vec<_> = history
            .iter()
            .map(|entry| (&*entry.statement, entry.succeeded))
            .collect();
        assert_eq!(
            history,
            [
                ("INSERT INTO t VALUES (:a)", true),
                ("INSERT INTO t VALUES (:a)", false),
                ("DELETE FROM t WHERE a > 1", true),
            ]
        );
    }

    #[tokio::test]
    async fn a_change_does_not_join_the_transaction_of_a_tab() {
        let (_file, state, session) = open("apart", false).await;
        let context = ExecutionContext::default();
        run(&session, "CREATE TABLE t (a)").await;
        let changes = propose(&state, &["INSERT INTO t VALUES (1)"]);
        run(&session, "BEGIN").await;
        let outcome = apply(&state, &session, &changes[0], None, &context).await;
        assert_eq!(outcome, Ok(applied(1)));
        run(&session, "ROLLBACK").await;
        let total = run(&session, "SELECT count(*) FROM t").await;
        assert_eq!(total, [[Value::Int(1)]]);
    }

    #[tokio::test]
    async fn a_read_only_connection_takes_no_change() {
        let (_file, state, session) = open("locked", false).await;
        run(&session, "CREATE TABLE t (a)").await;
        let changes = propose(&state, &["DELETE FROM t WHERE a = 1"]);
        let (_, _, locked) = open("locked", true).await;
        let context = ExecutionContext::default();
        let counted = count(&state, &locked, &changes[0], &context).await;
        assert_eq!(counted, Err(Error::ReadOnly));
        let outcome = apply(&state, &locked, &changes[0], Some(0), &context).await;
        assert_eq!(outcome, Err(Error::ReadOnly));
    }

    #[test]
    fn what_may_have_been_applied_cannot_run_again() {
        let lost = Error::Connection {
            message: "reset".into(),
        };
        for (error, undone, state) in [
            (&lost, true, ChangeState::Started),
            (&Error::Timeout, false, ChangeState::Started),
            (&Error::Cancelled, false, ChangeState::Started),
            (&Error::Timeout, true, ChangeState::Pending),
            (&Error::ReadOnly, false, ChangeState::Failed),
        ] {
            assert_eq!(state_after(error, undone), state, "{error}");
        }
    }
}
