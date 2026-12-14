//! Connection settings, without secrets.
//!
//! No type here has a field for a password or key, so persisting or logging
//! them cannot leak credentials.

use std::path::PathBuf;
use ts_rs::TS;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// How TLS is used with PostgreSQL and MySQL, named as PostgreSQL's `sslmode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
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

/// An SSH server to go through. Its password or key passphrase is a secret
/// kept apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SshParams {
    /// Host name or address.
    pub host: String,
    /// TCP port.
    pub port: u16,
    /// User to log in as.
    pub user: String,
    /// Private key file. Without one, a password is used.
    pub key: Option<PathBuf>,
}

impl SshParams {
    /// Checks that the required settings are present.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for an empty host or user, or port zero.
    pub fn validate(&self) -> Result<()> {
        if self.host.trim().is_empty() || self.user.trim().is_empty() || self.port == 0 {
            return Err(Error::InvalidInput {
                message: "SSH needs a host, port and user".into(),
            });
        }
        Ok(())
    }
}

/// Where and how to connect, for each supported database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
        /// PEM file with the authorities to trust instead of the system's, for
        /// [`TlsMode::VerifyFull`]. Needed for private ones, such as Amazon RDS.
        #[serde(default, rename = "rootCertificate")]
        root_certificate: Option<PathBuf>,
    },
    /// A MySQL server.
    Mysql {
        /// Host name or address.
        host: String,
        /// TCP port.
        port: u16,
        /// Default database, or empty for none.
        database: String,
        /// Account to log in as.
        user: String,
        /// TLS behavior.
        tls: TlsMode,
        /// PEM file with the authorities to trust instead of the system's, for
        /// [`TlsMode::VerifyFull`].
        #[serde(default, rename = "rootCertificate")]
        root_certificate: Option<PathBuf>,
    },
    /// A SQLite database file.
    Sqlite {
        /// Path of the file.
        path: PathBuf,
    },
    /// A DuckDB database file.
    Duckdb {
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
        /// Whether to use TLS. The server is always verified.
        tls: bool,
        /// PEM file with the authorities to trust instead of the system's.
        #[serde(default, rename = "rootCertificate")]
        root_certificate: Option<PathBuf>,
    },
}

impl ConnectionParams {
    /// Checks that the required settings are present.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for an empty host or path, port zero, or a
    /// root certificate that would not be used.
    pub fn validate(&self) -> Result<()> {
        // Ignoring the certificate would look secure while verifying nothing.
        if let Self::Postgres {
            tls,
            root_certificate: Some(_),
            ..
        }
        | Self::Mysql {
            tls,
            root_certificate: Some(_),
            ..
        } = self
            && *tls != TlsMode::VerifyFull
        {
            return Err(Error::InvalidInput {
                message: "a root certificate requires the verify-full TLS mode".into(),
            });
        }
        if matches!(
            self,
            Self::Redis {
                tls: false,
                root_certificate: Some(_),
                ..
            }
        ) {
            return Err(Error::InvalidInput {
                message: "a root certificate requires TLS".into(),
            });
        }
        let problem = match self {
            Self::Postgres { host, port, .. }
            | Self::Mysql { host, port, .. }
            | Self::Redis { host, port, .. } => {
                if host.trim().is_empty() {
                    Some("host is required")
                } else {
                    (*port == 0).then_some("port is required")
                }
            }
            Self::Sqlite { path } | Self::Duckdb { path } => {
                path.as_os_str().is_empty().then_some("path is required")
            }
        };
        match problem {
            Some(message) => Err(Error::InvalidInput {
                message: message.into(),
            }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectionParams, TlsMode};

    #[test]
    fn duckdb_needs_a_path() {
        let valid = |path: &str| {
            ConnectionParams::Duckdb { path: path.into() }
                .validate()
                .is_ok()
        };
        assert!(valid("a.duckdb"));
        assert!(!valid(""));
    }

    #[test]
    fn mysql_needs_a_host_a_port_and_a_certificate_that_is_used() {
        let valid = |host: &str, port, tls, certificate: Option<&str>| {
            ConnectionParams::Mysql {
                host: host.into(),
                port,
                database: String::new(),
                user: "root".into(),
                tls,
                root_certificate: certificate.map(Into::into),
            }
            .validate()
            .is_ok()
        };
        assert!(valid("h", 3306, TlsMode::Prefer, None));
        assert!(valid("h", 3306, TlsMode::VerifyFull, Some("ca.pem")));
        assert!(!valid(" ", 3306, TlsMode::Prefer, None));
        assert!(!valid("h", 0, TlsMode::Prefer, None));
        assert!(!valid("h", 3306, TlsMode::Require, Some("ca.pem")));
    }
}
