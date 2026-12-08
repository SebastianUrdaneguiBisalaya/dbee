//! Browsing the keys of a database with `SCAN`, which, unlike `KEYS`, does not
//! stall the server on a large database.

use std::collections::HashSet;
use ts_rs::TS;

use dbee_core::{ExecutionContext, Result, Value};
use redis::aio::MultiplexedConnection;
use serde::Serialize;

use crate::{RedisDriver, driver::connection_error};

// Bounds the work of one page when few keys match the pattern.
const MAX_ROUNDS: u32 = 100;

/// The data type of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum KeyKind {
    /// A string.
    String,
    /// A list.
    List,
    /// A set.
    Set,
    /// A sorted set.
    SortedSet,
    /// A hash.
    Hash,
    /// A stream.
    Stream,
    /// A type of a module, such as JSON.
    Other,
}

/// One key of a database.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct KeyEntry {
    /// [`Value::Text`], or [`Value::Bytes`] for a name that is not UTF-8.
    pub name: Value,
    /// Its data type.
    pub kind: KeyKind,
}

/// Part of the keys of a database.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct KeyPage {
    /// Keys in no particular order. A page can be empty before the last one,
    /// and a key can appear again on a later page if the database changes.
    pub keys: Vec<KeyEntry>,
    /// Pass it to get the next page. `None` when there are no more keys. It is
    /// text so the interface keeps all its digits.
    pub cursor: Option<String>,
}

impl RedisDriver {
    /// Largest number of keys that can be asked for at once.
    pub const MAX_SCAN: u32 = 1_000;

    /// Reads the next keys, starting over when `cursor` is `None`.
    ///
    /// `pattern` is a Redis glob such as `user:*`; without one every key
    /// matches. About `limit` keys are returned, at most [`Self::MAX_SCAN`]
    /// plus what the server adds to its last answer.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](dbee_core::Error::InvalidInput) for a
    /// cursor not given by a previous page, [`Error::Query`] if the server
    /// refuses, [`Error::Cancelled`] or [`Error::Timeout`].
    ///
    /// [`Error::Query`]: dbee_core::Error::Query
    /// [`Error::Cancelled`]: dbee_core::Error::Cancelled
    /// [`Error::Timeout`]: dbee_core::Error::Timeout
    pub async fn scan_keys(
        &self,
        pattern: Option<&str>,
        cursor: Option<&str>,
        limit: u32,
        context: &ExecutionContext,
    ) -> Result<KeyPage> {
        let cursor = match cursor {
            None => 0,
            Some(text) => text.parse().map_err(|_| dbee_core::Error::InvalidInput {
                message: "invalid cursor".into(),
            })?,
        };
        let mut connection = self.connection().await?;
        let limit = limit.clamp(1, Self::MAX_SCAN);
        context
            .run(read_page(&mut connection, pattern, cursor, limit))
            .await
    }
}

async fn read_page(
    connection: &mut MultiplexedConnection,
    pattern: Option<&str>,
    mut cursor: u64,
    limit: u32,
) -> Result<KeyPage> {
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for _ in 0..MAX_ROUNDS {
        let mut scan = redis::cmd("SCAN");
        scan.arg(cursor).arg("COUNT").arg(limit);
        if let Some(pattern) = pattern {
            scan.arg("MATCH").arg(pattern);
        }
        let (next, found): (u64, Vec<Vec<u8>>) = scan
            .query_async(connection)
            .await
            .map_err(connection_error)?;
        // The server may report a key twice.
        names.extend(found.into_iter().filter(|name| seen.insert(name.clone())));
        cursor = next;
        if cursor == 0 || names.len() >= limit as usize {
            break;
        }
    }
    Ok(KeyPage {
        keys: with_kinds(connection, names).await?,
        cursor: (cursor != 0).then(|| cursor.to_string()),
    })
}

async fn with_kinds(
    connection: &mut MultiplexedConnection,
    names: Vec<Vec<u8>>,
) -> Result<Vec<KeyEntry>> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let mut pipeline = redis::pipe();
    for name in &names {
        pipeline.cmd("TYPE").arg(name);
    }
    let kinds: Vec<String> = pipeline
        .query_async(connection)
        .await
        .map_err(connection_error)?;
    Ok(names
        .into_iter()
        .zip(kinds)
        .filter_map(|(name, kind)| {
            let kind = match kind.as_str() {
                // Removed or expired since the scan.
                "none" => return None,
                "string" => KeyKind::String,
                "list" => KeyKind::List,
                "set" => KeyKind::Set,
                "zset" => KeyKind::SortedSet,
                "hash" => KeyKind::Hash,
                "stream" => KeyKind::Stream,
                _ => KeyKind::Other,
            };
            let name = String::from_utf8(name)
                .map_or_else(|error| Value::Bytes(error.into_bytes()), Value::Text);
            Some(KeyEntry { name, kind })
        })
        .collect())
}

// These need the servers from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Error, ExecutionContext, Value};

    use super::{KeyEntry, KeyKind};
    use crate::{RedisConnector, RedisDriver};

    // A database of its own, so emptying it affects no other test.
    async fn connect(user: Option<&str>, password: &str) -> RedisDriver {
        let params = ConnectionParams::Redis {
            host: "localhost".into(),
            port: 56379,
            database: 5,
            user: user.map(Into::into),
            tls: false,
            root_certificate: None,
        };
        RedisConnector::new(&params, Some(&password.into()), false)
            .unwrap()
            .connect(&ExecutionContext::default())
            .await
            .unwrap()
    }

    async fn send(driver: &RedisDriver, parts: &[&[u8]]) {
        let mut command = redis::Cmd::new();
        for part in parts {
            command.arg(*part);
        }
        let mut connection = driver.connection().await.unwrap();
        command.query_async::<()>(&mut connection).await.unwrap();
    }

    // Follows the cursor to the end.
    async fn all(driver: &RedisDriver, pattern: Option<&str>, limit: u32) -> (Vec<KeyEntry>, u32) {
        let context = ExecutionContext::default();
        let (mut keys, mut cursor, mut pages) = (Vec::new(), None::<String>, 0);
        loop {
            let page = driver
                .scan_keys(pattern, cursor.as_deref(), limit, &context)
                .await
                .unwrap();
            keys.extend(page.keys);
            pages += 1;
            cursor = page.cursor;
            if cursor.is_none() {
                return (keys, pages);
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn scans_incrementally_searches_and_never_uses_keys() {
        let admin = connect(None, "dbee").await;
        send(&admin, &[b"FLUSHDB"]).await;
        for index in 0..300 {
            send(&admin, &[b"SET", format!("item:{index}").as_bytes(), b"x"]).await;
        }
        for command in [
            &[b"RPUSH".as_slice(), b"a:list", b"1"][..],
            &[b"SADD", b"a:set", b"1"],
            &[b"ZADD", b"a:zset", b"1", b"m"],
            &[b"HSET", b"a:hash", b"f", b"v"],
            &[b"XADD", b"a:stream", b"*", b"f", b"v"],
            &[b"SET", b"a:\xff", b"x"],
        ] {
            send(&admin, command).await;
        }
        // A user that is not allowed to run `KEYS`.
        send(
            &admin,
            &[
                b"ACL", b"SETUSER", b"scanner", b"reset", b"on", b">pw", b"~*", b"+@all", b"-keys",
            ],
        )
        .await;
        let driver = connect(Some("scanner"), "pw").await;

        let (keys, pages) = all(&driver, None, 50).await;
        assert!(pages > 1);
        let mut names: Vec<_> = keys.iter().map(|key| format!("{:?}", key.name)).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 306);

        let (mut found, _) = all(&driver, Some("a:*"), 10).await;
        found.sort_by_key(|key| format!("{:?}", key.name));
        let expected = [
            (Value::Bytes(b"a:\xff".to_vec()), KeyKind::String),
            (Value::Text("a:hash".into()), KeyKind::Hash),
            (Value::Text("a:list".into()), KeyKind::List),
            (Value::Text("a:set".into()), KeyKind::Set),
            (Value::Text("a:stream".into()), KeyKind::Stream),
            (Value::Text("a:zset".into()), KeyKind::SortedSet),
        ]
        .map(|(name, kind)| KeyEntry { name, kind });
        assert_eq!(found, expected);

        let context = ExecutionContext::default();
        let forged = driver.scan_keys(None, Some("x"), 10, &context).await;
        assert!(matches!(forged, Err(Error::InvalidInput { .. })));
        send(&admin, &[b"ACL", b"DELUSER", b"scanner"]).await;
        send(&admin, &[b"FLUSHDB"]).await;
    }
}
