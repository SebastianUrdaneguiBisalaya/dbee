//! The API keys of the AI providers and the model in use.

use dbee_core::{AiProvider, Result};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Credentials, Store, store::storage_error};

const AI_MODEL: &str = "ai_model";

/// The model the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AiChoice {
    /// Its provider.
    pub provider: AiProvider,
    /// How the provider identifies it.
    pub model: String,
}

impl Store {
    /// The model in use, if one was chosen.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be read.
    pub fn ai_choice(&self) -> Result<Option<AiChoice>> {
        self.setting(AI_MODEL)?
            .map(|value| serde_json::from_str(&value).map_err(storage_error))
            .transpose()
    }

    /// Remembers `choice`, replacing any other. `None` forgets it.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be written.
    pub fn set_ai_choice(&self, choice: Option<&AiChoice>) -> Result<()> {
        match choice {
            Some(choice) => {
                let value = serde_json::to_string(choice).map_err(storage_error)?;
                self.set_setting(AI_MODEL, &value)
            }
            None => self.clear_setting(AI_MODEL),
        }
    }
}

// Connections are identified by a UUID, so they never share an entry with one.
fn entry(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Openai => "ai:openai",
        AiProvider::Anthropic => "ai:anthropic",
        AiProvider::Gemini => "ai:gemini",
        AiProvider::Groq => "ai:groq",
    }
}

impl Credentials {
    /// Saves or replaces the API key of `provider`.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if the store rejects it.
    pub fn set_ai_key(&self, provider: AiProvider, key: &SecretString) -> Result<()> {
        self.write(entry(provider), key)
    }

    /// Returns the API key of `provider`, if one is saved.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if the store cannot be read.
    pub fn ai_key(&self, provider: AiProvider) -> Result<Option<SecretString>> {
        self.read(entry(provider))
    }

    /// Removes the API key of `provider`. Succeeds if there is none.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if the store cannot delete it.
    pub fn delete_ai_key(&self, provider: AiProvider) -> Result<()> {
        self.remove(entry(provider))
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::AiProvider;
    use secrecy::ExposeSecret;

    use super::AiChoice;
    use crate::{Credentials, Store};

    #[test]
    fn each_provider_has_its_own_key() {
        let credentials = Credentials::with_store(keyring_core::mock::Store::new().unwrap());
        let key = |provider| {
            let saved = credentials.ai_key(provider).unwrap();
            saved.map(|key| key.expose_secret().to_owned())
        };
        for provider in AiProvider::ALL {
            assert_eq!(key(provider), None);
            let secret = format!("{provider:?}").into();
            credentials.set_ai_key(provider, &secret).unwrap();
        }
        credentials
            .set_ai_key(AiProvider::Groq, &"new".into())
            .unwrap();
        assert_eq!(key(AiProvider::Openai).as_deref(), Some("Openai"));
        assert_eq!(key(AiProvider::Groq).as_deref(), Some("new"));
        credentials.delete_ai_key(AiProvider::Groq).unwrap();
        credentials.delete_ai_key(AiProvider::Groq).unwrap();
        assert_eq!(key(AiProvider::Groq), None);
        assert_eq!(key(AiProvider::Gemini).as_deref(), Some("Gemini"));
    }

    #[test]
    fn remembers_the_last_model() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.ai_choice().unwrap(), None);
        for model in ["a", "b"] {
            let choice = AiChoice {
                provider: AiProvider::Anthropic,
                model: model.into(),
            };
            store.set_ai_choice(Some(&choice)).unwrap();
            assert_eq!(store.ai_choice().unwrap(), Some(choice));
        }
        store.set_ai_choice(None).unwrap();
        assert_eq!(store.ai_choice().unwrap(), None);
    }
}
