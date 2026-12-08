//! Secrets in the operating system's credential store.
//!
//! macOS Keychain, Windows Credential Manager or Linux Secret Service. A
//! password read from here is only for opening a connection and must never be
//! sent to the interface.

use std::sync::Arc;

use dbee_core::{Error, Result};
use keyring_core::{CredentialStore, Entry};
use secrecy::{ExposeSecret, SecretString};

use crate::ConnectionId;

// Name under which entries appear in the system's credential manager.
const SERVICE: &str = "dev.dbee.desktop";

/// Access to the secrets of saved connections.
pub struct Credentials {
    store: Arc<CredentialStore>,
}

impl Credentials {
    /// Uses the credential store of this operating system.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the system offers no usable store, such as
    /// a Linux session without a Secret Service.
    pub fn system() -> Result<Self> {
        #[cfg(target_os = "macos")]
        let store = apple_native_keyring_store::keychain::Store::new();
        #[cfg(target_os = "windows")]
        let store = windows_native_keyring_store::Store::new();
        #[cfg(target_os = "linux")]
        let store = zbus_secret_service_keyring_store::Store::new();

        Ok(Self::with_store(store.map_err(credential_error)?))
    }

    /// Uses a specific store, such as an in-memory one in tests.
    pub fn with_store(store: Arc<CredentialStore>) -> Self {
        Self { store }
    }

    /// Saves or replaces the password of a connection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the store rejects it.
    pub fn set_password(&self, id: &ConnectionId, password: &SecretString) -> Result<()> {
        self.entry(id)?
            .set_password(password.expose_secret())
            .map_err(credential_error)
    }

    /// Returns the password of a connection, if one is saved.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the store cannot be read.
    pub fn password(&self, id: &ConnectionId) -> Result<Option<SecretString>> {
        match self.entry(id)?.get_password() {
            Ok(password) => Ok(Some(password.into())),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(error) => Err(credential_error(error)),
        }
    }

    /// Removes the password of a connection. Succeeds if there is none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if the store cannot delete it.
    pub fn delete_password(&self, id: &ConnectionId) -> Result<()> {
        match self.entry(id)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(credential_error(error)),
        }
    }

    fn entry(&self, id: &ConnectionId) -> Result<Entry> {
        Entry::new_in_store(&self.store, SERVICE, &format!("{}:password", id.0))
            .map_err(credential_error)
    }
}

// Some variants carry the secret's bytes, so only known-safe details are kept.
fn credential_error(error: keyring_core::Error) -> Error {
    use keyring_core::Error as Keyring;

    let detail = match error {
        Keyring::PlatformFailure(cause) | Keyring::NoStorageAccess(cause) => cause.to_string(),
        _ => "the entry cannot be used".into(),
    };
    Error::Storage {
        message: format!("credential store: {detail}"),
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::ConnectionParams;
    use secrecy::ExposeSecret;

    use super::Credentials;
    use crate::{ConnectionDraft, Store};

    fn mock() -> Credentials {
        Credentials::with_store(keyring_core::mock::Store::new().unwrap())
    }

    #[test]
    fn password_lives_and_dies_with_its_connection() {
        let store = Store::open_in_memory().unwrap();
        let credentials = mock();
        let id = store
            .create_connection(ConnectionDraft {
                name: "local".into(),
                color: None,
                read_only: false,
                params: ConnectionParams::Sqlite {
                    path: "app.db".into(),
                },
                query_timeout_seconds: None,
            })
            .unwrap()
            .id;
        assert!(credentials.password(&id).unwrap().is_none());

        credentials.set_password(&id, &"old".into()).unwrap();
        credentials.set_password(&id, &"new".into()).unwrap();
        let saved = credentials.password(&id).unwrap().unwrap();
        assert_eq!(saved.expose_secret(), "new");

        store.delete_connection(&id, &credentials).unwrap();
        assert!(credentials.password(&id).unwrap().is_none());
    }

    #[test]
    fn errors_do_not_reveal_secret_bytes() {
        let error = super::credential_error(keyring_core::Error::BadEncoding(b"hunter2".to_vec()));
        assert!(!format!("{error} {error:?}").contains("hunter2"));
    }
}
