//! Running console commands and shaping their replies.

use dbee_core::{Error, ExecutionContext, Result, Value};
use serde::Serialize;
use ts_rs::TS;

use crate::{Command, RedisDriver, driver::connection_error};

// Elements of a reply handed to the interface.
const MAX_ITEMS: usize = 10_000;

/// What the server answered. Binary data is [`Value::Bytes`].
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Reply {
    /// A single value, [`Value::Null`] for nil.
    Value(Value),
    /// A status such as `OK`.
    Status(String),
    /// Several replies.
    List(Vec<Reply>),
    /// Pairs of replies.
    Map(Vec<(Reply, Reply)>),
    /// An error inside a list.
    Error(String),
}

/// The reply to a command.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct CommandReply {
    /// The reply.
    pub reply: Reply,
    /// Whether elements were left out for being too many.
    pub truncated: bool,
}

impl RedisDriver {
    /// Runs a command typed by the user. Ask for confirmation first when
    /// [`Command::destructive`] says so.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReadOnly`] for a write on a read-only connection,
    /// [`Error::InvalidInput`] for commands that block or change the connection,
    /// such as `SUBSCRIBE` or `SELECT`, [`Error::Query`] with the server's
    /// error, and [`Error::Cancelled`] or [`Error::Timeout`], after which the
    /// server may still finish the command.
    pub async fn run_command(
        &self,
        command: &Command,
        context: &ExecutionContext,
    ) -> Result<CommandReply> {
        command.check_supported()?;
        if self.read_only && !command.is_read() {
            return Err(Error::ReadOnly);
        }
        let mut request = redis::Cmd::new();
        for arg in command.args() {
            request.arg(arg.as_slice());
        }
        let mut connection = self.connection().await?;
        let answer: redis::Value = context
            .run(async {
                request
                    .query_async(&mut connection)
                    .await
                    .map_err(connection_error)
            })
            .await?;
        let mut room = MAX_ITEMS;
        let mut truncated = false;
        Ok(CommandReply {
            reply: shape(answer, &mut room, &mut truncated),
            truncated,
        })
    }
}

fn shape(value: redis::Value, room: &mut usize, truncated: &mut bool) -> Reply {
    use redis::Value as Raw;

    let data = |bytes: Vec<u8>| {
        String::from_utf8(bytes).map_or_else(|error| Value::Bytes(error.into_bytes()), Value::Text)
    };
    let mut list = |items: Vec<Raw>| {
        let mut shaped = Vec::new();
        for item in items {
            if *room == 0 {
                *truncated = true;
                break;
            }
            *room -= 1;
            shaped.push(shape(item, room, truncated));
        }
        Reply::List(shaped)
    };
    match value {
        Raw::Nil => Reply::Value(Value::Null),
        Raw::Int(number) => Reply::Value(Value::Int(number)),
        Raw::Double(number) => Reply::Value(Value::Float(number)),
        Raw::Boolean(flag) => Reply::Value(Value::Bool(flag)),
        Raw::BulkString(bytes) => Reply::Value(data(bytes)),
        Raw::VerbatimString { text, .. } => Reply::Value(Value::Text(text)),
        Raw::Okay => Reply::Status("OK".into()),
        Raw::SimpleString(status) => Reply::Status(status),
        Raw::Array(items) | Raw::Set(items) => list(items),
        Raw::Map(pairs) => {
            let mut shaped = Vec::new();
            for (key, value) in pairs {
                if *room == 0 {
                    *truncated = true;
                    break;
                }
                *room -= 1;
                shaped.push((shape(key, room, truncated), shape(value, room, truncated)));
            }
            Reply::Map(shaped)
        }
        Raw::Attribute { data, .. } => shape(*data, room, truncated),
        Raw::ServerError(error) => Reply::Error(format!("{error:?}")),
        other => Reply::Value(Value::Other(format!("{other:?}"))),
    }
}

// These need the servers from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Error, ExecutionContext, Value};

    use super::Reply;
    use crate::{Command, CommandReply, RedisConnector, RedisDriver};

    // A database of its own, so emptying it affects no other test.
    async fn connect(read_only: bool) -> RedisDriver {
        let params = ConnectionParams::Redis {
            host: "localhost".into(),
            port: 56379,
            database: 8,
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

    async fn run(driver: &RedisDriver, line: &str) -> dbee_core::Result<CommandReply> {
        driver
            .run_command(&Command::parse(line).unwrap(), &ExecutionContext::default())
            .await
    }

    async fn reply(driver: &RedisDriver, line: &str) -> Reply {
        run(driver, line).await.unwrap().reply
    }

    #[tokio::test]
    #[ignore = "needs make db-up"]
    async fn runs_commands_and_honors_read_only() {
        let driver = connect(false).await;
        reply(&driver, "FLUSHDB").await;
        let text = |value: &str| Reply::Value(Value::Text(value.into()));

        let ok = Reply::Status("OK".into());
        assert_eq!(reply(&driver, r#"set k "a b""#).await, ok);
        assert_eq!(reply(&driver, "get k").await, text("a b"));
        assert_eq!(reply(&driver, "get nope").await, Reply::Value(Value::Null));
        assert_eq!(
            reply(&driver, "rpush l x y").await,
            Reply::Value(Value::Int(2))
        );
        assert_eq!(
            reply(&driver, "lrange l 0 -1").await,
            Reply::List(vec![text("x"), text("y")])
        );
        let wrong = run(&driver, "lpush k x").await;
        assert!(matches!(wrong, Err(Error::Query { .. })));
        let refused = run(&driver, "select 1").await;
        assert!(matches!(refused, Err(Error::InvalidInput { .. })));

        let reader = connect(true).await;
        for line in [
            "set k z",
            "flushdb",
            "eval \"return 1\" 0",
            "config set a b",
        ] {
            assert_eq!(run(&reader, line).await, Err(Error::ReadOnly), "{line}");
        }
        assert_eq!(reply(&reader, "get k").await, text("a b"));

        let many = format!("rpush big{}", " x".repeat(10_001));
        reply(&driver, &many).await;
        let page = run(&driver, "lrange big 0 -1").await.unwrap();
        assert!(page.truncated);
        assert!(matches!(page.reply, Reply::List(items) if items.len() == 10_000));
        reply(&driver, "FLUSHDB").await;
    }
}
