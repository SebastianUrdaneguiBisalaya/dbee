//! The models of each provider.

use std::cmp::Reverse;

use dbee_core::{AiProvider, Error, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A model that can chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AiModel {
    /// How the provider identifies it.
    pub id: String,
    /// Name to show.
    pub name: String,
    /// Whether it is a good choice to start with.
    pub recommended: bool,
}

#[derive(Deserialize)]
struct List {
    data: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    // Only Anthropic names its models.
    display_name: Option<String>,
    // Only the OpenAI-compatible ones say it as a number.
    #[serde(default)]
    created: u64,
    // Groq also lists the models it no longer serves.
    active: Option<bool>,
}

// No provider says which ones to prefer. One that is gone is just not listed.
fn recommended(provider: AiProvider) -> &'static [&'static str] {
    match provider {
        AiProvider::Openai => &["gpt-6.2-sol", "gpt-6.3-astra", "gpt-6-luna"],
        AiProvider::Groq => &[
            "openai/gpt-oss-120b",
            "llama-3.3-70b-versatile",
            "openai/gpt-oss-20b",
        ],
        AiProvider::Anthropic => &["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5"],
        AiProvider::Gemini => &["gemini-helium", "gemini-4-carbon", "gemini-3.5-flash-lite"],
    }
}

// Words in the name of a model that does something other than chat, since the
// OpenAI-compatible lists do not say what each one is for.
const OTHER_USES: &[&str] = &[
    "aqa",
    "audio",
    "babbage",
    "dall",
    "davinci",
    "embed",
    "embedding",
    "embeddings",
    "guard",
    "image",
    "imagen",
    "live",
    "lyria",
    "moderation",
    "orpheus",
    "realtime",
    "robotics",
    "safeguard",
    "sora",
    "speech",
    "transcribe",
    "translate",
    "tts",
    "veo",
    "whisper",
];

pub(crate) fn read(provider: AiProvider, body: &[u8]) -> Result<Vec<AiModel>> {
    let list: List = serde_json::from_slice(body).map_err(|_| Error::AiFailed { status: None })?;
    let preferred = recommended(provider);
    let mut found: Vec<_> = list
        .data
        .into_iter()
        .filter(|entry| entry.active != Some(false))
        .map(|mut entry| {
            // How Gemini starts every one of them.
            if let Some(id) = entry.id.strip_prefix("models/") {
                entry.id = id.to_owned();
            }
            entry
        })
        .filter(|entry| provider == AiProvider::Anthropic || chats(&entry.id))
        .map(|entry| {
            let position = preferred.iter().position(|id| *id == entry.id);
            (position, entry)
        })
        .collect();
    // The recommended in their order and then the newest, or as they were
    // listed if there is no date.
    found.sort_by_key(|(position, entry)| {
        (position.unwrap_or(preferred.len()), Reverse(entry.created))
    });
    Ok(found
        .into_iter()
        .map(|(position, entry)| AiModel {
            name: entry.display_name.unwrap_or_else(|| entry.id.clone()),
            id: entry.id,
            recommended: position.is_some(),
        })
        .collect())
}

fn chats(id: &str) -> bool {
    !id.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| OTHER_USES.contains(&word))
}

#[cfg(test)]
mod tests {
    use dbee_core::AiProvider;

    use super::read;

    fn ids(provider: AiProvider, body: &str) -> Vec<(String, bool)> {
        read(provider, body.as_bytes())
            .unwrap()
            .into_iter()
            .map(|model| (model.id, model.recommended))
            .collect()
    }

    fn listed(id: &str, recommended: bool) -> (String, bool) {
        (id.to_owned(), recommended)
    }

    #[test]
    fn lists_what_chats_with_the_recommended_first() {
        let body = r#"{"object":"list","data":[
            {"id":"gpt-old","created":1,"owned_by":"openai"},
            {"id":"text-embedding-3-large","created":9},
            {"id":"gpt-6.3-astra","created":5},
            {"id":"gpt-image-2","created":9},
            {"id":"gpt-new","created":7},
            {"id":"tts-1-hd","created":9},
            {"id":"omni-moderation-latest","created":9},
            {"id":"gpt-6.2-sol","created":4}
        ]}"#;
        assert_eq!(
            ids(AiProvider::Openai, body),
            [
                listed("gpt-6.2-sol", true),
                listed("gpt-6.3-astra", true),
                listed("gpt-new", false),
                listed("gpt-old", false),
            ]
        );
    }

    #[test]
    fn leaves_out_what_groq_no_longer_serves() {
        let body = r#"{"data":[
            {"id":"gone","created":2,"active":false},
            {"id":"whisper-large-v3","created":2,"active":true},
            {"id":"meta-llama/llama-prompt-guard-2-86m","created":2,"active":true},
            {"id":"openai/gpt-oss-120b","created":1,"active":true}
        ]}"#;
        let expected = [listed("openai/gpt-oss-120b", true)];
        assert_eq!(ids(AiProvider::Groq, body), expected);
    }

    #[test]
    fn reads_the_names_of_the_other_two() {
        let body = r#"{"data":[{"id":"models/gemini-x"},{"id":"models/gemini-helium"}]}"#;
        assert_eq!(
            ids(AiProvider::Gemini, body),
            [listed("gemini-helium", true), listed("gemini-x", false)]
        );
        let body = r#"{"data":[
            {"type":"model","id":"claude-new","display_name":"Claude New","created_at":"2026-01-01T00:00:00Z"},
            {"type":"model","id":"claude-old","display_name":"Claude Old","created_at":"2025-01-01T00:00:00Z"}
        ],"has_more":false}"#;
        let models = read(AiProvider::Anthropic, body.as_bytes()).unwrap();
        let names: Vec<_> = models.iter().map(|model| model.name.as_str()).collect();
        assert_eq!(names, ["Claude New", "Claude Old"]);
    }
}
