//! Runs queries that the user did not write, such as those of a model, without
//! asking first.
//!
//! Two checks have to agree: the text must be known to only read, and the
//! session must be one in which the database itself rejects writes.

use std::path::Path;

use crate::{
    Error, ExecutionContext, ExportFormat, ExportSource, PageRequest, Result, ResultPage,
    SqlDialect, SqlDriver,
    statement::{Token, tokens},
};

// Change rows, or create a table or file with the result of a query.
const WRITES: &[&str] = &["insert", "update", "delete", "merge", "replace", "into"];

// What `EXPLAIN` can also run.
const EXPLAINED_WRITES: &[&str] = &["create", "alter", "refresh", "execute", "declare", "call"];

// PostgreSQL functions that act outside the transaction, so a read-only one
// does not stop them.
const POSTGRES_ACTIONS: &[&str] = &[
    "dblink",
    "lo_export",
    "lo_import",
    "pg_cancel_backend",
    "pg_create_restore_point",
    "pg_logical_emit_message",
    "pg_notify",
    "pg_promote",
    "pg_reload_conf",
    "pg_rotate_logfile",
    "pg_switch_wal",
    "pg_terminate_backend",
    "set_config",
];
const POSTGRES_ACTION_PREFIXES: &[&str] = &[
    "dblink_",
    "pg_advisory_",
    "pg_try_advisory_",
    "pg_replication_",
    "pg_stat_reset",
];

impl SqlDialect {
    /// Whether `sql` is a single statement known to only read. Anything else,
    /// also what is not recognized, needs the approval of the user.
    ///
    /// A name that reads like a write, such as a column called `update`, counts
    /// as one: it only costs a question. What a function of the user does is
    /// not seen, so this never replaces a read-only session.
    pub fn only_reads(self, sql: &str) -> bool {
        if self.statements(sql).len() != 1 {
            return false;
        }
        let tokens = tokens(self, sql);
        let Some(first) = tokens.iter().find_map(word) else {
            return false;
        };
        let explains = match (first, self) {
            // Names what it shows, such as `SHOW CREATE TABLE`.
            ("show", Self::Postgres | Self::Mysql) => return true,
            ("select" | "values" | "with", _) => false,
            ("table", Self::Postgres | Self::Mysql) => false,
            ("explain", _) | ("describe" | "desc", Self::Mysql) => true,
            _ => return false,
        };
        !tokens.iter().enumerate().any(|(index, token)| {
            word(token).is_some_and(|word| {
                // Also functions, which are always followed by a parenthesis.
                let calls = matches!(word, "insert" | "replace")
                    && tokens.get(index + 1) == Some(&Token::Open);
                (WRITES.contains(&word) && !calls)
                    || (explains && EXPLAINED_WRITES.contains(&word))
                    || (self == Self::Postgres && acts_outside(word))
            })
        })
    }
}

fn word(token: &Token) -> Option<&str> {
    match token {
        Token::Word(word) => Some(word),
        _ => None,
    }
}

fn acts_outside(word: &str) -> bool {
    POSTGRES_ACTIONS.contains(&word)
        || POSTGRES_ACTION_PREFIXES
            .iter()
            .any(|prefix| word.starts_with(prefix))
}

/// Runs `sql` in the read-only session of `driver` if it only reads.
///
/// The session does not see what another one has not committed yet.
///
/// # Errors
///
/// Returns [`Error::MultipleStatements`] for more than one statement,
/// [`Error::ReadOnly`] for one that needs the approval of the user, and
/// [`Error::InvalidInput`] if the session can write. Nothing has run then. See
/// also [`SqlDriver::execute`].
pub async fn run_read(
    driver: &dyn SqlDriver,
    sql: &str,
    page: PageRequest,
    context: &ExecutionContext,
) -> Result<ResultPage> {
    check(driver, sql)?;
    driver.execute(sql, &[], page, context).await
}

/// Writes every row of `sql` to the file at `path` as [`run_read`] would read
/// them, and returns how many.
///
/// # Errors
///
/// Those of [`run_read`], before anything runs, and of [`SqlDriver::export`].
pub async fn export_read(
    driver: &dyn SqlDriver,
    sql: &str,
    format: ExportFormat,
    path: &Path,
    context: &ExecutionContext,
) -> Result<u64> {
    check(driver, sql)?;
    let source = ExportSource::Query { sql: sql.into() };
    driver.export(&source, format, path, context).await
}

fn check(driver: &dyn SqlDriver, sql: &str) -> Result<()> {
    if !driver.read_only() {
        return Err(Error::InvalidInput {
            message: "the session is not read-only".into(),
        });
    }
    let dialect = driver.dialect();
    if dialect.statements(sql).len() > 1 {
        return Err(Error::MultipleStatements);
    }
    if !dialect.only_reads(sql) {
        return Err(Error::ReadOnly);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::SqlDialect::{self, Mysql, Postgres, Sqlite};

    const ALL: [SqlDialect; 3] = [Postgres, Mysql, Sqlite];

    #[test]
    fn reads_run_without_asking() {
        for dialect in ALL {
            for sql in [
                "select * from t",
                "-- why\n (select 1) union (select 2);",
                "values (1), (2)",
                "with a as (select 1) select * from a",
                "explain select * from t",
                "select replace(a, 'x', 'y'), 'insert into t', \"delete\" from t",
                "select updated_at, deleted, created_by from t",
            ] {
                assert!(dialect.only_reads(sql), "{dialect:?}: {sql}");
            }
        }
        for sql in ["table t", "show search_path", "explain analyze select 1"] {
            assert!(Postgres.only_reads(sql), "{sql}");
        }
        for sql in [
            "show create table t",
            "describe t",
            "desc t",
            "select insert(a, 1, 2, 'x'), `update` from t",
            "explain analyze select 1",
        ] {
            assert!(Mysql.only_reads(sql), "{sql}");
        }
    }

    #[test]
    fn everything_else_needs_approval() {
        for dialect in ALL {
            for sql in [
                "",
                "-- nothing",
                "'select'",
                "insert into t values (1)",
                "update t set a = 1",
                "delete from t",
                "replace into t values (1)",
                "create table t (a int)",
                "create view v as select 1",
                "alter table t add column a int",
                "drop table t",
                "truncate t",
                "grant select on t to someone",
                "call p()",
                "begin",
                "commit",
                "set a = 1",
                "analyze",
                "something new",
                "select 1; select 2",
                "select 1; drop table t",
                "with a as (select 1) insert into t select * from a",
                "with a as (select 1) update t set a = 1",
                "with a as (select 1) delete from t",
                "explain analyze delete from t",
                "explain analyze insert into t values (1)",
            ] {
                assert!(!dialect.only_reads(sql), "{dialect:?}: {sql}");
            }
        }
        for sql in [
            "do $$ begin delete from t; end $$",
            "copy t to program 'sh'",
            "vacuum",
            "select * into u from t",
            "select * from t for update",
            "with gone as (delete from t returning *) select * from gone",
            "with a as (merge into t using u on true when matched then delete returning 1) table a",
            "explain (analyze, verbose) update t set a = 1",
            "explain (\"analyze\") delete from t",
            "explain analyze create table u as select 1",
            "explain analyze refresh materialized view v",
            "explain analyze execute prepared",
            "select pg_terminate_backend(5)",
            "select pg_catalog.PG_ADVISORY_LOCK(1)",
            "select dblink_exec('drop table t')",
        ] {
            assert!(!Postgres.only_reads(sql), "{sql}");
        }
        for sql in [
            "select 1 into outfile '/tmp/x'",
            "select a from t into @a",
            "/*!50000 delete from t */",
            "select 1 /*!50000 into outfile '/tmp/x' */",
            "with a as (select 1) update (t, a) set b = 1",
            "desc analyze delete a from a join b",
            "load data infile 'a' into table t",
            "handler t open",
            "kill 5",
        ] {
            assert!(!Mysql.only_reads(sql), "{sql}");
        }
        for sql in [
            "pragma journal_mode = delete",
            "attach 'x' as y",
            "vacuum into 'x'",
            "show tables",
            "describe t",
        ] {
            assert!(!Sqlite.only_reads(sql), "{sql}");
        }
    }
}
