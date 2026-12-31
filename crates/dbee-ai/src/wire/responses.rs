//! The Responses API of OpenAI.

use dbee_core::{Error, Result, Usage};
use serde_json::{Value, json};

use super::{Call, Reader, Reply, Request, Stop, Turn, arguments, count, failure, text};

pub(super) fn body(request: &Request) -> Value {
    let tools: Vec<_> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.parameters,
            })
        })
        .collect();
    json!({
        "model": request.model,
        "stream": true,
        // OpenAI would keep the conversation otherwise.
        "store": false,
        "instructions": request.system,
        "tools": tools,
        "tool_choice": if request.calls { "auto" } else { "none" },
        "input": request.turns.iter().flat_map(items).collect::<Vec<_>>(),
    })
}

fn items(turn: &Turn) -> Vec<Value> {
    match turn {
        Turn::User(text) => vec![json!({ "role": "user", "content": text })],
        Turn::Assistant(Reply {
            raw: Some(Value::Array(items)),
            ..
        }) => items.clone(),
        Turn::Assistant(reply) => {
            let text = (!reply.text.is_empty())
                .then(|| json!({ "role": "assistant", "content": reply.text }));
            let calls = reply.calls.iter().map(|call| {
                json!({
                    "type": "function_call",
                    "call_id": call.id,
                    "name": call.name,
                    "arguments": call.arguments,
                })
            });
            text.into_iter().chain(calls).collect()
        }
        Turn::Outcomes(outcomes) => outcomes
            .iter()
            .map(|outcome| {
                json!({
                    "type": "function_call_output",
                    "call_id": outcome.call,
                    "output": outcome.content,
                })
            })
            .collect(),
    }
}

#[derive(Default)]
pub(super) struct Stream {
    items: Vec<Value>,
    text: String,
    stop: Stop,
    ended: bool,
    usage: Option<Usage>,
}

impl Reader for Stream {
    fn read(&mut self, event: &Value, on_text: &mut dyn FnMut(&str) -> Result<()>) -> Result<()> {
        // Only the events that end the answer have it, also if it failed.
        let usage = &event["response"]["usage"];
        if let Some(input) = count(usage, "input_tokens") {
            self.usage = Some(Usage {
                input,
                cached: count(&usage["input_tokens_details"], "cached_tokens"),
                output: count(usage, "output_tokens").unwrap_or(0),
                complete: true,
            });
        }
        match text(event, "type") {
            kind @ ("response.output_text.delta" | "response.refusal.delta") => {
                if kind == "response.refusal.delta" {
                    self.stop = Stop::Refused;
                }
                self.text.push_str(text(event, "delta"));
                on_text(text(event, "delta"))?;
            }
            "response.output_item.done" => self.items.push(event["item"].clone()),
            "response.completed" => self.ended = true,
            "response.incomplete" => {
                self.ended = true;
                let reason = text(&event["response"]["incomplete_details"], "reason");
                self.stop = if reason == "content_filter" {
                    Stop::Refused
                } else {
                    Stop::Length
                };
            }
            "response.failed" => return Err(failure(&event["response"]["error"])),
            // Its fields are in the event or inside of it.
            "error" => {
                let nested = &event["error"];
                return Err(failure(if nested.is_object() { nested } else { event }));
            }
            _ => {}
        }
        Ok(())
    }

    fn usage(&self) -> Option<Usage> {
        self.usage
    }

    fn finish(self: Box<Self>) -> Result<Reply> {
        if !self.ended {
            return Err(Error::AiUnreachable);
        }
        // An answer cut short can leave a call unfinished.
        let calls = if self.stop == Stop::Finished {
            self.items
                .iter()
                .filter(|item| text(item, "type") == "function_call")
                .map(|item| Call {
                    id: text(item, "call_id").to_owned(),
                    name: text(item, "name").to_owned(),
                    arguments: arguments(text(item, "arguments")),
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Reply {
            text: self.text,
            calls,
            stop: self.stop,
            raw: Some(self.items.into()),
        })
    }
}
