//! Opens a connection from its settings and secrets, through SSH if asked.

use std::{path::Path, sync::Arc};

use dbee_core::{ConnectionParams, Error, ExecutionContext, Result};
use dbee_postgres::PostgresConnector;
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

/// Connects, pings and closes.
pub(crate) async fn test(
    draft: &ConnectionDraft,
    secrets: &Secrets,
    known_hosts: &Path,
    approved: Option<&str>,
    context: &ExecutionContext,
) -> Result<()> {
    let tunnel = match &draft.ssh {
        None => None,
        Some(ssh) => {
            let secret = secrets.ssh.as_ref();
            let tunnel = SshTunnel::connect(ssh, secret, known_hosts, approved, context).await?;
            Some(Arc::new(tunnel))
        }
    };
    let password = secrets.password.as_ref();
    match &draft.params {
        ConnectionParams::Postgres { .. } => {
            let mut connector = PostgresConnector::new(&draft.params, password, true)?;
            if let Some(tunnel) = tunnel {
                connector = connector.through(tunnel);
            }
            dbee_core::test_connection(connector.connect(context), context).await
        }
        ConnectionParams::Redis { .. } => {
            let mut connector = RedisConnector::new(&draft.params, password, true)?;
            if let Some(tunnel) = tunnel {
                connector = connector.through(tunnel);
            }
            dbee_core::test_connection(connector.connect(context), context).await
        }
        ConnectionParams::Sqlite { path } => {
            let path = path.clone();
            let open = async {
                tokio::task::spawn_blocking(move || SqliteDriver::open(&path, true))
                    .await
                    .map_err(|error| Error::Connection {
                        message: error.to_string(),
                    })?
            };
            dbee_core::test_connection(open, context).await
        }
    }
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
