//! What every provider understands, before it is written as each one wants it.

mod anthropic;
mod completions;
mod responses;

use dbee_core::{AiProvider, Error, Result, Usage};
use serde_json::Value;

use crate::tools::Tool;

/// One step of a conversation.
pub(crate) enum Turn {
    User(String),
    Assistant(Reply),
    /// The outcome of every call of the reply before it.
    Outcomes(Vec<Outcome>),
}

/// What the model answered.
#[derive(Default)]
pub(crate) struct Reply {
    pub(crate) text: String,
    pub(crate) calls: Vec<Call>,
    pub(crate) stop: Stop,
    /// The reply as the provider wrote it, which must go back unchanged: it
    /// can hold signed reasoning. `None` for one of an earlier answer.
    pub(crate) raw: Option<Value>,
}

/// Why the model stopped.
#[derive(Default, PartialEq)]
pub(crate) enum Stop {
    #[default]
    Finished,
    Length,
    Refused,
}

/// A tool the model wants to use.
pub(crate) struct Call {
    pub(crate) id: String,
    pub(crate) name: String,
    /// JSON written by the model, so it can be invalid.
    pub(crate) arguments: String,
}

pub(crate) struct Outcome {
    pub(crate) call: String,
    pub(crate) content: String,
    pub(crate) failed: bool,
}

/// A request for the next reply.
pub(crate) struct Request<'a> {
    pub(crate) model: &'a str,
    pub(crate) system: &'a str,
    pub(crate) turns: &'a [Turn],
    pub(crate) tools: &'a [Tool],
    /// Whether the model can still use them. They are sent anyway, since the
    /// conversation mentions them.
    pub(crate) calls: bool,
}

/// Builds a reply from the events of its stream.
pub(crate) trait Reader: Send {
    /// Reads one event, passing on the text it adds.
    fn read(&mut self, event: &Value, text: &mut dyn FnMut(&str) -> Result<()>) -> Result<()>;

    /// The tokens reported so far, or `None` if there are none yet.
    fn usage(&self) -> Option<Usage>;

    /// The whole reply, or [`Error::AiUnreachable`] if the stream was cut.
    fn finish(self: Box<Self>) -> Result<Reply>;
}

/// Where a provider receives `request`, its body, and what reads the answer.
pub(crate) fn encode(
    provider: AiProvider,
    request: &Request,
) -> (&'static str, Value, Box<dyn Reader>) {
    match provider {
        AiProvider::Anthropic => (
            "/messages",
            anthropic::body(request),
            Box::<anthropic::Stream>::default(),
        ),
        // Its newer models only use tools and reason at once through this one.
        AiProvider::Openai => (
            "/responses",
            responses::body(request),
            Box::<responses::Stream>::default(),
        ),
        AiProvider::Gemini | AiProvider::Groq => (
            "/chat/completions",
            completions::body(request),
            Box::<completions::Stream>::default(),
        ),
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

// A number that no request can reach is not one of tokens.
fn count(usage: &Value, key: &str) -> Option<u64> {
    let tokens = usage[key].as_u64()?;
    u32::try_from(tokens).is_ok().then_some(tokens)
}

fn append(value: &mut Value, key: &str, more: &str) {
    if let Some(Value::String(current)) = value.get_mut(key) {
        current.push_str(more);
    } else if let Some(object) = value.as_object_mut() {
        object.insert(key.to_owned(), more.into());
    }
}

// Models leave out the arguments of a call that needs none.
fn arguments(written: &str) -> String {
    let written = written.trim();
    if written.is_empty() { "{}" } else { written }.to_owned()
}

// An error sent once the answer had started. What it says is left out, as in
// any other error of a provider.
fn failure(error: &Value) -> Error {
    let named = |name: &str| {
        ["type", "code"]
            .iter()
            .any(|key| text(error, key).contains(name))
    };
    if named("rate_limit") || named("insufficient_quota") {
        return Error::AiLimited;
    }
    let status = match error["code"].as_u64().or(error["status_code"].as_u64()) {
        None if named("overloaded") => Some(529),
        code => code.and_then(|code| u16::try_from(code).ok()),
    };
    match status {
        Some(429) => Error::AiLimited,
        status => Error::AiFailed { status },
    }
}
