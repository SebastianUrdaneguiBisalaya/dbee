//! Opens a connection from its settings and secrets, through SSH if asked.

use std::{path::Path, sync::Arc};

use dbee_core::{ConnectionParams, Error, ExecutionContext, Result, SqlDriver};
use dbee_postgres::{PostgresConnector, PostgresDriver};
use dbee_redis::RedisConnector;
use dbee_sqlite::SqliteDriver;
use dbee_ssh::SshTunnel;
use dbee_storage::{ConnectionDraft, SecretString};

/// The secrets needed to open a connection.
#[derive(Default)]
pub(crate) struct Secrets {
    pub(crate) password: Option<SecretString>,
    pub(crate) ssh: Option<SecretString>,
}

/// An open SQL session.
pub(crate) enum SqlSession {
    Postgres(Box<PostgresDriver>),
    Sqlite(SqliteDriver),
}

impl SqlSession {
    pub(crate) fn driver(&self) -> &dyn SqlDriver {
        match self {
            Self::Postgres(driver) => driver.as_ref(),
            Self::Sqlite(driver) => driver,
        }
    }
}

/// Opens a PostgreSQL or SQLite session.
pub(crate) async fn open_sql(
    draft: &ConnectionDraft,
    read_only: bool,
    secrets: &Secrets,
    known_hosts: &Path,
    approved: Option<&str>,
    context: &ExecutionContext,
) -> Result<SqlSession> {
    match &draft.params {
        ConnectionParams::Postgres { .. } => {
            let tunnel = tunnel(draft, secrets, known_hosts, approved, context).await?;
            let password = secrets.password.as_ref();
            let mut connector = PostgresConnector::new(&draft.params, password, read_only)?;
            if let Some(tunnel) = tunnel {
                connector = connector.through(tunnel);
            }
            let driver = connector.connect(context).await?;
            Ok(SqlSession::Postgres(Box::new(driver)))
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
                .map(SqlSession::Sqlite)
        }
        ConnectionParams::Redis { .. } => Err(Error::InvalidInput {
            message: "Redis does not speak SQL".into(),
        }),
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
    if let ConnectionParams::Redis { .. } = draft.params {
        let tunnel = tunnel(draft, secrets, known_hosts, approved, context).await?;
        let password = secrets.password.as_ref();
        let mut connector = RedisConnector::new(&draft.params, password, true)?;
        if let Some(tunnel) = tunnel {
            connector = connector.through(tunnel);
        }
        return dbee_core::test_connection(connector.connect(context), context).await;
    }
    let session = open_sql(draft, true, secrets, known_hosts, approved, context).await?;
    let outcome = context.run(session.driver().ping(context)).await;
    // The ping decides the result; a failing close would only hide it.
    let _ = context.run(session.driver().close()).await;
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
