//! The SSH session and the checks made before trusting it.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use dbee_core::{Dialer, Error, ExecutionContext, Result, SshParams, Transport};
use russh::{
    client::{self, Handle},
    keys::{
        HashAlg, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate,
        known_hosts::{known_host_keys_path, learn_known_hosts_path},
        load_secret_key,
    },
};
use secrecy::{ExposeSecret, SecretString};

// Notices a dead link, and keeps firewalls from dropping an idle one.
const KEEPALIVE: Duration = Duration::from_secs(30);

/// An authenticated SSH session that database connections go through. It closes
/// when dropped.
pub struct SshTunnel {
    session: Handle<HostCheck>,
}

impl SshTunnel {
    /// Connects and authenticates.
    ///
    /// `secret` is the password, or the passphrase of the key file. An unknown
    /// server is recorded in `known_hosts` only if `approved` is the
    /// fingerprint of the key it presents, as reported by a previous attempt.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownHostKey`] or [`Error::HostKeyChanged`] if the
    /// server cannot be trusted, in which case no secret is sent;
    /// [`Error::Connection`] if it is unreachable or rejects the login;
    /// [`Error::Cancelled`] or [`Error::Timeout`].
    pub async fn connect(
        params: &SshParams,
        secret: Option<&SecretString>,
        known_hosts: &Path,
        approved: Option<&str>,
        context: &ExecutionContext,
    ) -> Result<Self> {
        params.validate()?;
        context
            .run(Self::open(params, secret, known_hosts, approved))
            .await
    }

    async fn open(
        params: &SshParams,
        secret: Option<&SecretString>,
        known_hosts: &Path,
        approved: Option<&str>,
    ) -> Result<Self> {
        let (host, port) = (params.host.clone(), params.port);
        let path = known_hosts.to_owned();
        let recorded = {
            let (host, path) = (host.clone(), path.clone());
            blocking(move || {
                known_host_keys_path(&host, port, path).map_err(|error| Error::Storage {
                    message: format!("known hosts: {error}"),
                })
            })
            .await?
        };
        let refusal = Arc::new(Mutex::new(None));
        let check = HostCheck {
            host: host.clone(),
            port,
            recorded: recorded.into_iter().map(|(_, key)| key).collect(),
            known_hosts: path,
            approved: approved.map(str::to_owned),
            refusal: refusal.clone(),
        };
        let config = Arc::new(client::Config {
            keepalive_interval: Some(KEEPALIVE),
            ..client::Config::default()
        });
        let connected = client::connect(config, (host.as_str(), port), check).await;
        let mut session = connected.map_err(|error| {
            refusal
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
                .unwrap_or_else(|| failed(error))
        })?;
        authenticate(&mut session, params, secret).await?;
        Ok(Self { session })
    }
}

async fn authenticate(
    session: &mut Handle<HostCheck>,
    params: &SshParams,
    secret: Option<&SecretString>,
) -> Result<()> {
    let user = params.user.as_str();
    let outcome = match &params.key {
        None => {
            let password = secret.map_or("", ExposeSecret::expose_secret);
            session.authenticate_password(user, password).await
        }
        Some(path) => {
            let (path, passphrase) = (path.clone(), secret.cloned());
            // Decrypting a key is deliberately slow.
            let key = blocking(move || {
                let passphrase = passphrase.as_ref().map(ExposeSecret::expose_secret);
                load_secret_key(path, passphrase).map_err(|error| Error::Connection {
                    message: format!("the SSH key cannot be used: {error}"),
                })
            })
            .await?;
            let hash = if key.algorithm().is_rsa() {
                session
                    .best_supported_rsa_hash()
                    .await
                    .map_err(failed)?
                    .unwrap_or(Some(HashAlg::Sha256))
            } else {
                None
            };
            let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
            session.authenticate_publickey(user, key).await
        }
    };
    if outcome.map_err(failed)?.success() {
        Ok(())
    } else {
        Err(Error::Connection {
            message: "the SSH server rejected the login".into(),
        })
    }
}

#[async_trait]
impl Dialer for SshTunnel {
    async fn dial(self: Arc<Self>, host: String, port: u16) -> Result<Box<dyn Transport>> {
        let channel = self
            .session
            // The originator is only informative.
            .channel_open_direct_tcpip(host, port.into(), "127.0.0.1", 0)
            .await
            .map_err(failed)?;
        Ok(Box::new(channel.into_stream()))
    }
}

struct HostCheck {
    host: String,
    port: u16,
    // Keys recorded for this server.
    recorded: Vec<PublicKey>,
    known_hosts: PathBuf,
    approved: Option<String>,
    // Why the key was refused, which the library's error does not say.
    refusal: Arc<Mutex<Option<Error>>>,
}

impl HostCheck {
    fn verify(&self, key: &PublicKey) -> Result<()> {
        if self.recorded.contains(key) {
            return Ok(());
        }
        let host = self.host.clone();
        let port = self.port;
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        // A key of another type is a change too, not a new server.
        if !self.recorded.is_empty() {
            return Err(Error::HostKeyChanged {
                host,
                port,
                fingerprint,
            });
        }
        if self.approved.as_deref() != Some(fingerprint.as_str()) {
            return Err(Error::UnknownHostKey {
                host,
                port,
                fingerprint,
            });
        }
        learn_known_hosts_path(&host, port, key, &self.known_hosts).map_err(|error| {
            Error::Storage {
                message: format!("known hosts: {error}"),
            }
        })
    }
}

impl client::Handler for HostCheck {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let outcome = match server {
            PublicKeyOrCertificate::PublicKey { key, .. } => self.verify(key),
            PublicKeyOrCertificate::Certificate(_) => Err(Error::Connection {
                message: "SSH host certificates are not supported".into(),
            }),
        };
        Ok(match outcome {
            Ok(()) => true,
            Err(error) => {
                *self.refusal.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                false
            }
        })
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Connection {
            message: error.to_string(),
        })?
}

fn failed(error: russh::Error) -> Error {
    Error::Connection {
        message: format!("SSH: {error}"),
    }
}

#[cfg(test)]
mod tests;
