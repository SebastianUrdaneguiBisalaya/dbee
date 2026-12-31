//! Changes that a model proposes, which only run once the user approves them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Destructive, SqlDialect, carries_credentials,
    statement::{Token, classify, filtered, is, tokens},
};

// What a proposal can start with. Anything else, such as a transaction, a
// permission or a procedure, is for the user to write in the editor.
const CHANGES: &[&str] = &["insert", "update", "delete", "merge", "replace", "with"];
const STRUCTURE: &[&str] = &["create", "alter", "drop", "truncate", "rename", "comment"];

/// Why a proposal needs more than the usual care.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChangeWarning {
    /// It updates or removes every row of a table.
    AllRows,
    /// It changes the structure of the database.
    Structure,
}

/// A single statement that changes something and carries no credentials. It is
/// only made by [`SqlDialect::propose`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// The statement, whose named parameters the user fills.
    pub sql: String,
    /// The names of its parameters, in order.
    pub parameters: Vec<String>,
    /// What it would destroy, if anything.
    pub destroys: Option<Destructive>,
    /// Why it needs more care, if it does.
    pub warning: Option<ChangeWarning>,
    /// Whether the rows it affects can be known before keeping them.
    pub counted: bool,
}

/// Where a proposal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChangeState {
    /// It waits for the user.
    Pending,
    /// It started, and how it ended is not known unless it is still running.
    /// It cannot run again, because it could be applied.
    Started,
    /// It was applied.
    Applied,
    /// The user rejected it.
    Rejected,
    /// The database refused it, so it changed nothing and can be tried again.
    Failed,
}

/// Why a statement cannot be proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotProposable {
    /// It is not exactly one statement.
    NotOne,
    /// It only reads.
    Reads,
    /// It is not a kind of statement that can be proposed.
    Kind,
    /// It seems to carry a credential, which would be saved.
    Credentials,
    /// It has characters that make it look like another one.
    Disguised,
}

impl SqlDialect {
    /// Checks that `sql` can be shown to the user for approval, and tells what
    /// to warn about.
    ///
    /// # Errors
    ///
    /// Returns why it cannot be proposed.
    pub fn propose(self, sql: &str) -> Result<Proposal, NotProposable> {
        let sql = sql.trim();
        if self.statements(sql).len() != 1 {
            return Err(NotProposable::NotOne);
        }
        if self.only_reads(sql) {
            return Err(NotProposable::Reads);
        }
        // They change the order in which text is shown, or are not shown.
        if sql.contains(|c: char| {
            matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
                || (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        }) {
            return Err(NotProposable::Disguised);
        }
        // In PostgreSQL `"` only quotes names, which are not credentials.
        let credentials = match self {
            Self::Postgres => carries_credentials(&sql.replace('"', " ")),
            Self::Mysql | Self::Sqlite => carries_credentials(sql),
        };
        if credentials {
            return Err(NotProposable::Credentials);
        }
        let tokens = tokens(self, sql);
        let first = match tokens.first() {
            Some(Token::Word(word)) => word.as_str(),
            _ => return Err(NotProposable::Kind),
        };
        let structure = STRUCTURE.contains(&first);
        if !structure && !CHANGES.contains(&first) {
            return Err(NotProposable::Kind);
        }
        // Where each change of the statement starts. In a `WITH` they sit
        // inside a query or after the last one.
        let starts: Vec<_> = match first {
            "with" => (1..tokens.len())
                .filter(|&index| matches!(tokens[index - 1], Token::Open | Token::Close))
                .filter(|&index| {
                    ["insert", "update", "delete", "merge"]
                        .iter()
                        .any(|word| is(&tokens[index], word))
                })
                .collect(),
            _ => vec![0],
        };
        if starts.is_empty() {
            return Err(NotProposable::Kind);
        }
        let everything = first == "truncate"
            || starts.iter().any(|&start| {
                let change = &tokens[start..];
                (is(&change[0], "update") || is(&change[0], "delete")) && !filtered(change)
            });
        Ok(Proposal {
            sql: sql.to_owned(),
            parameters: self.parameters(sql),
            destroys: classify(self, &tokens),
            warning: if everything {
                Some(ChangeWarning::AllRows)
            } else {
                structure.then_some(ChangeWarning::Structure)
            },
            counted: self.counts_changes(sql),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ChangeWarning, NotProposable};
    use crate::{
        Destructive,
        SqlDialect::{self, Mysql, Postgres, Sqlite},
    };

    const ALL: [SqlDialect; 3] = [Postgres, Mysql, Sqlite];

    #[test]
    fn changes_are_told_apart_by_how_much_care_they_need() {
        use ChangeWarning::{AllRows, Structure};
        for (sql, warning, counted) in [
            ("INSERT INTO t (a) VALUES (:a)", None, false),
            ("update t set a = 1 where id = 2;", None, true),
            ("DELETE FROM t WHERE id = 2", None, true),
            ("UPDATE t SET a = 1", Some(AllRows), true),
            ("DELETE FROM t -- WHERE id = 2", Some(AllRows), true),
            // The `WHERE` is of a subquery.
            (
                "UPDATE t SET a = (SELECT b FROM u WHERE u.id = 1)",
                Some(AllRows),
                true,
            ),
            (
                "WITH a AS (SELECT 1 WHERE 1 = 1) DELETE FROM t",
                Some(AllRows),
                true,
            ),
            (
                "WITH a AS (DELETE FROM t RETURNING *) SELECT * FROM a WHERE 1 = 1",
                Some(AllRows),
                false,
            ),
            ("TRUNCATE TABLE t", Some(AllRows), false),
            ("DROP TABLE t", Some(Structure), false),
            ("CREATE TABLE t (a int)", Some(Structure), false),
            ("ALTER TABLE t ADD b int", Some(Structure), false),
        ] {
            for dialect in ALL {
                let found = dialect.propose(sql).unwrap();
                assert_eq!(found.warning, warning, "{dialect:?}: {sql}");
                assert_eq!(found.counted, counted, "{dialect:?}: {sql}");
            }
        }
        let dropped = Postgres.propose(" DROP TABLE t ").unwrap();
        assert_eq!(dropped.sql, "DROP TABLE t");
        assert_eq!(dropped.destroys, Some(Destructive::Drop));
    }

    #[test]
    fn what_cannot_be_judged_is_not_proposed() {
        for (sql, reason) in [
            ("", NotProposable::NotOne),
            (
                "DELETE FROM t WHERE a = 1; DROP TABLE t",
                NotProposable::NotOne,
            ),
            ("SELECT 1", NotProposable::Reads),
            ("BEGIN", NotProposable::Kind),
            ("COMMIT", NotProposable::Kind),
            ("GRANT ALL ON t TO ana", NotProposable::Kind),
            ("CALL p()", NotProposable::Kind),
            ("SELECT * INTO u FROM t", NotProposable::Kind),
            ("EXPLAIN ANALYZE DELETE FROM t", NotProposable::Kind),
            (
                "UPDATE t SET password = 'hunter2' WHERE id = 1",
                NotProposable::Credentials,
            ),
            (
                "DELETE FROM t WHERE a = '\u{202e}1'",
                NotProposable::Disguised,
            ),
        ] {
            for dialect in ALL {
                assert_eq!(dialect.propose(sql), Err(reason), "{dialect:?}: {sql}");
            }
        }
        // It acts outside of the transaction, but changes no row.
        let notify = "WITH a AS (SELECT 1) SELECT pg_notify('a', 'b')";
        assert_eq!(Postgres.propose(notify), Err(NotProposable::Kind));
        let filled = "UPDATE t SET password = :password WHERE id = :id";
        assert_eq!(
            Mysql.propose(filled).unwrap().parameters,
            ["password", "id"]
        );
        let quoted = r#"UPDATE "User" SET "password" = :password WHERE id = :id"#;
        assert!(Postgres.propose(quoted).is_ok());
        // SQLite reads an unknown name as text.
        let text = r#"UPDATE t SET password = "hunter2" WHERE id = 1"#;
        assert_eq!(Sqlite.propose(text), Err(NotProposable::Credentials));
    }
}
