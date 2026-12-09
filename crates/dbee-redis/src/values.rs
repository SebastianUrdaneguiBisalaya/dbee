//! Reading the value of a key, one page at a time.

use dbee_core::{Error, ExecutionContext, Result, Value};
use redis::{FromRedisValue, aio::MultiplexedConnection};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{RedisDriver, driver::connection_error};

// Bytes of a string read at once.
const CHUNK: u64 = 64 * 1024;
// Bounds the work of one page of a hash or set.
const MAX_ROUNDS: u32 = 100;

/// A field of a hash or of a stream entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct HashEntry {
    /// Field name.
    pub field: Value,
    /// Its value.
    pub value: Value,
}

/// A member of a sorted set.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ScoredMember {
    /// The member.
    pub member: Value,
    /// Its score, a [`Value::Float`].
    pub score: Value,
}

/// An entry of a stream.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct StreamEntry {
    /// ID given by the server, such as `1700000000000-0`.
    pub id: String,
    /// Its fields, in order.
    pub fields: Vec<HashEntry>,
}

/// Part of a value. Binary data is [`Value::Bytes`], the rest [`Value::Text`].
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Content {
    /// A piece of a string. Join the pieces of every page to get all of it.
    String {
        /// This piece.
        value: Value,
    },
    /// Fields of a hash, in no particular order.
    Hash {
        /// This page.
        entries: Vec<HashEntry>,
    },
    /// Elements of a list, in order.
    List {
        /// This page.
        items: Vec<Value>,
    },
    /// Members of a set, in no particular order.
    Set {
        /// This page.
        members: Vec<Value>,
    },
    /// Members of a sorted set, by ascending score.
    SortedSet {
        /// This page.
        members: Vec<ScoredMember>,
    },
    /// Entries of a stream, newest first.
    Stream {
        /// This page.
        entries: Vec<StreamEntry>,
    },
}

/// One page of the value of a key.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ValuePage {
    /// The data of this page.
    pub content: Content,
    /// Length of the whole value: bytes of a string, otherwise elements.
    pub length: u64,
    /// Pass it to get the next page. `None` on the last one. As with `SCAN`,
    /// hashes and sets may repeat elements or return empty pages.
    pub cursor: Option<String>,
}

impl RedisDriver {
    /// Reads a page of the value of `key`, from the start when `cursor` is
    /// `None`, or `None` if the key does not exist. About `limit` elements are
    /// returned, at most [`Self::MAX_SCAN`]; strings come in pieces of 64 KiB.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for a cursor not given by a previous
    /// page or a type that cannot be read, [`Error::Query`] if the server
    /// refuses, [`Error::Cancelled`] or [`Error::Timeout`].
    pub async fn read_value(
        &self,
        key: &Value,
        cursor: Option<&str>,
        limit: u32,
        context: &ExecutionContext,
    ) -> Result<Option<ValuePage>> {
        let key = bytes(key)?;
        let mut reader = Reader {
            connection: self.connection().await?,
            key,
        };
        let limit = limit.clamp(1, Self::MAX_SCAN);
        context.run(reader.page(cursor, limit)).await
    }
}

/// The raw bytes of text or binary data.
pub(crate) fn bytes(value: &Value) -> Result<&[u8]> {
    match value {
        Value::Text(text) => Ok(text.as_bytes()),
        Value::Bytes(bytes) => Ok(bytes),
        _ => Err(invalid("keys and values are text or bytes")),
    }
}

// Redis answers fields and values one after the other.
fn pairs(found: Vec<Vec<u8>>) -> Vec<HashEntry> {
    let mut found = found.into_iter();
    std::iter::from_fn(|| {
        Some(HashEntry {
            field: data(found.next()?),
            value: data(found.next()?),
        })
    })
    .collect()
}

pub(crate) fn is_entry_id(text: &str) -> bool {
    text.split_once('-')
        .is_some_and(|(time, order)| time.parse::<u64>().is_ok() && order.parse::<u64>().is_ok())
}

fn data(bytes: Vec<u8>) -> Value {
    String::from_utf8(bytes).map_or_else(|error| Value::Bytes(error.into_bytes()), Value::Text)
}

struct Reader<'a> {
    connection: MultiplexedConnection,
    key: &'a [u8],
}

impl Reader<'_> {
    async fn ask<T: FromRedisValue>(&mut self, command: &str, args: &[u64]) -> Result<T> {
        let mut request = redis::cmd(command);
        request.arg(self.key);
        for arg in args {
            request.arg(arg);
        }
        request
            .query_async(&mut self.connection)
            .await
            .map_err(connection_error)
    }

    async fn page(&mut self, cursor: Option<&str>, limit: u32) -> Result<Option<ValuePage>> {
        let kind: String = self.ask("TYPE", &[]).await?;
        // A stream is paged by entry ID, the rest by a number.
        if kind == "stream" {
            return self.stream(cursor, limit).await.map(Some);
        }
        let cursor: u64 = match cursor {
            None => 0,
            Some(text) => text.parse().map_err(|_| invalid("invalid cursor"))?,
        };
        let (content, length, next) = match kind.as_str() {
            "none" => return Ok(None),
            "string" => self.string(cursor).await?,
            "list" => {
                let length = self.ask("LLEN", &[]).await?;
                let end = cursor.saturating_add(u64::from(limit));
                let items: Vec<Vec<u8>> = self.ask("LRANGE", &[cursor, end - 1]).await?;
                let content = Content::List {
                    items: items.into_iter().map(data).collect(),
                };
                (content, length, (end < length).then_some(end))
            }
            "zset" => {
                let length = self.ask("ZCARD", &[]).await?;
                let end = cursor.saturating_add(u64::from(limit));
                let members: Vec<(Vec<u8>, f64)> = redis::cmd("ZRANGE")
                    .arg(self.key)
                    .arg(cursor)
                    .arg(end - 1)
                    .arg("WITHSCORES")
                    .query_async(&mut self.connection)
                    .await
                    .map_err(connection_error)?;
                let members = members
                    .into_iter()
                    .map(|(member, score)| ScoredMember {
                        member: data(member),
                        score: Value::Float(score),
                    })
                    .collect();
                let next = (end < length).then_some(end);
                (Content::SortedSet { members }, length, next)
            }
            "hash" => {
                let length = self.ask("HLEN", &[]).await?;
                let (found, next) = self.scan("HSCAN", cursor, limit, 2).await?;
                let entries = pairs(found);
                (Content::Hash { entries }, length, next)
            }
            "set" => {
                let length = self.ask("SCARD", &[]).await?;
                let (found, next) = self.scan("SSCAN", cursor, limit, 1).await?;
                let members = found.into_iter().map(data).collect();
                (Content::Set { members }, length, next)
            }
            _ => return Err(invalid("this type of value cannot be shown")),
        };
        Ok(Some(ValuePage {
            content,
            length,
            cursor: next.map(|next| next.to_string()),
        }))
    }

    async fn stream(&mut self, cursor: Option<&str>, limit: u32) -> Result<ValuePage> {
        // `(` excludes the last entry already read.
        let end = match cursor {
            None => "+".to_owned(),
            Some(id) if is_entry_id(id) => format!("({id}"),
            Some(_) => return Err(invalid("invalid cursor")),
        };
        let length = self.ask("XLEN", &[]).await?;
        let found: Vec<(String, Vec<Vec<u8>>)> = redis::cmd("XREVRANGE")
            .arg(self.key)
            .arg(end)
            .arg("-")
            .arg("COUNT")
            .arg(limit)
            .query_async(&mut self.connection)
            .await
            .map_err(connection_error)?;
        let next = (found.len() == limit as usize)
            .then(|| found.last().map(|(id, _)| id.clone()))
            .flatten();
        let entries = found
            .into_iter()
            .map(|(id, fields)| StreamEntry {
                id,
                fields: pairs(fields),
            })
            .collect();
        Ok(ValuePage {
            content: Content::Stream { entries },
            length,
            cursor: next,
        })
    }

    async fn string(&mut self, offset: u64) -> Result<(Content, u64, Option<u64>)> {
        let length: u64 = self.ask("STRLEN", &[]).await?;
        let end = offset.saturating_add(CHUNK);
        let mut piece: Vec<u8> = self.ask("GETRANGE", &[offset, end - 1]).await?;
        // Text is not cut in the middle of a character.
        if end < length
            && let Err(error) = std::str::from_utf8(&piece)
            && error.error_len().is_none()
        {
            piece.truncate(error.valid_up_to());
        }
        let next = offset + piece.len() as u64;
        let content = Content::String { value: data(piece) };
        Ok((content, length, (next < length).then_some(next)))
    }

    // Collects about `limit` elements of `width` items each.
    async fn scan(
        &mut self,
        command: &str,
        mut cursor: u64,
        limit: u32,
        width: usize,
    ) -> Result<(Vec<Vec<u8>>, Option<u64>)> {
        let mut found = Vec::new();
        for _ in 0..MAX_ROUNDS {
            let (next, more): (u64, Vec<Vec<u8>>) = redis::cmd(command)
                .arg(self.key)
                .arg(cursor)
                .arg("COUNT")
                .arg(limit)
                .query_async(&mut self.connection)
                .await
                .map_err(connection_error)?;
            found.extend(more);
            cursor = next;
            if cursor == 0 || found.len() >= limit as usize * width {
                break;
            }
        }
        Ok((found, (cursor != 0).then_some(cursor)))
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}
