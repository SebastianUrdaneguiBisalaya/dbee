//! Splits a script into its statements.
//!
//! It reads the SQL as the check for destructive statements does, so both agree
//! on where one ends. When in doubt it keeps the text together: the databases
//! reject several statements sent as one, so nothing runs unnoticed.

use crate::{
    SqlDialect,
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

impl SqlDialect {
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
    use crate::SqlDialect::{Mysql, Postgres, Sqlite};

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
