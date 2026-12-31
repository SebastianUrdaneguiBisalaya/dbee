//! The AI providers the user can configure.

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
