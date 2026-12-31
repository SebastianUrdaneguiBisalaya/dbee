//! Commands about the AI providers. Keys go in and never come out.

use std::time::Duration;

use dbee_ai::{AiModel, Client};
use dbee_core::{AiProvider, Error, ExecutionContext, Result};
use dbee_storage::{AiChoice, SecretString, Store};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{
    commands::{blocking, with_store},
    state::AppState,
};

const TIMEOUT: Duration = Duration::from_secs(20);

/// What the user has configured.
#[derive(Serialize, TS)]
pub(crate) struct AiSettings {
    /// Providers with a saved key.
    configured: Vec<AiProvider>,
    /// The model in use.
    choice: Option<AiChoice>,
}

#[tauri::command]
pub(crate) async fn ai_settings(state: State<'_, AppState>) -> Result<AiSettings> {
    let choice = with_store(&state, Store::ai_choice).await?;
    // Without a credential store no key can be saved.
    let Ok(credentials) = state.credentials() else {
        return Ok(AiSettings {
            configured: Vec::new(),
            choice,
        });
    };
    let configured = blocking(move || {
        let mut found = Vec::new();
        for provider in AiProvider::ALL {
            if credentials.ai_key(provider)?.is_some() {
                found.push(provider);
            }
        }
        Ok(found)
    })
    .await?;
    Ok(AiSettings { configured, choice })
}

/// Saves the key only if the provider accepts it, and returns its models.
#[tauri::command]
pub(crate) async fn save_ai_key(
    state: State<'_, AppState>,
    operation: String,
    provider: AiProvider,
    key: String,
) -> Result<Vec<AiModel>> {
    let key = SecretString::from(key.trim());
    // Before asking the provider, so a key that cannot be saved is not sent.
    let credentials = state.credentials()?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let client = Client::new()?;
    let models = client.models(provider, &key, &running.context).await?;
    blocking(move || credentials.set_ai_key(provider, &key)).await?;
    Ok(models)
}

/// Removes the key and, if it was in use, the choice of its model.
#[tauri::command]
pub(crate) async fn delete_ai_key(state: State<'_, AppState>, provider: AiProvider) -> Result<()> {
    let credentials = state.credentials()?;
    blocking(move || credentials.delete_ai_key(provider)).await?;
    with_store(&state, move |store| match store.ai_choice()? {
        Some(choice) if choice.provider == provider => store.set_ai_choice(None),
        _ => Ok(()),
    })
    .await
}

/// The models of a provider, which also tests its saved key.
#[tauri::command]
pub(crate) async fn list_ai_models(
    state: State<'_, AppState>,
    operation: String,
    provider: AiProvider,
) -> Result<Vec<AiModel>> {
    let credentials = state.credentials()?;
    let key = blocking(move || credentials.ai_key(provider))
        .await?
        .ok_or_else(|| Error::InvalidInput {
            message: "the provider has no API key".into(),
        })?;
    let running = state.begin(&operation, ExecutionContext::with_timeout(Some(TIMEOUT)));
    let client = Client::new()?;
    client.models(provider, &key, &running.context).await
}

#[tauri::command]
pub(crate) async fn choose_ai_model(state: State<'_, AppState>, choice: AiChoice) -> Result<()> {
    with_store(&state, move |store| store.set_ai_choice(Some(&choice))).await
}
