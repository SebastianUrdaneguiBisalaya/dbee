//! Changing values. An edit that replaces or removes data only applies while it
//! still holds what was loaded, checked atomically on the server.

use std::time::{SystemTime, UNIX_EPOCH};
use ts_rs::TS;

use dbee_core::{Error, ExecutionContext, Result, Value};
use redis::Cmd;
use serde::Deserialize;

use crate::{
    HashEntry, RedisDriver,
    driver::connection_error,
    values::{bytes, is_entry_id},
};

/// The first content of a key to create.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NewValue {
    /// A string.
    String {
        /// Its content.
        value: Value,
    },
    /// A hash with one field.
    Hash {
        /// Field name.
        field: Value,
        /// Its value.
        value: Value,
    },
    /// A list with one element.
    List {
        /// The element.
        value: Value,
    },
    /// A set with one member.
    Set {
        /// The member.
        member: Value,
    },
    /// A sorted set with one member.
    SortedSet {
        /// The member.
        member: Value,
        /// Its score, a [`Value::Float`].
        score: Value,
    },
    /// A stream with one entry.
    Stream {
        /// Fields of the entry, at least one.
        fields: Vec<HashEntry>,
    },
}

/// One change to the value of a key. Where `expected` is `None`, there must be
/// nothing yet.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ValueEdit {
    /// Writes a string, keeping its expiration.
    SetString {
        /// The whole string as loaded.
        expected: Option<Value>,
        /// The new string.
        value: Value,
    },
    /// Writes a field of a hash.
    SetField {
        /// Field name.
        field: Value,
        /// Its value as loaded.
        expected: Option<Value>,
        /// The new value.
        value: Value,
    },
    /// Removes a field of a hash.
    RemoveField {
        /// Field name.
        field: Value,
        /// Its value as loaded.
        expected: Value,
    },
    /// Adds an element to one end of a list.
    PushItem {
        /// The element.
        value: Value,
        /// At the start instead of the end.
        front: bool,
    },
    /// Replaces an element of a list.
    SetItem {
        /// Position, starting at 0.
        index: u64,
        /// The element as loaded.
        expected: Value,
        /// The new element.
        value: Value,
    },
    /// Removes an element of a list.
    RemoveItem {
        /// Position, starting at 0.
        index: u64,
        /// The element as loaded.
        expected: Value,
    },
    /// Adds a member to a set.
    AddMember {
        /// The member.
        member: Value,
    },
    /// Removes a member of a set.
    RemoveMember {
        /// The member.
        member: Value,
    },
    /// Adds a member to a sorted set or changes its score.
    SetScore {
        /// The member.
        member: Value,
        /// Its score as loaded.
        expected: Option<Value>,
        /// The new score, a [`Value::Float`].
        score: Value,
    },
    /// Removes a member of a sorted set.
    RemoveScored {
        /// The member.
        member: Value,
    },
    /// Appends an entry to a stream, with an ID chosen by the server.
    AddEntry {
        /// At least one.
        fields: Vec<HashEntry>,
    },
    /// Removes an entry of a stream.
    RemoveEntry {
        /// Its ID.
        id: String,
    },
}

// Each script answers 0, changing nothing, if the data is not as expected.
// A missing value reads as `false`; ARGV[1] is '0' when none is expected.
const SET_STRING: &str = "
    local now = redis.call('GET', KEYS[1])
    if now ~= (ARGV[1] == '1' and ARGV[2]) then return 0 end
    redis.call('SET', KEYS[1], ARGV[3], 'KEEPTTL')
    return 1";
const SET_FIELD: &str = "
    local now = redis.call('HGET', KEYS[1], ARGV[4])
    if now ~= (ARGV[1] == '1' and ARGV[2]) then return 0 end
    redis.call('HSET', KEYS[1], ARGV[4], ARGV[3])
    return 1";
const REMOVE_FIELD: &str = "
    if redis.call('HGET', KEYS[1], ARGV[2]) ~= ARGV[1] then return 0 end
    return redis.call('HDEL', KEYS[1], ARGV[2])";
const SET_ITEM: &str = "
    if redis.call('LINDEX', KEYS[1], ARGV[1]) ~= ARGV[2] then return 0 end
    redis.call('LSET', KEYS[1], ARGV[1], ARGV[3])
    return 1";
// Lists cannot remove by position, so the element is marked and then removed.
const REMOVE_ITEM: &str = "
    if redis.call('LINDEX', KEYS[1], ARGV[1]) ~= ARGV[2] then return 0 end
    redis.call('LSET', KEYS[1], ARGV[1], ARGV[3])
    return redis.call('LREM', KEYS[1], 1, ARGV[3])";
const SET_SCORE: &str = "
    local now = redis.call('ZSCORE', KEYS[1], ARGV[4])
    if ARGV[1] == '0' then
        if now then return 0 end
    elseif not now or tonumber(now) ~= tonumber(ARGV[2]) then
        return 0
    end
    redis.call('ZADD', KEYS[1], ARGV[3], ARGV[4])
    return 1";

// `XADD` answers the new ID, but an edit answers a count.
const ADD_ENTRY: &str = "
    redis.call('XADD', KEYS[1], '*', unpack(ARGV))
    return 1";
// ARGV is the command that writes the first content, without the key.
const CREATE: &str = "
    if redis.call('EXISTS', KEYS[1]) == 1 then return 0 end
    redis.call(ARGV[1], KEYS[1], unpack(ARGV, 2))
    return 1";

impl RedisDriver {
    /// Applies one edit to `key`, creating it when adding to a missing one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReadOnly`] on a read-only connection,
    /// [`Error::RowMismatch`] if the data is no longer as expected,
    /// [`Error::Query`] if the key holds another type or the server refuses,
    /// and [`Error::Cancelled`] or [`Error::Timeout`], after which the edit may
    /// still have been applied.
    pub async fn edit_value(
        &self,
        key: &Value,
        edit: &ValueEdit,
        context: &ExecutionContext,
    ) -> Result<()> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let changed = self.count(&command(bytes(key)?, edit)?, context).await?;
        // Additions answer 0 when the member was already there, which is fine.
        let idempotent = matches!(edit, ValueEdit::AddMember { .. });
        if changed == 0 && !idempotent {
            return Err(Error::RowMismatch);
        }
        Ok(())
    }

    /// Creates `key` with its first content, never touching an existing one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReadOnly`] on a read-only connection,
    /// [`Error::RowMismatch`] if the key already exists,
    /// [`Error::InvalidInput`] for a stream entry without fields,
    /// [`Error::Query`] if the server refuses, and [`Error::Cancelled`] or
    /// [`Error::Timeout`], after which the key may still have been created.
    pub async fn create_key(
        &self,
        key: &Value,
        value: &NewValue,
        context: &ExecutionContext,
    ) -> Result<()> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let mut command = redis::cmd("EVAL");
        command.arg(CREATE).arg(1).arg(bytes(key)?);
        match value {
            NewValue::String { value } => {
                command.arg("SET").arg(bytes(value)?);
            }
            NewValue::Hash { field, value } => {
                command.arg("HSET").arg(bytes(field)?).arg(bytes(value)?);
            }
            NewValue::List { value } => {
                command.arg("RPUSH").arg(bytes(value)?);
            }
            NewValue::Set { member } => {
                command.arg("SADD").arg(bytes(member)?);
            }
            NewValue::SortedSet { member, score } => {
                command.arg("ZADD").arg(number(score)?).arg(bytes(member)?);
            }
            NewValue::Stream { fields } => {
                command.arg("XADD").arg("*");
                entry(&mut command, fields)?;
            }
        }
        match self.count(&command, context).await? {
            0 => Err(Error::RowMismatch),
            _ => Ok(()),
        }
    }

    /// Deletes `key` and everything in it. The server frees it in background.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReadOnly`] on a read-only connection,
    /// [`Error::RowMismatch`] if the key does not exist, [`Error::Query`] if
    /// the server refuses, and [`Error::Cancelled`] or [`Error::Timeout`],
    /// after which the key may still have been deleted.
    pub async fn delete_key(&self, key: &Value, context: &ExecutionContext) -> Result<()> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let mut command = redis::cmd("UNLINK");
        command.arg(bytes(key)?);
        match self.count(&command, context).await? {
            0 => Err(Error::RowMismatch),
            _ => Ok(()),
        }
    }

    async fn count(&self, command: &Cmd, context: &ExecutionContext) -> Result<i64> {
        let mut connection = self.connection().await?;
        context
            .run(async {
                command
                    .query_async(&mut connection)
                    .await
                    .map_err(connection_error)
            })
            .await
    }
}

// Appends the fields and values of a stream entry.
fn entry(command: &mut Cmd, fields: &[HashEntry]) -> Result<()> {
    if fields.is_empty() {
        return Err(Error::InvalidInput {
            message: "an entry needs at least one field".into(),
        });
    }
    for HashEntry { field, value } in fields {
        command.arg(bytes(field)?).arg(bytes(value)?);
    }
    Ok(())
}

fn command(key: &[u8], edit: &ValueEdit) -> Result<Cmd> {
    let script = |source: &str| {
        let mut command = redis::cmd("EVAL");
        command.arg(source).arg(1).arg(key);
        command
    };
    let plain = |name: &str| {
        let mut command = redis::cmd(name);
        command.arg(key);
        command
    };
    // Whether a value is expected, and which.
    let expect = |command: &mut Cmd, expected: Option<&[u8]>| {
        command
            .arg(if expected.is_some() { "1" } else { "0" })
            .arg(expected.unwrap_or_default());
    };
    Ok(match edit {
        ValueEdit::SetString { expected, value } => {
            let mut command = script(SET_STRING);
            expect(&mut command, expected.as_ref().map(bytes).transpose()?);
            command.arg(bytes(value)?);
            command
        }
        ValueEdit::SetField {
            field,
            expected,
            value,
        } => {
            let mut command = script(SET_FIELD);
            expect(&mut command, expected.as_ref().map(bytes).transpose()?);
            command.arg(bytes(value)?).arg(bytes(field)?);
            command
        }
        ValueEdit::RemoveField { field, expected } => {
            let mut command = script(REMOVE_FIELD);
            command.arg(bytes(expected)?).arg(bytes(field)?);
            command
        }
        ValueEdit::PushItem { value, front } => {
            let mut command = plain(if *front { "LPUSH" } else { "RPUSH" });
            command.arg(bytes(value)?);
            command
        }
        ValueEdit::SetItem {
            index,
            expected,
            value,
        } => {
            let mut command = script(SET_ITEM);
            command.arg(index).arg(bytes(expected)?).arg(bytes(value)?);
            command
        }
        ValueEdit::RemoveItem { index, expected } => {
            // Unlikely to be an element of the list already.
            let moment = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            let mark = format!("dbee-removed-{}", moment.as_nanos());
            let mut command = script(REMOVE_ITEM);
            command.arg(index).arg(bytes(expected)?).arg(mark);
            command
        }
        ValueEdit::AddMember { member } => {
            let mut command = plain("SADD");
            command.arg(bytes(member)?);
            command
        }
        ValueEdit::RemoveMember { member } => {
            let mut command = plain("SREM");
            command.arg(bytes(member)?);
            command
        }
        ValueEdit::SetScore {
            member,
            expected,
            score,
        } => {
            let mut command = script(SET_SCORE);
            command.arg(if expected.is_some() { "1" } else { "0" });
            command.arg(expected.as_ref().map(number).transpose()?.unwrap_or(0.0));
            command.arg(number(score)?).arg(bytes(member)?);
            command
        }
        ValueEdit::RemoveScored { member } => {
            let mut command = plain("ZREM");
            command.arg(bytes(member)?);
            command
        }
        ValueEdit::AddEntry { fields } => {
            let mut command = script(ADD_ENTRY);
            entry(&mut command, fields)?;
            command
        }
        ValueEdit::RemoveEntry { id } => {
            // `XDEL` would take several IDs or a partial one.
            if !is_entry_id(id) {
                return Err(Error::InvalidInput {
                    message: "invalid entry ID".into(),
                });
            }
            let mut command = plain("XDEL");
            command.arg(id);
            command
        }
    })
}

fn number(value: &Value) -> Result<f64> {
    match value {
        Value::Float(number) if !number.is_nan() => Ok(*number),
        _ => Err(Error::InvalidInput {
            message: "a score is a number".into(),
        }),
    }
}

// These need the servers from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Error, ExecutionContext, Value};

    use super::ValueEdit;
    use crate::{Content, HashEntry, NewValue, RedisConnector, RedisDriver, ScoredMember};

    // A database of its own, so emptying it affects no other test.
    async fn connect(read_only: bool) -> RedisDriver {
        let params = ConnectionParams::Redis {
            host: "localhost".into(),
            port: 56379,
            database: 6,
            user: None,
            tls: false,
            root_certificate: None,
        };
        RedisConnector::new(&params, Some(&"dbee".into()), read_only)
            .unwrap()
            .connect(&ExecutionContext::default())
            .await
            .unwrap()
    }

    fn text(value: &str) -> Value {
        Value::Text(value.into())
    }

    async fn edit(driver: &RedisDriver, key: &str, edit: ValueEdit) -> dbee_core::Result<()> {
        driver
            .edit_value(&text(key), &edit, &ExecutionContext::default())
            .await
    }

    // Every page of a value.
    async fn read(driver: &RedisDriver, key: &str, limit: u32) -> Vec<Content> {
        let context = ExecutionContext::default();
        let (mut pages, mut cursor) = (Vec::new(), None::<String>);
        loop {
            let Some(page) = driver
                .read_value(&text(key), cursor.as_deref(), limit, &context)
                .await
                .unwrap()
            else {
                return pages;
            };
            pages.push(page.content);
            cursor = page.cursor;
            if cursor.is_none() {
                return pages;
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn edits_the_five_types_and_refuses_stale_data() {
        let driver = connect(false).await;
        let mut connection = driver.connection().await.unwrap();
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
        let stale = |outcome: dbee_core::Result<()>| assert_eq!(outcome, Err(Error::RowMismatch));

        let create = ValueEdit::SetString {
            expected: None,
            value: text("one"),
        };
        edit(&driver, "s", create.clone()).await.unwrap();
        stale(edit(&driver, "s", create).await);
        redis::cmd("EXPIRE")
            .arg("s")
            .arg(1000)
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
        let change = ValueEdit::SetString {
            expected: Some(text("one")),
            value: Value::Bytes(vec![0, 255]),
        };
        edit(&driver, "s", change.clone()).await.unwrap();
        stale(edit(&driver, "s", change).await);
        let ttl: i64 = redis::cmd("TTL")
            .arg("s")
            .query_async(&mut connection)
            .await
            .unwrap();
        assert!(ttl > 0);
        assert_eq!(
            read(&driver, "s", 10).await,
            [Content::String {
                value: Value::Bytes(vec![0, 255])
            }]
        );

        let field = |expected: Option<&str>, value: &str| ValueEdit::SetField {
            field: text("f"),
            expected: expected.map(text),
            value: text(value),
        };
        edit(&driver, "h", field(None, "1")).await.unwrap();
        stale(edit(&driver, "h", field(None, "2")).await);
        edit(&driver, "h", field(Some("1"), "2")).await.unwrap();
        assert_eq!(
            read(&driver, "h", 10).await,
            [Content::Hash {
                entries: vec![HashEntry {
                    field: text("f"),
                    value: text("2")
                }]
            }]
        );
        let remove = |expected| ValueEdit::RemoveField {
            field: text("f"),
            expected: text(expected),
        };
        stale(edit(&driver, "h", remove("1")).await);
        edit(&driver, "h", remove("2")).await.unwrap();
        assert!(read(&driver, "h", 10).await.is_empty());

        for (value, front) in [("b", false), ("c", false), ("a", true), ("b", false)] {
            let push = ValueEdit::PushItem {
                value: text(value),
                front,
            };
            edit(&driver, "l", push).await.unwrap();
        }
        let replace = ValueEdit::SetItem {
            index: 2,
            expected: text("c"),
            value: text("C"),
        };
        edit(&driver, "l", replace.clone()).await.unwrap();
        stale(edit(&driver, "l", replace).await);
        // Removes the chosen "b", not the first one.
        let remove = ValueEdit::RemoveItem {
            index: 3,
            expected: text("b"),
        };
        edit(&driver, "l", remove.clone()).await.unwrap();
        stale(edit(&driver, "l", remove).await);
        let pages = read(&driver, "l", 2).await;
        assert_eq!(
            pages,
            [
                Content::List {
                    items: vec![text("a"), text("b")]
                },
                Content::List {
                    items: vec![text("C")]
                },
            ]
        );

        let add = ValueEdit::AddMember { member: text("m") };
        edit(&driver, "set", add.clone()).await.unwrap();
        edit(&driver, "set", add).await.unwrap();
        assert_eq!(
            read(&driver, "set", 10).await,
            [Content::Set {
                members: vec![text("m")]
            }]
        );
        let remove = ValueEdit::RemoveMember { member: text("m") };
        edit(&driver, "set", remove.clone()).await.unwrap();
        stale(edit(&driver, "set", remove).await);

        let score = |expected: Option<f64>, score: f64| ValueEdit::SetScore {
            member: text("m"),
            expected: expected.map(Value::Float),
            score: Value::Float(score),
        };
        edit(&driver, "z", score(None, f64::INFINITY))
            .await
            .unwrap();
        stale(edit(&driver, "z", score(None, 1.0)).await);
        edit(&driver, "z", score(Some(f64::INFINITY), 0.1))
            .await
            .unwrap();
        stale(edit(&driver, "z", score(Some(0.2), 1.0)).await);
        assert_eq!(
            read(&driver, "z", 10).await,
            [Content::SortedSet {
                members: vec![ScoredMember {
                    member: text("m"),
                    score: Value::Float(0.1)
                }]
            }]
        );
        let remove = ValueEdit::RemoveScored { member: text("m") };
        edit(&driver, "z", remove).await.unwrap();

        // An edit for another type changes nothing.
        let wrong = edit(&driver, "l", score(None, 1.0)).await;
        assert!(matches!(wrong, Err(Error::Query { .. })));

        let reader = connect(true).await;
        let write = ValueEdit::AddMember { member: text("x") };
        assert_eq!(edit(&reader, "set", write).await, Err(Error::ReadOnly));
        assert!(!read(&reader, "l", 10).await.is_empty());
        assert!(read(&reader, "set", 10).await.is_empty());

        // A long string arrives in pieces that never split a character.
        let long = "é".repeat(100_000);
        let write = ValueEdit::SetString {
            expected: None,
            value: Value::Text(long.clone()),
        };
        edit(&driver, "long", write).await.unwrap();
        let joined: String = read(&driver, "long", 10)
            .await
            .into_iter()
            .map(|page| match page {
                Content::String {
                    value: Value::Text(piece),
                } => piece,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(joined, long);
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
    }

    // A database of its own, so emptying it affects no other test.
    async fn fresh(read_only: bool) -> RedisDriver {
        let params = ConnectionParams::Redis {
            host: "localhost".into(),
            port: 56379,
            database: 9,
            user: None,
            tls: false,
            root_certificate: None,
        };
        RedisConnector::new(&params, Some(&"dbee".into()), read_only)
            .unwrap()
            .connect(&ExecutionContext::default())
            .await
            .unwrap()
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn creates_and_deletes_keys_and_pages_streams() {
        let driver = fresh(false).await;
        let reader = fresh(true).await;
        let context = ExecutionContext::default();
        let mut connection = driver.connection().await.unwrap();
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
        let fields = |value: &str| {
            vec![HashEntry {
                field: text("f"),
                value: text(value),
            }]
        };

        for (key, value) in [
            ("string", NewValue::String { value: text("v") }),
            (
                "hash",
                NewValue::Hash {
                    field: text("f"),
                    value: text("v"),
                },
            ),
            ("list", NewValue::List { value: text("v") }),
            ("set", NewValue::Set { member: text("v") }),
            (
                "zset",
                NewValue::SortedSet {
                    member: text("v"),
                    score: Value::Float(1.0),
                },
            ),
            (
                "stream",
                NewValue::Stream {
                    fields: fields("1"),
                },
            ),
        ] {
            let key = text(key);
            let refused = reader.create_key(&key, &value, &context).await;
            assert_eq!(refused, Err(Error::ReadOnly));
            driver.create_key(&key, &value, &context).await.unwrap();
            // An existing key is never changed.
            let again = driver.create_key(&key, &value, &context).await;
            assert_eq!(again, Err(Error::RowMismatch));
            let page = driver.read_value(&key, None, 10, &context).await;
            assert_eq!(page.unwrap().unwrap().length, 1);
        }

        for value in ["2", "3"] {
            let add = ValueEdit::AddEntry {
                fields: fields(value),
            };
            edit(&driver, "stream", add).await.unwrap();
        }
        let empty = ValueEdit::AddEntry { fields: Vec::new() };
        let empty = edit(&driver, "stream", empty).await;
        assert!(matches!(empty, Err(Error::InvalidInput { .. })));

        // Newest first, two at a time.
        let mut entries = Vec::new();
        for content in read(&driver, "stream", 2).await {
            let Content::Stream { entries: page } = content else {
                panic!("not a stream");
            };
            entries.extend(page);
        }
        let found: Vec<_> = entries.iter().map(|entry| entry.fields.clone()).collect();
        assert_eq!(found, [fields("3"), fields("2"), fields("1")]);
        let forged = driver
            .read_value(&text("stream"), Some("+"), 2, &context)
            .await;
        assert!(matches!(forged, Err(Error::InvalidInput { .. })));

        let remove = ValueEdit::RemoveEntry {
            id: entries[0].id.clone(),
        };
        let refused = edit(&reader, "stream", remove.clone()).await;
        assert_eq!(refused, Err(Error::ReadOnly));
        edit(&driver, "stream", remove.clone()).await.unwrap();
        let stale = edit(&driver, "stream", remove).await;
        assert_eq!(stale, Err(Error::RowMismatch));

        let key = text("stream");
        let refused = reader.delete_key(&key, &context).await;
        assert_eq!(refused, Err(Error::ReadOnly));
        driver.delete_key(&key, &context).await.unwrap();
        let gone = driver.delete_key(&key, &context).await;
        assert_eq!(gone, Err(Error::RowMismatch));
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
    }
}
