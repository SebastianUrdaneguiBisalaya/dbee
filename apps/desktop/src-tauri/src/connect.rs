//! Opens a connection from its settings and secrets, through SSH if asked.

use std::{path::Path, sync::Arc};

use dbee_core::{ConnectionParams, Driver, Error, ExecutionContext, Result, SqlDriver};
use dbee_mysql::{MysqlConnector, MysqlDriver};
use dbee_postgres::{PostgresConnector, PostgresDriver};
use dbee_redis::{RedisConnector, RedisDriver};
use dbee_sqlite::SqliteDriver;
use dbee_ssh::SshTunnel;
use dbee_storage::{ConnectionDraft, SecretString};

/// The secrets needed to open a connection.
#[derive(Default)]
pub(crate) struct Secrets {
    pub(crate) password: Option<SecretString>,
    pub(crate) ssh: Option<SecretString>,
}

/// An open session of any kind of database.
pub(crate) enum Database {
    Postgres(Box<PostgresDriver>),
    Mysql(Box<MysqlDriver>),
    Sqlite(SqliteDriver),
    Redis(RedisDriver),
}

impl Database {
    pub(crate) fn driver(&self) -> &dyn Driver {
        match self {
            Self::Postgres(driver) => driver.as_ref(),
            Self::Mysql(driver) => driver.as_ref(),
            Self::Sqlite(driver) => driver,
            Self::Redis(driver) => driver,
        }
    }

    pub(crate) fn sql(&self) -> Result<&dyn SqlDriver> {
        match self {
            Self::Postgres(driver) => Ok(driver.as_ref()),
            Self::Mysql(driver) => Ok(driver.as_ref()),
            Self::Sqlite(driver) => Ok(driver),
            Self::Redis(_) => Err(Error::InvalidInput {
                message: "Redis does not speak SQL".into(),
            }),
        }
    }

    pub(crate) fn redis(&self) -> Result<&RedisDriver> {
        match self {
            Self::Redis(driver) => Ok(driver),
            _ => Err(Error::InvalidInput {
                message: "not a Redis session".into(),
            }),
        }
    }
}

/// Opens a session. `database` selects another logical database of Redis.
pub(crate) async fn open(
    draft: &ConnectionDraft,
    database: Option<u8>,
    read_only: bool,
    secrets: &Secrets,
    known_hosts: &Path,
    approved: Option<&str>,
    context: &ExecutionContext,
) -> Result<Database> {
    let password = secrets.password.as_ref();
    match &draft.params {
        ConnectionParams::Postgres { .. } => {
            let tunnel = tunnel(draft, secrets, known_hosts, approved, context).await?;
            let mut connector = PostgresConnector::new(&draft.params, password, read_only)?;
            if let Some(tunnel) = tunnel {
                connector = connector.through(tunnel);
            }
            let driver = connector.connect(context).await?;
            Ok(Database::Postgres(Box::new(driver)))
        }
        ConnectionParams::Mysql { .. } => {
            let tunnel = tunnel(draft, secrets, known_hosts, approved, context).await?;
            let mut connector = MysqlConnector::new(&draft.params, password, read_only)?;
            if let Some(tunnel) = tunnel {
                connector = connector.through(tunnel);
            }
            let driver = connector.connect(context).await?;
            Ok(Database::Mysql(Box::new(driver)))
        }
        // Its driver does not exist yet.
        ConnectionParams::Duckdb { .. } => Err(Error::InvalidInput {
            message: "DuckDB is not supported yet".into(),
        }),
        ConnectionParams::Redis { .. } => {
            let tunnel = tunnel(draft, secrets, known_hosts, approved, context).await?;
            let mut connector = RedisConnector::new(&draft.params, password, read_only)?;
            if let Some(database) = database {
                connector = connector.database(database);
            }
            if let Some(tunnel) = tunnel {
                connector = connector.through(tunnel);
            }
            connector.connect(context).await.map(Database::Redis)
        }
        ConnectionParams::Sqlite { path } => {
            let path = path.clone();
            context
                .run(async {
                    tokio::task::spawn_blocking(move || SqliteDriver::open(&path, read_only))
                        .await
                        .map_err(|error| Error::Connection {
                            message: error.to_string(),
                        })?
                })
                .await
                .map(Database::Sqlite)
        }
    }
}

/// Connects, pings and closes.
pub(crate) async fn test(
    draft: &ConnectionDraft,
    secrets: &Secrets,
    known_hosts: &Path,
    approved: Option<&str>,
    context: &ExecutionContext,
) -> Result<()> {
    let database = open(draft, None, true, secrets, known_hosts, approved, context).await?;
    let outcome = context.run(database.driver().ping(context)).await;
    // The ping decides the result; a failing close would only hide it.
    let _ = context.run(database.driver().close()).await;
    outcome
}

async fn tunnel(
    draft: &ConnectionDraft,
    secrets: &Secrets,
    known_hosts: &Path,
    approved: Option<&str>,
    context: &ExecutionContext,
) -> Result<Option<Arc<SshTunnel>>> {
    let Some(ssh) = &draft.ssh else {
        return Ok(None);
    };
    let secret = secrets.ssh.as_ref();
    let tunnel = SshTunnel::connect(ssh, secret, known_hosts, approved, context).await?;
    Ok(Some(Arc::new(tunnel)))
}

#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, Error, ExecutionContext};
    use dbee_storage::ConnectionDraft;

    use super::{Secrets, test};

    #[tokio::test]
    async fn testing_a_missing_file_fails_without_creating_it() {
        let path = std::env::temp_dir().join(format!("dbee-missing-{}.db", std::process::id()));
        let draft = ConnectionDraft {
            name: "file".into(),
            color: None,
            environment: None,
            read_only: false,
            params: ConnectionParams::Sqlite { path: path.clone() },
            ssh: None,
            query_timeout_seconds: None,
        };
        let context = ExecutionContext::default();
        let outcome = test(&draft, &Secrets::default(), &path, None, &context).await;
        assert!(matches!(outcome, Err(Error::Connection { .. })));
        assert!(!path.exists());
    }
}
