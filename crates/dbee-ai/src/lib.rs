//! The AI providers the user configures with their own API key.
//!
//! Two adapters cover the four of them: Anthropic, and the OpenAI-compatible API
//! for OpenAI, Groq and Gemini. This crate is the only one that talks to them,
//! and it never stores a key.

mod client;
mod models;

pub use client::Client;
pub use models::AiModel;
