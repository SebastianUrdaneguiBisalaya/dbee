//! The AI providers the user can configure, and what using them spends.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A company whose models the user reaches with their own API key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AiProvider {
    /// OpenAI.
    Openai,
    /// Anthropic.
    Anthropic,
    /// Google Gemini.
    Gemini,
    /// Groq.
    Groq,
}

impl AiProvider {
    /// Every provider, in the order they are shown.
    pub const ALL: [Self; 4] = [Self::Openai, Self::Anthropic, Self::Gemini, Self::Groq];
}

/// Tokens that a provider reported, which the user pays for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Tokens the model read, also the ones from the cache.
    pub input: u64,
    /// How many of `input` came from the cache of the provider. `None` if it
    /// does not tell.
    pub cached: Option<u64>,
    /// Tokens the model wrote, also when reasoning.
    pub output: u64,
    /// Whether these are all of them. A request that was cut can have spent
    /// tokens that were never reported.
    pub complete: bool,
}

impl Usage {
    /// Nothing was asked.
    pub const NONE: Self = Self {
        input: 0,
        cached: None,
        output: 0,
        complete: true,
    };

    /// Something was asked, and nothing reported yet.
    pub const UNKNOWN: Self = Self {
        complete: false,
        ..Self::NONE
    };

    /// Both together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            input: self.input.saturating_add(other.input),
            cached: match (self.cached, other.cached) {
                (Some(one), Some(more)) => Some(one.saturating_add(more)),
                (one, more) => one.or(more),
            },
            output: self.output.saturating_add(other.output),
            complete: self.complete && other.complete,
        }
    }
}
