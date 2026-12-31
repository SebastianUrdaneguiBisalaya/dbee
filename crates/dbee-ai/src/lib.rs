//! The AI providers the user configures with their own API key.
//!
//! Two adapters cover the four of them: Anthropic, and the OpenAI-compatible API
//! for OpenAI, Groq and Gemini. A model answers questions about a database by
//! using tools, and only this crate decides what it is told. It is also the only
//! one that talks to the providers, and it never stores a key.

mod chat;
mod client;
mod models;
mod rows;
mod sse;
#[cfg(test)]
mod testing;
mod tools;
mod wire;

pub use chat::{ChatEnd, ChatEvent, ChatMessage, MAX_MESSAGES, Question};
pub use client::Client;
pub use models::AiModel;
pub use rows::{Analysis, SharedRows};
