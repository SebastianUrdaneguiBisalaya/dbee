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
        classify(&tokens(self, sql))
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

fn classify(tokens: &[Token]) -> Option<Destructive> {
    let start = tokens.iter().position(|token| *token != Token::Open)?;
    let tokens = &tokens[start..];
    let has = |wanted: &str| tokens.iter().any(|token| is(token, wanted));
    match tokens.first()? {
        Token::Word(first) => match first.as_str() {
            "drop" => Some(Destructive::Drop),
            "truncate" => Some(Destructive::Truncate),
            "alter" => has("drop").then_some(Destructive::AlterDrop),
            "merge" => has("delete").then_some(Destructive::Delete),
            // Only `ANALYZE` runs the explained statement.
            "explain" if has("analyze") || has("analyse") => {
                (1..tokens.len()).find_map(|index| change(&tokens[index..]))
            }
            // Changes sit inside a query or after the last one.
            "with" => (1..tokens.len())
                .filter(|&index| matches!(tokens[index - 1], Token::Open | Token::Close))
                .find_map(|index| change(&tokens[index..])),
            _ => change(tokens),
        },
        _ => None,
    }
}

// Classifies a statement that changes rows and starts at `tokens`.
fn change(tokens: &[Token]) -> Option<Destructive> {
    let second = |wanted: &str| tokens.get(1).is_some_and(|token| is(token, wanted));
    match tokens.first()? {
        Token::Word(word) => match word.as_str() {
            "delete" if second("from") => Some(Destructive::Delete),
            "update" if filtered(tokens) => Some(Destructive::Update),
            "update" => Some(Destructive::UpdateAll),
            "replace" if second("into") => Some(Destructive::Replace),
            "insert" if second("or") && tokens.get(2).is_some_and(|t| is(t, "replace")) => {
                Some(Destructive::Replace)
            }
            _ => None,
        },
        _ => None,
    }
}

// Whether a `WHERE` belongs to this statement and not to a subquery.
fn filtered(tokens: &[Token]) -> bool {
    let mut depth = 0_usize;
    for token in tokens {
        match token {
            Token::Open => depth += 1,
            Token::Close => match depth.checked_sub(1) {
                Some(outer) => depth = outer,
                None => return false,
            },
            _ if depth == 0 && is(token, "where") => return true,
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
    let postgres = dialect == SqlDialect::Postgres;
    let mut found = Vec::new();
    let mut rest = sql;
    while let Some(first) = rest.chars().next() {
        let mut after = &rest[first.len_utf8()..];
        match first {
            ';' if !found.is_empty() => break,
            '(' => found.push(Token::Open),
            ')' => found.push(Token::Close),
            '-' if after.starts_with('-') => {
                after = after.split_once('\n').map_or("", |(_, next)| next);
            }
            '/' if after.starts_with('*') => after = after_comment(rest, postgres),
            '\'' | '"' => {
                after = after_quote(after, first, false);
                found.push(Token::Other);
            }
            '`' if !postgres => {
                after = after_quote(after, '`', false);
                found.push(Token::Other);
            }
            '[' if !postgres => {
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
                // `E'..'` is the PostgreSQL string with backslash escapes.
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

// PostgreSQL block comments nest, SQLite's do not.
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
    use super::Destructive::{self, AlterDrop, Delete, Drop, Replace, Truncate, Update, UpdateAll};
    use crate::SqlDialect::{Postgres, Sqlite};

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
