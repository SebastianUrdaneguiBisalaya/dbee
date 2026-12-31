//! Recognizes credentials typed into statements.

// Words that, next to a quoted value, mean the statement sets or compares a secret.
const SECRET_WORDS: &[&str] = &["password", "passwd", "pwd", "secret", "token"];

/// Whether `statement` seems to carry a credential, so that it is never written
/// down. This is a best effort, not a guarantee.
pub fn carries_credentials(statement: &str) -> bool {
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
