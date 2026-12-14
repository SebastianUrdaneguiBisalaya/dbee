//! Named parameters, such as `:email`, in a statement typed in the editor.
//!
//! They become the database's own placeholders, so a value is always sent
//! apart from the SQL and never read as SQL. Like the keyword reader, this
//! only skips what cannot hold a parameter: strings, quoted identifiers,
//! comments and `::` casts.

use std::{collections::BTreeMap, ops::Range};

use crate::{
    Error, Result, SqlDialect, Value,
    statement::{
        after_comment, after_dollar_quote, after_quote, inside_versioned_comment,
        starts_line_comment,
    },
};

impl SqlDialect {
    /// The names of the parameters of `sql`, without the colon, in the order
    /// they first appear.
    pub fn parameters(self, sql: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (_, name) in named(self, sql) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
        names
    }

    /// Replaces each named parameter of `sql` with a placeholder and returns
    /// the values in placeholder order. A name used twice is one placeholder,
    /// except in MySQL, where each use takes its own copy of the value.
    /// Values are text: the database converts each to the type it needs.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if a parameter has no value.
    pub fn bind_parameters(
        self,
        sql: &str,
        values: &BTreeMap<String, String>,
    ) -> Result<(String, Vec<Value>)> {
        let found = named(self, sql);
        if found.is_empty() {
            return Ok((sql.to_owned(), Vec::new()));
        }
        let mut names: Vec<&str> = Vec::new();
        let mut bound = String::with_capacity(sql.len());
        let mut copied = 0;
        for (span, name) in found {
            let known = match self {
                Self::Postgres | Self::Sqlite | Self::Duckdb => {
                    names.iter().position(|known| *known == name)
                }
                Self::Mysql => None,
            };
            let position = match known {
                Some(index) => index + 1,
                None => {
                    names.push(name);
                    names.len()
                }
            };
            bound.push_str(&sql[copied..span.start]);
            bound.push_str(&self.placeholder(position));
            copied = span.end;
        }
        bound.push_str(&sql[copied..]);
        let params = names
            .into_iter()
            .map(|name| {
                values
                    .get(name)
                    .map(|value| Value::Text(value.clone()))
                    .ok_or_else(|| Error::InvalidInput {
                        message: format!("the parameter :{name} has no value"),
                    })
            })
            .collect::<Result<_>>()?;
        Ok((bound, params))
    }
}

// Each `:name` of `sql`, with where it is.
fn named(dialect: SqlDialect, sql: &str) -> Vec<(Range<usize>, &str)> {
    let postgres = dialect.reads_like_postgres();
    let mysql = dialect == SqlDialect::Mysql;
    let mut versioned = false;
    let mut found = Vec::new();
    let mut rest = sql;
    while let Some(first) = rest.chars().next() {
        let start = sql.len() - rest.len();
        let mut after = &rest[first.len_utf8()..];
        match first {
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
            '\'' | '"' => after = after_quote(after, first, mysql),
            '`' if !postgres => after = after_quote(after, '`', false),
            '[' if dialect == SqlDialect::Sqlite => after = after_quote(after, ']', false),
            '$' if postgres => {
                if let Some(next) = after_dollar_quote(rest) {
                    after = next;
                }
            }
            // A cast, such as `id::text`.
            ':' if after.starts_with(':') => after = &after[1..],
            // DuckDB joins a name and a value, as in `{'key':column}`.
            ':' if dialect == SqlDialect::Duckdb && follows_value(&sql[..start]) => {}
            ':' if after.starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                let end = after
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(after.len());
                let (name, next) = after.split_at(end);
                found.push((start..start + 1 + end, name));
                after = next;
            }
            _ if first.is_alphanumeric() || first == '_' => {
                let end = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                    .unwrap_or(rest.len());
                let (word, next) = rest.split_at(end);
                after = next;
                // `E'..'` is the string with backslash escapes.
                if let Some(text) = next.strip_prefix('\'')
                    && postgres
                    && word.eq_ignore_ascii_case("e")
                {
                    after = after_quote(text, '\'', true);
                }
            }
            _ => {}
        }
        rest = after;
    }
    found
}

// Whether `before` ends with a name, literal or closed expression, after which
// no parameter can start.
fn follows_value(before: &str) -> bool {
    before.ends_with(|c: char| c.is_alphanumeric() || "_'\")]}".contains(c))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{
        SqlDialect::{Duckdb, Mysql, Postgres, Sqlite},
        Value,
    };

    #[test]
    fn finds_names_outside_strings_comments_and_casts() {
        let sql = "SELECT :id::text, ':no', \":no\", $$ :no $$, E'\\' :no' -- :no
            /* :no */ FROM t WHERE a = :email AND b = :email OR c = :_x1";
        assert_eq!(Postgres.parameters(sql), ["id", "email", "_x1"]);
        let sqlite = "SELECT `:no`, [:no], :id FROM t WHERE a = :a";
        assert_eq!(Sqlite.parameters(sqlite), ["id", "a"]);
        // Slices and times have no name after the colon.
        assert!(
            Postgres
                .parameters("SELECT a[1:2], '10:30'::time")
                .is_empty()
        );
    }

    #[test]
    fn binds_each_name_once_in_order() {
        let values = BTreeMap::from([
            ("email".to_owned(), "a@b.c".to_owned()),
            ("id".to_owned(), "7".to_owned()),
        ]);
        let sql = "SELECT * FROM t WHERE email = :email OR id = :id OR alt = :email";
        let (pg, params) = Postgres.bind_parameters(sql, &values).unwrap();
        assert_eq!(
            pg,
            "SELECT * FROM t WHERE email = $1 OR id = $2 OR alt = $1"
        );
        assert_eq!(
            params,
            [Value::Text("a@b.c".into()), Value::Text("7".into())]
        );
        let (lite, _) = Sqlite.bind_parameters(sql, &values).unwrap();
        assert_eq!(
            lite,
            "SELECT * FROM t WHERE email = ?1 OR id = ?2 OR alt = ?1"
        );
    }

    #[test]
    fn mysql_repeats_the_value_of_a_repeated_name() {
        let values = BTreeMap::from([
            ("a".to_owned(), "1".to_owned()),
            ("b".to_owned(), "2".to_owned()),
        ]);
        let sql = "SELECT `:no`, 'it\\'s :no', @x := 1 # :no\n WHERE a = :a OR b = :b OR c = :a";
        assert_eq!(Mysql.parameters(sql), ["a", "b"]);
        let (bound, params) = Mysql.bind_parameters(sql, &values).unwrap();
        assert!(bound.ends_with("WHERE a = ? OR b = ? OR c = ?"));
        assert_eq!(params, ["1", "2", "1"].map(|text| Value::Text(text.into())));
    }

    #[test]
    fn duckdb_structs_and_slices_are_not_parameters() {
        let sql = "SELECT {'k':a, k:b, 'p': :p}, \"c\":d, e[f:g], $$ :no $$, h::int \
            FROM t WHERE i IN (:q, :p) /* /* */ :no */";
        assert_eq!(Duckdb.parameters(sql), ["p", "q"]);
        let values = BTreeMap::from([
            ("p".to_owned(), "1".to_owned()),
            ("q".to_owned(), "2".to_owned()),
        ]);
        let (bound, params) = Duckdb.bind_parameters(sql, &values).unwrap();
        assert!(bound.starts_with("SELECT {'k':a, k:b, 'p': $1}, \"c\":d, e[f:g]"));
        assert!(bound.contains("i IN ($2, $1)"));
        assert_eq!(params, ["1", "2"].map(|text| Value::Text(text.into())));
    }

    #[test]
    fn values_never_become_sql_and_missing_ones_fail() {
        let values = BTreeMap::from([("name".to_owned(), "x'; DROP TABLE t; --".to_owned())]);
        let (sql, params) = Postgres.bind_parameters("SELECT :name", &values).unwrap();
        assert_eq!(sql, "SELECT $1");
        assert_eq!(params, [Value::Text("x'; DROP TABLE t; --".into())]);
        assert!(Postgres.bind_parameters("SELECT :other", &values).is_err());
        // Without parameters the statement is kept as it is.
        let plain = "SELECT 1::int";
        assert_eq!(
            Postgres.bind_parameters(plain, &BTreeMap::new()).unwrap(),
            (plain.to_owned(), Vec::new())
        );
    }
}
