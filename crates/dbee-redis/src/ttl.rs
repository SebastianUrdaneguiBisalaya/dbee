//! The time left before a key expires.

use dbee_core::{Error, ExecutionContext, Result, Value};
use redis::{Cmd, FromRedisValue};
use serde::Serialize;
use ts_rs::TS;

use crate::{RedisDriver, driver::connection_error, values::bytes};

/// When a key expires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", content = "milliseconds", rename_all = "camelCase")]
pub enum Ttl {
    /// Never.
    Persistent,
    /// After this many milliseconds.
    ExpiresIn(u64),
}

impl RedisDriver {
    /// Reads when `key` expires, or `None` if it does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Query`] if the server refuses, [`Error::Cancelled`] or
    /// [`Error::Timeout`].
    pub async fn ttl(&self, key: &Value, context: &ExecutionContext) -> Result<Option<Ttl>> {
        let mut command = redis::cmd("PTTL");
        command.arg(bytes(key)?);
        let left: i64 = self.send(&command, context).await?;
        Ok(match left {
            -2 => None,
            // -1 is the only other negative answer.
            left => Some(u64::try_from(left).map_or(Ttl::Persistent, Ttl::ExpiresIn)),
        })
    }

    /// Makes `key` expire in `seconds`, or never with `None`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ReadOnly`] on a read-only connection,
    /// [`Error::InvalidInput`] for zero seconds, [`Error::RowMismatch`] if the
    /// key no longer exists, [`Error::Query`] if the server refuses, and
    /// [`Error::Cancelled`] or [`Error::Timeout`], after which the change may
    /// still have been applied.
    pub async fn set_ttl(
        &self,
        key: &Value,
        seconds: Option<u32>,
        context: &ExecutionContext,
    ) -> Result<()> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let key = bytes(key)?;
        let command = match seconds {
            // Redis would delete the key.
            Some(0) => {
                return Err(Error::InvalidInput {
                    message: "the TTL must be at least one second".into(),
                });
            }
            Some(seconds) => {
                let mut command = redis::cmd("EXPIRE");
                command.arg(key).arg(seconds);
                command
            }
            None => {
                let mut command = redis::cmd("PERSIST");
                command.arg(key);
                command
            }
        };
        let changed: i64 = self.send(&command, context).await?;
        // `PERSIST` also answers 0 for a key that never expired.
        if changed == 0 {
            let mut exists = redis::cmd("EXISTS");
            exists.arg(key);
            let found: i64 = self.send(&exists, context).await?;
            if seconds.is_some() || found == 0 {
                return Err(Error::RowMismatch);
            }
        }
        Ok(())
    }

    async fn send<T: FromRedisValue>(
        &self,
        command: &Cmd,
        context: &ExecutionContext,
    ) -> Result<T> {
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

// These need the servers from `compose.yaml`: `make db-up && make test-db`.
#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Error, ExecutionContext, Value};

    use super::Ttl;
    use crate::{RedisConnector, RedisDriver, ValueEdit};

    // A database of its own, so emptying it affects no other test.
    async fn connect(read_only: bool) -> RedisDriver {
        let params = ConnectionParams::Redis {
            host: "localhost".into(),
            port: 56379,
            database: 7,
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
    async fn reads_sets_and_removes_the_ttl() {
        let driver = connect(false).await;
        let context = ExecutionContext::default();
        let mut connection = driver.connection().await.unwrap();
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
        let key = Value::Text("k".into());

        assert_eq!(driver.ttl(&key, &context).await, Ok(None));
        for seconds in [Some(60), None] {
            let missing = driver.set_ttl(&key, seconds, &context).await;
            assert_eq!(missing, Err(Error::RowMismatch));
        }
        let create = ValueEdit::SetString {
            expected: None,
            value: Value::Text("v".into()),
        };
        driver.edit_value(&key, &create, &context).await.unwrap();
        assert_eq!(driver.ttl(&key, &context).await, Ok(Some(Ttl::Persistent)));

        driver.set_ttl(&key, Some(60), &context).await.unwrap();
        let Ok(Some(Ttl::ExpiresIn(left))) = driver.ttl(&key, &context).await else {
            panic!("the key must expire");
        };
        assert!((50_000..=60_000).contains(&left));
        let zero = driver.set_ttl(&key, Some(0), &context).await;
        assert!(matches!(zero, Err(Error::InvalidInput { .. })));

        let reader = connect(true).await;
        for seconds in [Some(1), None] {
            let refused = reader.set_ttl(&key, seconds, &context).await;
            assert_eq!(refused, Err(Error::ReadOnly));
        }
        assert!(matches!(
            reader.ttl(&key, &context).await,
            Ok(Some(Ttl::ExpiresIn(_)))
        ));

        driver.set_ttl(&key, None, &context).await.unwrap();
        driver.set_ttl(&key, None, &context).await.unwrap();
        assert_eq!(driver.ttl(&key, &context).await, Ok(Some(Ttl::Persistent)));
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .unwrap();
    }
}
