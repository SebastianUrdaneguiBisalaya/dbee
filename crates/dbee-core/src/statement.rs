//! Reads the keywords of a statement to decide how careful to be with it.
//!
//! This is not a parser: it only skips what cannot hold a keyword. It asks for
//! confirmation; read-only access is enforced by each database.

use serde::Serialize;
use ts_rs::TS;

use crate::SqlDialect;

/// Why a statement should be confirmed before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Destructive {
    /// Removes rows.
    Delete,
    /// Removes a table or another object.
    Drop,
    /// Empties a table.
    Truncate,
    /// Changes the rows that match a `WHERE`.
    Update,
    /// An update without `WHERE`, which rewrites every row.
    UpdateAll,
    /// Removes a column, constraint or other part of an object.
    AlterDrop,
    /// A write that overwrites what was there.
    Replace,
    /// Runs a script, whose effects cannot be known.
    Script,
    /// Changes or stops the server.
    Server,
    /// Reaches files, databases or code outside the connected one.
    External,
}

#[derive(PartialEq)]
enum Token {
    Word(String),
    Open,
    Close,
    // A string or quoted identifier.
    Other,
}

impl SqlDialect {
    /// First keyword of `sql` in lowercase, skipping comments and parentheses.
    /// Empty if the statement does not start with a word.
    pub fn first_keyword(self, sql: &str) -> String {
        tokens(self, sql)
            .into_iter()
            .find(|token| *token != Token::Open)
            .and_then(|token| match token {
                Token::Word(word) => Some(word),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// What `sql`, a single statement, would destroy, if anything. Code inside
    /// functions and procedures is not seen.
    pub fn destructive(self, sql: &str) -> Option<Destructive> {
        classify(self, &tokens(self, sql))
    }

    // Whether it has PostgreSQL's dollar quotes, `E'..'` strings and nested
    // comments, and no backticks.
    pub(crate) fn reads_like_postgres(self) -> bool {
        matches!(self, Self::Postgres | Self::Duckdb)
    }

    /// Whether the number of rows the database reports for `sql` is exactly
    /// what it updates or deletes. It is not for an `EXPLAIN`, a `MERGE` or
    /// changes inside a `WITH`.
    pub fn counts_changes(self, sql: &str) -> bool {
        counts_changes(&tokens(self, sql))
    }
}

fn counts_changes(tokens: &[Token]) -> bool {
    let Some(first) = tokens.first() else {
        return false;
    };
    if is(first, "update") || is(first, "delete") {
        return true;
    }
    if !is(first, "with") {
        return false;
    }
    let mut depth = 0_usize;
    let mut counts = false;
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Open => depth += 1,
            Token::Close => depth = depth.saturating_sub(1),
            _ => {}
        }
        // A statement starts inside a query or after the last one.
        let starts = matches!(token, Token::Open | Token::Close);
        let Some(next) = tokens.get(index + 1).filter(|_| starts) else {
            continue;
        };
        let changes = ["update", "delete"].iter().any(|word| is(next, word));
        if depth == 0 {
            counts |= changes;
        } else if changes || is(next, "insert") || is(next, "merge") {
            return false;
        }
    }
    counts
}

fn classify(dialect: SqlDialect, tokens: &[Token]) -> Option<Destructive> {
    let start = tokens.iter().position(|token| *token != Token::Open)?;
    let tokens = &tokens[start..];
    let has = |wanted: &str| tokens.iter().any(|token| is(token, wanted));
    let mysql = dialect == SqlDialect::Mysql;
    let duckdb = dialect == SqlDialect::Duckdb;
    match tokens.first()? {
        Token::Word(first) => match first.as_str() {
            // `INSTALL` and `LOAD` run code, and the others may write files.
            "attach" | "detach" | "install" | "load" | "export" if duckdb => {
                Some(Destructive::External)
            }
            "force" if duckdb && has("install") => Some(Destructive::External),
            "copy" if duckdb && has_outside(tokens, "to") => Some(Destructive::External),
            // Runs the SQL files of a directory.
            "import" if duckdb => Some(Destructive::External),
            "create" if duckdb && replaces_table(tokens) => Some(Destructive::Drop),
            // It explains, and so runs, more than changes to rows.
            "explain" if duckdb && has("analyze") => classify(dialect, explained(tokens)),
            "drop" => Some(Destructive::Drop),
            "truncate" => Some(Destructive::Truncate),
            // `ALTER TABLE .. TRUNCATE PARTITION`.
            "alter" if mysql && has("truncate") => Some(Destructive::Truncate),
            "alter" => has("drop").then_some(Destructive::AlterDrop),
            // With `REPLACE` it overwrites the rows that repeat a key.
            "load" if mysql && (has("data") || has("xml")) => Some(Destructive::Replace),
            // `PURGE` and `RESET` delete binary logs.
            "shutdown" | "restart" | "kill" | "purge" | "reset" if mysql => {
                Some(Destructive::Server)
            }
            "merge" => has("delete").then_some(Destructive::Delete),
            // Only `ANALYZE` runs the explained statement.
            "explain" | "describe" | "desc" if has("analyze") || has("analyse") => {
                (1..tokens.len()).find_map(|index| change(dialect, &tokens[index..]))
            }
            // Changes sit inside a query or after the last one.
            "with" => (1..tokens.len())
                .filter(|&index| matches!(tokens[index - 1], Token::Open | Token::Close))
                .find_map(|index| change(dialect, &tokens[index..])),
            _ => change(dialect, tokens),
        },
        _ => None,
    }
}

// Classifies a statement that changes rows and starts at `tokens`.
fn change(dialect: SqlDialect, tokens: &[Token]) -> Option<Destructive> {
    let second = |wanted: &str| tokens.get(1).is_some_and(|token| is(token, wanted));
    let mysql = dialect == SqlDialect::Mysql;
    match tokens.first()? {
        Token::Word(word) => match word.as_str() {
            // MySQL takes modifiers and tables before `FROM`.
            "delete" if mysql => Some(Destructive::Delete),
            "delete" if second("from") => Some(Destructive::Delete),
            "update" if filtered(tokens) => Some(Destructive::Update),
            "update" => Some(Destructive::UpdateAll),
            "replace" if second("into") => Some(Destructive::Replace),
            // `INTO` is optional in MySQL; `replace(` is the function.
            "replace" if mysql && !matches!(tokens.get(1), None | Some(Token::Open)) => {
                Some(Destructive::Replace)
            }
            "insert" if second("or") && tokens.get(2).is_some_and(|t| is(t, "replace")) => {
                Some(Destructive::Replace)
            }
            _ => None,
        },
        _ => None,
    }
}

// Whether this is `CREATE OR REPLACE TABLE`, which drops the one that exists.
fn replaces_table(tokens: &[Token]) -> bool {
    let word = |index: usize, wanted: &str| tokens.get(index).is_some_and(|t| is(t, wanted));
    let kind = if word(3, "temp") || word(3, "temporary") {
        4
    } else {
        3
    };
    word(1, "or") && word(2, "replace") && word(kind, "table")
}

// The statement after `EXPLAIN ANALYZE` or `EXPLAIN (ANALYZE, ..)`.
fn explained(tokens: &[Token]) -> &[Token] {
    let mut rest = &tokens[1..];
    while let Some(token) = rest.first() {
        if is(token, "analyze") || is(token, "verbose") {
            rest = &rest[1..];
        } else if *token == Token::Open {
            let end = rest.iter().position(|token| *token == Token::Close);
            rest = end.map_or(&[], |end| &rest[end + 1..]);
        } else {
            break;
        }
    }
    rest
}

// Whether a `WHERE` belongs to this statement and not to a subquery.
fn filtered(tokens: &[Token]) -> bool {
    has_outside(tokens, "where")
}

// Whether `wanted` appears outside parentheses, before any that closes an
// outer query.
fn has_outside(tokens: &[Token], wanted: &str) -> bool {
    let mut depth = 0_usize;
    for token in tokens {
        match token {
            Token::Open => depth += 1,
            Token::Close => match depth.checked_sub(1) {
                Some(outer) => depth = outer,
                None => return false,
            },
            _ if depth == 0 && is(token, wanted) => return true,
            _ => {}
        }
    }
    false
}

fn is(token: &Token, wanted: &str) -> bool {
    matches!(token, Token::Word(word) if word == wanted)
}

// The tokens of the first statement.
fn tokens(dialect: SqlDialect, sql: &str) -> Vec<Token> {
    let postgres = dialect.reads_like_postgres();
    let mysql = dialect == SqlDialect::Mysql;
    let mut versioned = false;
    let mut found = Vec::new();
    let mut rest = sql;
    while let Some(first) = rest.chars().next() {
        let mut after = &rest[first.len_utf8()..];
        match first {
            ';' if !found.is_empty() => break,
            '(' => found.push(Token::Open),
            ')' => found.push(Token::Close),
            '-' | '#' if starts_line_comment(dialect, rest) => {
                after = after.split_once('\n').map_or("", |(_, next)| next);
            }
            '/' if mysql && after.starts_with("*!") => {
                after = inside_versioned_comment(after);
                versioned = true;
            }
            '*' if versioned && after.starts_with('/') => {
                after = &after[1..];
                versioned = false;
            }
            '/' if after.starts_with('*') => after = after_comment(rest, postgres),
            '\'' | '"' => {
                after = after_quote(after, first, mysql);
                found.push(Token::Other);
            }
            '`' if !postgres => {
                after = after_quote(after, '`', false);
                found.push(Token::Other);
            }
            '[' if dialect == SqlDialect::Sqlite => {
                after = after_quote(after, ']', false);
                found.push(Token::Other);
            }
            '$' if postgres => {
                if let Some(next) = after_dollar_quote(rest) {
                    after = next;
                    found.push(Token::Other);
                }
            }
            _ if first.is_alphanumeric() || first == '_' => {
                let end = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                    .unwrap_or(rest.len());
                let (word, next) = rest.split_at(end);
                after = next;
                // `E'..'` is the string with backslash escapes.
                match next.strip_prefix('\'') {
                    Some(text) if postgres && word.eq_ignore_ascii_case("e") => {
                        after = after_quote(text, '\'', true);
                        found.push(Token::Other);
                    }
                    _ => found.push(Token::Word(word.to_ascii_lowercase())),
                }
            }
            _ => {}
        }
        rest = after;
    }
    found
}

// Whether `sql` starts with a comment that ends with the line. MySQL also has
// `#`, and reads `--` as two signs unless a space or control character follows.
pub(crate) fn starts_line_comment(dialect: SqlDialect, sql: &str) -> bool {
    if dialect != SqlDialect::Mysql {
        return sql.starts_with("--");
    }
    sql.starts_with('#')
        || sql.strip_prefix("--").is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|c| c == ' ' || c.is_ascii_control())
        })
}

// The text after the `*!` and version of a MySQL comment such as
// `/*!80000 DROP TABLE t */`, whose content the server runs.
pub(crate) fn inside_versioned_comment(text: &str) -> &str {
    text.trim_start_matches("*!")
        .trim_start_matches(|c: char| c.is_ascii_digit())
}

// A doubled closing quote reads as two adjacent strings, which is harmless.
pub(crate) fn after_quote(text: &str, close: char, escapes: bool) -> &str {
    let mut chars = text.char_indices();
    while let Some((index, c)) = chars.next() {
        if escapes && c == '\\' {
            chars.next();
        } else if c == close {
            let next = &text[index + c.len_utf8()..];
            // Doubling keeps an escaping string open.
            if escapes && next.starts_with(close) {
                chars.next();
            } else {
                return next;
            }
        }
    }
    ""
}

// Only PostgreSQL and DuckDB block comments nest.
pub(crate) fn after_comment(sql: &str, nests: bool) -> &str {
    let bytes = sql.as_bytes();
    let (mut depth, mut index) = (0_usize, 0);
    while index + 1 < bytes.len() {
        match &bytes[index..index + 2] {
            b"/*" if depth == 0 || nests => depth += 1,
            b"*/" => depth = depth.saturating_sub(1),
            _ => {
                index += 1;
                continue;
            }
        }
        index += 2;
        if depth == 0 {
            return &sql[index..];
        }
    }
    ""
}

// The text after `$tag$ .. $tag$`, or `None` if `sql` does not start one.
pub(crate) fn after_dollar_quote(sql: &str) -> Option<&str> {
    let end = sql.get(1..)?.find('$')? + 2;
    let tag = &sql[..end];
    let name = &tag[1..tag.len() - 1];
    if name.starts_with(|c: char| c.is_ascii_digit())
        || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(sql[end..].split_once(tag).map_or("", |(_, next)| next))
}

#[cfg(test)]
mod tests {
    use super::Destructive::{
        self, AlterDrop, Delete, Drop, External, Replace, Server, Truncate, Update, UpdateAll,
    };
    use crate::SqlDialect::{Duckdb, Mysql, Postgres, Sqlite};

    #[test]
    fn flags_what_destroys_data() {
        let cases: &[(&str, Destructive)] = &[
            ("delete from t where id = 1", Delete),
            ("  -- why\n /* a /* b */ c */ DROP TABLE t", Drop),
            ("TRUNCATE t", Truncate),
            ("update t set a = 1 where id = 2", Update),
            ("with a as (select 1) update t set a = 1 where b", Update),
            ("update t set a = 1", UpdateAll),
            ("update t set a = (select b from u where true)", UpdateAll),
            ("alter table t drop column a", AlterDrop),
            ("with gone as (delete from t returning *) select 1", Delete),
            ("with a as (select 1) delete from t", Delete),
            ("explain (analyze, verbose) delete from t", Delete),
            (
                "merge into t using u on true when matched then delete",
                Delete,
            ),
        ];
        for (sql, expected) in cases {
            assert_eq!(Postgres.destructive(sql), Some(*expected), "{sql}");
        }
        for sql in [
            "replace into t values (1)",
            "insert or replace into t values (1)",
        ] {
            assert_eq!(Sqlite.destructive(sql), Some(Replace), "{sql}");
        }
    }

    #[test]
    fn ignores_keywords_that_do_not_run() {
        for sql in [
            "select 'drop table t', \"delete\" from t",
            "select $x$ ; delete from t $x$, E'it\\'s; drop'",
            "select * from t for update",
            "insert into t values (1) on conflict (id) do update set a = 1",
            "create table c (p int references p on delete cascade)",
            "explain delete from t",
            "grant delete on t to someone",
            "select replace(a, 'x', 'y') from t",
            "",
        ] {
            assert_eq!(Postgres.destructive(sql), None, "{sql}");
        }
        assert_eq!(Sqlite.destructive("select [drop], `delete` from t"), None);
    }

    #[test]
    fn flags_what_destroys_data_in_mysql() {
        let cases: &[(&str, Destructive)] = &[
            ("# why\ndrop table t", Drop),
            ("/*!50000 DROP TABLE t */", Drop),
            ("delete low_priority from t", Delete),
            ("delete a, b from a join b on a.id = b.id", Delete),
            ("with a as (select 1) delete from t", Delete),
            ("desc analyze delete a from a join b", Delete),
            ("update `t` set a = 'it\\'s where'", UpdateAll),
            // Two signs, not a comment.
            ("update t set a = 1--1 where id = 2", Update),
            ("update t set a = b[1 where id = 2", Update),
            ("alter table t truncate partition p", Truncate),
            ("alter table t drop column a", AlterDrop),
            ("replace into t values (1)", Replace),
            ("replace t values (1)", Replace),
            ("replace low_priority `t` values (1)", Replace),
            ("load data infile 'a' into table t", Replace),
            ("load xml infile 'a' into table t", Replace),
            ("kill 5", Server),
            ("shutdown", Server),
            ("purge binary logs to 'a'", Server),
        ];
        for (sql, expected) in cases {
            assert_eq!(Mysql.destructive(sql), Some(*expected), "{sql}");
        }
        for sql in [
            "select `drop`, `delete``from` from t",
            "select 1 # ; drop table t",
            "select 1 -- ; drop table t",
            "# drop table t",
            "select 'it\\'s; delete from t', \"a\\\"; drop\"",
            "select replace(a, 'x', 'y') from t",
            "with a as (select 1) (select (replace(b, 'x', 'y')) from a)",
            "load index into cache t",
            "select 2*/*! 3 */*/* drop */4",
        ] {
            assert_eq!(Mysql.destructive(sql), None, "{sql}");
        }
        assert_eq!(Sqlite.destructive("kill 5"), None);
    }

    #[test]
    fn flags_what_destroys_data_in_duckdb() {
        let cases: &[(&str, Destructive)] = &[
            ("/* a /* b */ c */ drop table t", Drop),
            ("create or replace table t as select 1", Drop),
            ("create or replace temp table t (a int)", Drop),
            ("truncate t", Truncate),
            ("delete from t", Delete),
            ("update t set a = $$ where $$", UpdateAll),
            ("update t set a = 1 where b", Update),
            ("alter table t drop column a", AlterDrop),
            ("insert or replace into t values (1)", Replace),
            (
                "with a as (select 1) insert or replace into t from a",
                Replace,
            ),
            ("copy t to 'a.csv'", External),
            (
                "COPY (select a from t) TO 'a.parquet' (format parquet)",
                External,
            ),
            ("copy from database a to b", External),
            ("export database 'dir'", External),
            ("import database 'dir'", External),
            ("attach 'a.db' as a", External),
            ("detach a", External),
            ("install httpfs", External),
            ("force install httpfs", External),
            ("load 'a.duckdb_extension'", External),
            ("explain analyze drop table t", Drop),
            ("explain (analyze, format json) delete from t", Delete),
            ("explain analyze copy t to 'a.csv'", External),
        ];
        for (sql, expected) in cases {
            assert_eq!(Duckdb.destructive(sql), Some(*expected), "{sql}");
        }
        for sql in [
            "copy t from 'a.csv'",
            "copy t (\"to\", b) from 'to'",
            "create table t (a int)",
            "create or replace view v as select 1",
            "explain drop table t",
            "explain analyze select load, install from t",
            "explain analyze (select 1)",
            "select $x$ ; drop table t $x$, E'it\\'s; drop'",
            "from t select replace(a, 'x', 'y')",
            "select [1, 2][1], {'drop': 1}",
            "explain analyze",
        ] {
            assert_eq!(Duckdb.destructive(sql), None, "{sql}");
        }
        assert_eq!(Postgres.destructive("copy t to '/a.csv'"), None);
    }

    #[test]
    fn counts_only_what_the_database_reports_exactly() {
        for sql in [
            "update t set a = 1",
            "/* why */ delete from t where id in (select id from u)",
            "with a as (select 1), b (x) as (select 2) delete from t where id = 1",
            "with a as (select 1) update t set a = 1",
        ] {
            assert!(Postgres.counts_changes(sql), "{sql}");
        }
        for sql in [
            "explain analyze delete from t",
            "merge into t using u on true when matched then delete",
            "with gone as (delete from t returning *) select 1",
            "with gone as (delete from t returning *) delete from u",
            "with new as (insert into t values (1) returning *) update u set a = 1",
            "with a as (select 1) select * from a",
            "truncate t",
            "",
        ] {
            assert!(!Postgres.counts_changes(sql), "{sql}");
        }
    }

    #[test]
    fn finds_the_first_keyword() {
        let sql = "  -- note\n /* a /* nested */ b */ ((SeLeCt 1))";
        assert_eq!(Postgres.first_keyword(sql), "select");
        assert_eq!(Postgres.first_keyword("/* open"), "");
    }
}
