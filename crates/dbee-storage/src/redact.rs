//! Keeps credentials typed into statements out of the history.

// Words that, next to a quoted value, mean the statement sets or compares a secret.
const SECRET_WORDS: &[&str] = &["password", "passwd", "pwd", "secret", "token"];

/// Returns the text that may be stored for `statement`.
///
/// A statement that seems to carry a credential is dropped except for its first
/// word. Removing only the value would need a full parser, and a mistake there
/// would leak it. This is a best effort, not a guarantee.
pub(crate) fn redact(statement: &str) -> String {
    if !carries_credentials(statement) {
        return statement.to_owned();
    }
    let verb: String = statement
        .trim_start()
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    format!("{verb} [redacted: contains credentials]")
        .trim_start()
        .to_owned()
}

/// Returns the text that may be stored for a Markdown message: the statements in
/// its code blocks are redacted, and the rest is kept as it was written.
pub(crate) fn redact_blocks(text: &str) -> String {
    const FENCE: &str = "```";
    let (mut kept, mut block) = (String::new(), None::<String>);
    for line in text.split_inclusive('\n') {
        let fence = line.trim_start().starts_with(FENCE);
        match &mut block {
            None => {
                kept.push_str(line);
                if fence {
                    block = Some(String::new());
                }
            }
            Some(statement) if fence => {
                let stored = redact(statement);
                kept.push_str(&stored);
                if !stored.ends_with('\n') && !stored.is_empty() {
                    kept.push('\n');
                }
                kept.push_str(line);
                block = None;
            }
            Some(statement) => statement.push_str(line),
        }
    }
    // An answer that was cut leaves its block open.
    if let Some(statement) = block {
        kept.push_str(&redact(&statement));
    }
    kept
}

fn carries_credentials(statement: &str) -> bool {
    let lower = statement.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .collect();
    let has = |wanted: &str| words.contains(&wanted);

    // Redis commands take secrets as bare arguments.
    let redis = matches!(words.first(), Some(&"auth"))
        || (matches!(words.first(), Some(&("hello" | "migrate"))) && (has("auth") || has("auth2")))
        || has("requirepass")
        || has("masterauth")
        || (has("acl") && has("setuser"))
        // Such as `tls-key-file-pass` and Sentinel's `auth-pass`.
        || ((has("config") || has("sentinel")) && has("pass"))
        // Escapes could spell any of the names above.
        || (matches!(words.first(), Some(&("config" | "acl"))) && lower.contains("\\x"));

    // MySQL also quotes strings with `"`.
    let quoted = lower.contains(['\'', '"', '$']);
    let sql = quoted
        && (words.iter().any(|word| {
            word.contains("api_key") || word.split('_').any(|part| SECRET_WORDS.contains(&part))
        }) || (has("identified") && has("by")));

    // A URL with a password, such as a foreign server or dblink target.
    let url = lower.split("://").skip(1).any(|rest| {
        rest.split(|c: char| c == '/' || c == '\'' || c.is_whitespace())
            .next()
            .and_then(|authority| authority.rsplit_once('@'))
            .is_some_and(|(login, _)| login.contains(':'))
    });

    redis || sql || url
}

#[cfg(test)]
mod tests {
    #[test]
    fn redis_commands_with_passwords_are_hidden() {
        for command in [
            "AUTH hunter2",
            r#""AUTH" admin hunter2"#,
            "HELLO 3 AUTH admin hunter2",
            "MIGRATE host 6379 k 0 10 AUTH2 admin hunter2",
            "ACL SETUSER ana on >hunter2",
            "CONFIG SET requirepass hunter2",
            r#"config set "masterauth" hunter2"#,
            "CONFIG SET tls-key-file-pass hunter2",
            "SENTINEL SET main auth-pass hunter2",
            r#"CONFIG SET "require\x70ass" hunter2"#,
        ] {
            assert!(!super::redact(command).contains("hunter2"), "{command}");
        }
        assert_eq!(super::redact("SET user:1 ana"), "SET user:1 ana");
    }

    use super::redact;

    #[test]
    fn credentials_are_removed() {
        for statement in [
            "ALTER ROLE ana WITH PASSWORD 'hunter2'",
            "create user ana password $$hunter2$$",
            "UPDATE users SET password_confirmation = 'hunter2'",
            "INSERT INTO k (api_key) VALUES ('hunter2')",
            "SELECT dblink('postgres://ana:hunter2@host/db', 'select 1')",
            "SELECT dblink('host=x password=hunter2', 'select 1')",
            r#"CREATE USER ana IDENTIFIED BY "hunter2""#,
            r#"SET PASSWORD = "hunter2""#,
            r#"INSERT INTO k (api_key) VALUES ("hunter2")"#,
            "AUTH ana hunter2",
            "HELLO 3 AUTH ana hunter2",
            "CONFIG SET requirepass hunter2",
            "ACL SETUSER ana on >hunter2",
        ] {
            let stored = redact(statement);
            assert!(!stored.contains("hunter2"), "{statement} -> {stored}");
        }
    }

    #[test]
    fn only_code_blocks_of_a_message_are_redacted() {
        use super::redact_blocks;
        let message = "The password is 'x':\n```sql\nSELECT 1;\n\n```\n  ```\nSELECT 2\n  ```\nok";
        assert_eq!(redact_blocks(message), message);
        assert_eq!(
            redact_blocks("a\n```sql\nSET PASSWORD = 'hunter2';\nSELECT 1\n```\nb"),
            "a\n```sql\nSET [redacted: contains credentials]\n```\nb"
        );
        assert!(!redact_blocks("```\nSET PASSWORD = 'hunter2'").contains("hunter2"));
    }

    #[test]
    fn ordinary_statements_are_kept() {
        for statement in [
            "SELECT password_hash FROM users",
            "SELECT * FROM users WHERE email = 'a@b.com'",
            "SET user:1:name ana",
        ] {
            assert_eq!(redact(statement), statement);
        }
    }
}
