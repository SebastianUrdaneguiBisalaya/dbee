//! Connection settings, without secrets.
//!
//! No type here has a field for a password or key, so persisting or logging
//! them cannot leak credentials.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// How TLS is used with PostgreSQL, matching its `sslmode` values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TlsMode {
    /// Never encrypt.
    Disable,
    /// Encrypt if the server supports it.
    #[default]
    Prefer,
    /// Always encrypt, without verifying the server.
    Require,
    /// Always encrypt and verify the certificate and host name.
    VerifyFull,
}

/// Where and how to connect, for each supported database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConnectionParams {
    /// A PostgreSQL server.
    Postgres {
        /// Host name or address.
        host: String,
        /// TCP port.
        port: u16,
        /// Database name.
        database: String,
        /// Role to log in as.
        user: String,
        /// TLS behavior.
        tls: TlsMode,
    },
    /// A SQLite database file.
    Sqlite {
        /// Path of the file.
        path: PathBuf,
    },
    /// A Redis server.
    Redis {
        /// Host name or address.
        host: String,
        /// TCP port.
        port: u16,
        /// Logical database number.
        database: u8,
        /// ACL user, if the server needs one.
        user: Option<String>,
        /// Whether to use TLS.
        tls: bool,
    },
}

impl ConnectionParams {
    /// Checks that the required settings are present.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for an empty host or path, or port zero.
    pub fn validate(&self) -> Result<()> {
        let problem = match self {
            Self::Postgres { host, port, .. } | Self::Redis { host, port, .. } => {
                if host.trim().is_empty() {
                    Some("host is required")
                } else {
                    (*port == 0).then_some("port is required")
                }
            }
            Self::Sqlite { path } => path.as_os_str().is_empty().then_some("path is required"),
        };
        match problem {
            Some(message) => Err(Error::InvalidInput {
                message: message.into(),
            }),
            None => Ok(()),
        }
    }
}
