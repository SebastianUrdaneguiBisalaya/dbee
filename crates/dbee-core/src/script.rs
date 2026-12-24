//! Splits a script into its statements and runs them.
//!
//! The splitting reads the SQL as the check for destructive statements does, so both agree
//! on where one ends. When in doubt it keeps the text together: the databases
//! reject several statements sent as one, so nothing runs unnoticed.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use crate::{
    DestructiveStatement, Error, ExecutionContext, PageRequest, Result, ResultPage, SqlDialect,
    SqlDriver, Value,
    statement::{Scanner, Token},
};

// What an `END` closes inside the body of a function, procedure or trigger.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Begin,
    Case,
    If,
    Loop,
}

#[derive(Default)]
struct Statement {
    first: Option<String>,
    // It creates something whose body can hold statements.
    has_body: bool,
    parentheses: usize,
    blocks: Vec<Block>,
    // The next `THEN` continues an open `IF`.
    continues_if: bool,
}

/// A statement of a script, ready to run.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptStatement {
    /// The statement with the placeholders of the database.
    pub sql: String,
    /// The values of its placeholders, in order.
    pub params: Vec<Value>,
}

/// A statement of a script that succeeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatementRun {
    /// Position in the script, from 0.
    pub index: usize,
    /// Rows it changed, if it writes.
    pub rows_affected: Option<u64>,
    /// How long it took.
    pub duration: Duration,
}

/// How a script ended.
#[derive(Debug, Default, PartialEq)]
pub struct ScriptOutcome {
    /// The first page of the last statement that returned columns, and its
    /// position. It is kept when a later statement fails.
    pub result: Option<(usize, ResultPage)>,
    /// The statement that stopped the script, and why. Those before it ran and
    /// those after it did not.
    pub failure: Option<(usize, Error)>,
}

/// Runs `statements` in order in the session of `driver`, until one fails, and
/// calls `finished` after each one that succeeds.
///
/// Nothing is undone on failure: what ran outside a transaction is already
/// committed, and a transaction the script opened stays as the database left
/// it, for the user to end. The time limit of `context` is for each statement;
/// its cancellation stops the whole script.
pub async fn run_script(
    driver: &dyn SqlDriver,
    statements: &[ScriptStatement],
    page_size: u32,
    context: &ExecutionContext,
    mut finished: impl FnMut(StatementRun) + Send,
) -> ScriptOutcome {
    let page = PageRequest::new(0, page_size);
    let mut outcome = ScriptOutcome::default();
    for (index, ScriptStatement { sql, params }) in statements.iter().enumerate() {
        let started = Instant::now();
        match driver.execute(sql, params, page, context).await {
            Ok(result) => {
                finished(StatementRun {
                    index,
                    rows_affected: result.rows_affected,
                    duration: started.elapsed(),
                });
                if !result.columns.is_empty() {
                    outcome.result = Some((index, result));
                }
            }
            Err(error) => {
                outcome.failure = Some((index, error));
                break;
            }
        }
    }
    outcome
}

impl SqlDialect {
    /// Splits `script` and binds the named parameters of each statement; see
    /// [`SqlDialect::bind_parameters`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if there is no statement, a parameter
    /// has no value or the script uses `DELIMITER`, before any of it runs.
    pub fn bind_script(
        self,
        script: &str,
        values: &BTreeMap<String, String>,
    ) -> Result<Vec<ScriptStatement>> {
        let statements = self.statements(script);
        if statements.is_empty() {
            return Err(Error::InvalidInput {
                message: "there is no statement to run".into(),
            });
        }
        statements
            .into_iter()
            .map(|sql| {
                // The server does not know it, and it changes where the
                // statements end, so what is before it must not run either.
                if self == Self::Mysql && self.first_keyword(sql) == "delimiter" {
                    return Err(Error::InvalidInput {
                        message: "DELIMITER is not supported: procedures can be written without it"
                            .into(),
                    });
                }
                let (sql, params) = self.bind_parameters(sql, values)?;
                Ok(ScriptStatement { sql, params })
            })
            .collect()
    }

    /// Every statement of `script` that destroys something; see
    /// [`SqlDialect::destructive`].
    pub fn destructive_statements(self, script: &str) -> Vec<DestructiveStatement> {
        self.statements(script)
            .into_iter()
            .enumerate()
            .filter_map(|(index, sql)| {
                Some(DestructiveStatement {
                    index,
                    sql: sql.to_owned(),
                    reason: self.destructive(sql)?,
                })
            })
            .collect()
    }

    /// The statements of `script` in order, without the `;` that ends them.
    /// Comments stay with the statement that follows, and what holds nothing
    /// else is left out. The `DELIMITER` command of the MySQL client is not
    /// supported.
    pub fn statements(self, script: &str) -> Vec<&str> {
        let tokens: Vec<_> = Scanner::new(self, script).collect();
        let mut found = Vec::new();
        let mut start = 0;
        let mut empty = true;
        let mut statement = Statement::default();
        for (index, (position, token)) in tokens.iter().enumerate() {
            if *token == Token::Semicolon {
                if statement.is_open() {
                    continue;
                }
                if !empty {
                    found.push(script[start..*position].trim());
                }
                start = position + 1;
                empty = true;
                statement = Statement::default();
                continue;
            }
            empty = false;
            let previous = index.checked_sub(1).map(|index| &tokens[index].1);
            let next = tokens.get(index + 1).map(|(_, token)| token);
            statement.read(self, previous, token, next);
        }
        if !empty {
            found.push(script[start..].trim());
        }
        found
    }
}

impl Statement {
    // Whether a `;` belongs to the statement instead of ending it.
    fn is_open(&self) -> bool {
        self.parentheses > 0 || !self.blocks.is_empty()
    }

    fn read(
        &mut self,
        dialect: SqlDialect,
        previous: Option<&Token>,
        token: &Token,
        next: Option<&Token>,
    ) {
        let word = match token {
            Token::Open => {
                self.parentheses += 1;
                return;
            }
            Token::Close => {
                self.parentheses = self.parentheses.saturating_sub(1);
                return;
            }
            Token::Word(word) => word.as_str(),
            _ => return,
        };
        let first = self.first.get_or_insert_with(|| word.to_owned()).as_str();
        // No block starts or ends inside parentheses, except a whole `CASE`.
        // After a dot it is a name, such as `NEW.end`.
        if self.parentheses > 0 || previous == Some(&Token::Symbol('.')) {
            return;
        }
        if !self.has_body {
            self.has_body = match dialect {
                SqlDialect::Postgres => {
                    first == "create" && matches!(word, "function" | "procedure")
                }
                SqlDialect::Sqlite => first == "create" && word == "trigger",
                SqlDialect::Mysql => {
                    matches!(first, "create" | "alter")
                        && matches!(word, "function" | "procedure" | "trigger" | "event")
                }
            };
            return;
        }
        let mysql = dialect == SqlDialect::Mysql;
        let calls = next == Some(&Token::Open);
        let next = match next {
            Some(Token::Word(word)) => word.as_str(),
            _ => "",
        };
        let after_end = matches!(previous, Some(Token::Word(word)) if word == "end");
        match word {
            // PostgreSQL only has blocks in the standard syntax; other bodies
            // are strings.
            "begin" if dialect != SqlDialect::Postgres || next == "atomic" => {
                self.blocks.push(Block::Begin);
            }
            "end" => self.close(if mysql { next } else { "" }),
            // The rest of `END CASE`, `END LOOP` and so on.
            "case" | "loop" | "while" | "repeat" if mysql && after_end => {}
            "case" => self.blocks.push(Block::Case),
            "loop" | "while" if mysql => self.blocks.push(Block::Loop),
            // `REPEAT(..)` is the function.
            "repeat" if mysql && !calls => self.blocks.push(Block::Loop),
            _ if !mysql => {}
            "elseif" => self.continues_if = true,
            // `IF` is also a function and part of `IF EXISTS`, but only the
            // statement has a `THEN`. That of a `CASE` is not told apart, which
            // is harmless because the `CASE` is still open.
            "then" => {
                let continues = std::mem::take(&mut self.continues_if);
                if !continues && self.blocks.last() != Some(&Block::Case) {
                    self.blocks.push(Block::If);
                }
            }
            _ => {}
        }
    }

    // Closes the block that `END` and the word after it refer to.
    fn close(&mut self, next: &str) {
        let closes = match next {
            "if" => Some(Block::If),
            "loop" | "while" | "repeat" => Some(Block::Loop),
            _ => None,
        };
        if closes.is_none() || closes == self.blocks.last().copied() {
            self.blocks.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{
        Destructive,
        SqlDialect::{Mysql, Postgres, Sqlite},
        Value,
    };

    #[test]
    fn finds_every_destructive_statement() {
        let script = "START TRANSACTION; UPDATE t SET a = 1; SELECT 1; DROP TABLE t";
        let found: Vec<_> = Mysql
            .destructive_statements(script)
            .into_iter()
            .map(|statement| (statement.index, statement.reason))
            .collect();
        assert_eq!(found, [(1, Destructive::UpdateAll), (3, Destructive::Drop)]);
    }

    #[test]
    fn each_statement_gets_its_own_parameters() {
        let values = BTreeMap::from([
            ("a".to_owned(), "1".to_owned()),
            ("b".to_owned(), "2; DROP TABLE t".to_owned()),
        ]);
        let bound = Postgres
            .bind_script("SELECT :a; SELECT :b, :a; SELECT 3", &values)
            .unwrap();
        let [one, two, three] = bound.as_slice() else {
            panic!("{bound:?}");
        };
        assert_eq!((one.sql.as_str(), one.params.len()), ("SELECT $1", 1));
        assert_eq!(two.sql, "SELECT $1, $2");
        assert_eq!(two.params[0], Value::Text("2; DROP TABLE t".into()));
        assert!(three.params.is_empty());
        for script in ["SELECT 1; SELECT :missing", " ; -- nothing"] {
            assert!(Postgres.bind_script(script, &values).is_err(), "{script}");
        }
        let delimiter = "DROP TABLE t; DELIMITER //\nCREATE PROCEDURE p() BEGIN END//";
        assert!(Mysql.bind_script(delimiter, &values).is_err());
    }

    #[test]
    fn splits_a_script_with_a_transaction() {
        // From issue #230. A comment holds a `;` and a quote.
        let script = "START TRANSACTION;
-- 1. Push all ids out of the way (collision-proof)
UPDATE c SET id = id + 10000 ORDER BY id;   -- above max(id); check the column type's range
-- 2. Assign contiguous numbers
UPDATE c t
JOIN (
  SELECT id, ROW_NUMBER() OVER (ORDER BY id) AS rn
  FROM c
) r ON r.id = t.id
SET t.id = r.rn;
COMMIT;
ALTER TABLE c AUTO_INCREMENT = 1;";
        let found = Mysql.statements(script);
        let keywords: Vec<_> = found.iter().map(|sql| Mysql.first_keyword(sql)).collect();
        assert_eq!(
            keywords,
            ["start", "update", "update", "commit", "alter"],
            "{found:#?}"
        );
        assert!(found[2].ends_with("SET t.id = r.rn"));
        assert_eq!(found[4], "ALTER TABLE c AUTO_INCREMENT = 1");
    }

    #[test]
    fn leaves_out_what_has_no_statement() {
        for dialect in [Postgres, Sqlite, Mysql] {
            assert_eq!(
                dialect.statements(" ;; SELECT 1 ;\n/* a; b */; -- c;\n ; SELECT 2 -- d;\n"),
                ["SELECT 1", "SELECT 2 -- d;"]
            );
            assert!(dialect.statements("-- only a comment;").is_empty());
            assert!(dialect.statements("").is_empty());
            // What is not SQL is kept, so the database reports it.
            assert_eq!(dialect.statements("SELECT 1; ?"), ["SELECT 1", "?"]);
        }
        assert_eq!(Mysql.statements("# a;\nSELECT 1").len(), 1);
        assert_eq!(Mysql.statements("/*!50000 SELECT 1 */;").len(), 1);
    }

    #[test]
    fn ignores_semicolons_in_quotes() {
        let cases = [
            (Postgres, "SELECT 'a;''b;', \"c;\", E'\\';', $x$ ; $$ ; $x$"),
            (Postgres, "DO $$ BEGIN DELETE FROM t; END $$"),
            (Postgres, "SELECT 1 /* a; /* b; */ c; */"),
            (Sqlite, "SELECT 'a;', \"b;\", `c;`, [d;]"),
            (Mysql, "SELECT 'it\\'s;', \"a\\\";\", `b``;`"),
            // Left open, so the database rejects it as a whole.
            (Mysql, "SELECT 'a; DELETE FROM t; SELECT 1"),
        ];
        for (dialect, sql) in cases {
            assert_eq!(dialect.statements(sql), [sql]);
        }
        // Backslashes are plain text here.
        assert_eq!(Postgres.statements("SELECT '\\'; SELECT 1").len(), 2);
        assert_eq!(Sqlite.statements("SELECT '\\'; SELECT 1").len(), 2);
    }

    #[test]
    fn keeps_bodies_whole() {
        let cases = [
            (
                Postgres,
                "CREATE OR REPLACE FUNCTION f(a int) RETURNS int BEGIN ATOMIC
                 SELECT CASE WHEN a > 1 THEN 1 END; SELECT 2; END",
            ),
            (
                Postgres,
                "CREATE RULE r AS ON INSERT TO t DO (DELETE FROM a; DELETE FROM b)",
            ),
            (
                Sqlite,
                "CREATE TEMP TRIGGER IF NOT EXISTS g AFTER UPDATE ON t BEGIN
                 UPDATE t SET a = CASE WHEN NEW.end THEN 1 ELSE 2 END; DELETE FROM u; END",
            ),
            (
                Mysql,
                "CREATE DEFINER=`a`@`%` PROCEDURE p(IN n INT) x: BEGIN
                 DECLARE i INT DEFAULT IF(n > 1, 1, 2);
                 DECLARE EXIT HANDLER FOR SQLEXCEPTION BEGIN ROLLBACK; END;
                 IF (n > 1) THEN SELECT 1; ELSEIF n = 0 THEN SELECT 2; ELSE SELECT 3; END IF;
                 CASE n WHEN 1 THEN IF i THEN SELECT 1; END IF; ELSE SELECT 2; END CASE;
                 WHILE i < 3 DO SET i = i + 1; END WHILE;
                 l: LOOP LEAVE l; END LOOP l;
                 REPEAT SET i = LENGTH(REPEAT('a', i)); UNTIL i > 9 END REPEAT;
                 DROP TABLE IF EXISTS u; END x",
            ),
            // Without `BEGIN`.
            (
                Mysql,
                "CREATE TRIGGER g BEFORE INSERT ON t FOR EACH ROW
                 IF NEW.a THEN IF NEW.b THEN SET NEW.a = 1; END IF; SET NEW.b = 2; END IF",
            ),
            (
                Mysql,
                "CREATE PROCEDURE p() WHILE TRUE DO SELECT 1; END WHILE",
            ),
            (Mysql, "ALTER EVENT e DO BEGIN SELECT 1; SELECT 2; END"),
        ];
        for (dialect, sql) in cases {
            let script = format!("SELECT 0; {sql}; DELETE FROM t;");
            assert_eq!(
                dialect.statements(&script),
                ["SELECT 0", sql, "DELETE FROM t"]
            );
        }
    }

    #[test]
    fn begin_and_end_of_a_transaction_split() {
        for dialect in [Postgres, Sqlite] {
            assert_eq!(
                dialect.statements("BEGIN; DELETE FROM t; END; SELECT 1"),
                ["BEGIN", "DELETE FROM t", "END", "SELECT 1"]
            );
        }
        let drops = "BEGIN; DROP PROCEDURE IF EXISTS p; DROP TRIGGER g; COMMIT";
        assert_eq!(Mysql.statements(drops).len(), 4);
        let simple = "CREATE PROCEDURE p() SELECT IF(1, 2, 3); SELECT 1";
        assert_eq!(Mysql.statements(simple).len(), 2);
    }
}
