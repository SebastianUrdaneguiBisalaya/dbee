//! The Chat Completions API, as Gemini and Groq offer it.

use dbee_core::{Error, Result, Usage};
use serde_json::{Value, json};

use super::{Call, Reader, Reply, Request, Stop, Turn, append, arguments, count, failure, text};

pub(super) fn body(request: &Request) -> Value {
    let tools: Vec<_> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.parameters,
                },
            })
        })
        .collect();
    let mut messages = vec![json!({ "role": "system", "content": request.system })];
    messages.extend(request.turns.iter().flat_map(turn_messages));
    json!({
        "model": request.model,
        "stream": true,
        "stream_options": { "include_usage": true },
        "tools": tools,
        "tool_choice": if request.calls { "auto" } else { "none" },
        "messages": messages,
    })
}

fn turn_messages(turn: &Turn) -> Vec<Value> {
    match turn {
        Turn::User(text) => vec![json!({ "role": "user", "content": text })],
        Turn::Assistant(Reply { raw: Some(raw), .. }) => vec![raw.clone()],
        Turn::Assistant(reply) => {
            let calls = reply.calls.iter().map(|call| {
                json!({
                    "id": call.id,
                    "type": "function",
                    "function": { "name": call.name, "arguments": call.arguments },
                })
            });
            vec![message(&reply.text, calls.collect())]
        }
        Turn::Outcomes(outcomes) => outcomes
            .iter()
            .map(|outcome| {
                json!({
                    "role": "tool",
                    "tool_call_id": outcome.call,
                    "content": outcome.content,
                })
            })
            .collect(),
    }
}

fn message(text: &str, calls: Vec<Value>) -> Value {
    let mut message = json!({ "role": "assistant", "content": text });
    if !calls.is_empty() {
        message["tool_calls"] = calls.into();
    }
    message
}

#[derive(Default)]
pub(super) struct Stream {
    text: String,
    // The position each call was sent with, and the call so far.
    calls: Vec<(Option<u64>, Value)>,
    // Set by the last event of the answer.
    stop: Option<Stop>,
    usage: Option<Usage>,
}

impl Stream {
    // Adds a piece of a call. Fields that are not known are kept: Gemini signs
    // each call in one of them and refuses the call without it.
    fn add(&mut self, piece: &Value) {
        let index = piece["index"].as_u64();
        let id = text(piece, "id");
        let started = self.calls.iter().rposition(|(position, call)| {
            // Gemini can send several calls with the same position.
            (index.is_none() || *position == index) && (id.is_empty() || text(call, "id") == id)
        });
        let started = started.unwrap_or_else(|| {
            let call = json!({
                "id": format!("call_{}", self.calls.len()),
                "type": "function",
                "function": { "name": "", "arguments": "" },
            });
            self.calls.push((index, call));
            self.calls.len() - 1
        });
        let call = &mut self.calls[started].1;
        for (key, value) in piece.as_object().into_iter().flatten() {
            match key.as_str() {
                "index" => {}
                "function" => {
                    for part in ["name", "arguments"] {
                        append(&mut call["function"], part, text(value, part));
                    }
                }
                "id" | "type" if value.as_str().is_none_or(str::is_empty) => {}
                _ => call[key] = value.clone(),
            }
        }
    }
}

impl Reader for Stream {
    fn read(&mut self, event: &Value, on_text: &mut dyn FnMut(&str) -> Result<()>) -> Result<()> {
        // Groq also has a place of its own. Each one counts from the start.
        for usage in [&event["x_groq"]["usage"], &event["usage"]] {
            if let Some(input) = count(usage, "prompt_tokens") {
                let written = count(usage, "completion_tokens").unwrap_or(0);
                // Gemini can count its reasoning only in the total.
                let rest = count(usage, "total_tokens")
                    .unwrap_or(0)
                    .saturating_sub(input);
                self.usage = Some(Usage {
                    input,
                    cached: count(&usage["prompt_tokens_details"], "cached_tokens"),
                    output: written.max(rest),
                    complete: false,
                });
            }
        }
        if event["error"].is_object() {
            return Err(failure(&event["error"]));
        }
        // The last event can bring only the usage.
        let choice = &event["choices"][0];
        let delta = &choice["delta"];
        let more = text(delta, "content");
        if !more.is_empty() {
            self.text.push_str(more);
            on_text(more)?;
        }
        for piece in delta["tool_calls"].as_array().into_iter().flatten() {
            self.add(piece);
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.stop = Some(match reason {
                "length" => Stop::Length,
                "content_filter" => Stop::Refused,
                _ => Stop::Finished,
            });
        }
        Ok(())
    }

    fn usage(&self) -> Option<Usage> {
        self.usage.map(|usage| Usage {
            // Gemini reports them while it writes.
            complete: self.stop.is_some(),
            ..usage
        })
    }

    fn finish(self: Box<Self>) -> Result<Reply> {
        let stop = self.stop.ok_or(Error::AiUnreachable)?;
        let mut written: Vec<Value> = self.calls.into_iter().map(|(_, call)| call).collect();
        let mut calls = Vec::new();
        for call in &mut written {
            let arguments = arguments(text(&call["function"], "arguments"));
            call["function"]["arguments"] = arguments.clone().into();
            calls.push(Call {
                id: text(call, "id").to_owned(),
                name: text(&call["function"], "name").to_owned(),
                arguments,
            });
        }
        // An answer cut short can leave a call unfinished.
        if stop != Stop::Finished {
            calls.clear();
        }
        Ok(Reply {
            raw: Some(message(&self.text, written)),
            text: self.text,
            calls,
            stop,
        })
    }
}
