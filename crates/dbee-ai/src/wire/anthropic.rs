//! The Messages API of Anthropic.

use std::collections::BTreeMap;

use dbee_core::{Error, Result, Usage};
use serde_json::{Value, json};

use super::{Call, Reader, Reply, Request, Stop, Turn, append, arguments, count, failure, text};

// Required by the API. Its reasoning also counts.
const MAX_TOKENS: u32 = 16_000;

pub(super) fn body(request: &Request) -> Value {
    let tools: Vec<_> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "input_schema": tool.parameters,
            })
        })
        .collect();
    json!({
        "model": request.model,
        "max_tokens": MAX_TOKENS,
        "stream": true,
        "system": request.system,
        "tools": tools,
        "tool_choice": { "type": if request.calls { "auto" } else { "none" } },
        "messages": request.turns.iter().filter_map(message).collect::<Vec<_>>(),
    })
}

// `None` for one without content, which the API refuses.
fn message(turn: &Turn) -> Option<Value> {
    let (role, content) = match turn {
        Turn::User(text) => ("user", vec![json!({ "type": "text", "text": text })]),
        Turn::Assistant(Reply {
            raw: Some(Value::Array(blocks)),
            ..
        }) => ("assistant", blocks.clone()),
        Turn::Assistant(reply) => {
            let text =
                (!reply.text.is_empty()).then(|| json!({ "type": "text", "text": reply.text }));
            let calls = reply.calls.iter().map(|call| {
                json!({
                    "type": "tool_use",
                    "id": call.id,
                    "name": call.name,
                    "input": input(&call.arguments),
                })
            });
            ("assistant", text.into_iter().chain(calls).collect())
        }
        Turn::Outcomes(outcomes) => {
            let results = outcomes.iter().map(|outcome| {
                json!({
                    "type": "tool_result",
                    "tool_use_id": outcome.call,
                    "content": outcome.content,
                    "is_error": outcome.failed,
                })
            });
            ("user", results.collect())
        }
    };
    (!content.is_empty()).then(|| json!({ "role": role, "content": content }))
}

// It has to be an object, even if the model did not write one.
fn input(arguments: &str) -> Value {
    serde_json::from_str(arguments)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

#[derive(Default)]
pub(super) struct Stream {
    // Each block and, for a call, the arguments received so far.
    blocks: BTreeMap<u64, (Value, String)>,
    stop: Option<String>,
    ended: bool,
    usage: Option<Usage>,
}

impl Reader for Stream {
    fn read(&mut self, event: &Value, on_text: &mut dyn FnMut(&str) -> Result<()>) -> Result<()> {
        let index = event["index"].as_u64().unwrap_or_default();
        match text(event, "type") {
            "message_start" => {
                let usage = &event["message"]["usage"];
                if let Some(input) = count(usage, "input_tokens") {
                    let cached = count(usage, "cache_read_input_tokens");
                    let written = count(usage, "cache_creation_input_tokens");
                    self.usage = Some(Usage {
                        // It leaves out what has to do with the cache.
                        input: input + cached.unwrap_or(0) + written.unwrap_or(0),
                        cached,
                        output: count(usage, "output_tokens").unwrap_or(0),
                        complete: false,
                    });
                }
            }
            "content_block_start" => {
                let block = event["content_block"].clone();
                self.blocks.insert(index, (block, String::new()));
            }
            "content_block_delta" => {
                let Some((block, partial)) = self.blocks.get_mut(&index) else {
                    return Err(Error::AiFailed { status: None });
                };
                let delta = &event["delta"];
                match text(delta, "type") {
                    "text_delta" => {
                        append(block, "text", text(delta, "text"));
                        on_text(text(delta, "text"))?;
                    }
                    "input_json_delta" => partial.push_str(text(delta, "partial_json")),
                    "thinking_delta" => append(block, "thinking", text(delta, "thinking")),
                    "signature_delta" => block["signature"] = delta["signature"].clone(),
                    _ => {}
                }
            }
            "message_delta" => {
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop = Some(reason.to_owned());
                }
                // It counts from the start of the message.
                if let (Some(usage), Some(output)) =
                    (&mut self.usage, count(&event["usage"], "output_tokens"))
                {
                    usage.output = output;
                    usage.complete = true;
                }
            }
            "message_stop" => self.ended = true,
            "error" => return Err(failure(&event["error"])),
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
        let mut reply = Reply {
            stop: match self.stop.as_deref() {
                Some("max_tokens" | "model_context_window_exceeded") => Stop::Length,
                Some("refusal") => Stop::Refused,
                _ => Stop::Finished,
            },
            ..Reply::default()
        };
        let mut content = Vec::new();
        for (mut block, partial) in self.blocks.into_values() {
            match text(&block, "type") {
                "text" if text(&block, "text").is_empty() => continue,
                "text" => reply.text.push_str(text(&block, "text")),
                "tool_use" => {
                    let arguments = arguments(&partial);
                    block["input"] = input(&arguments);
                    // Any other reason can leave a call unfinished.
                    if self.stop.as_deref() == Some("tool_use") {
                        reply.calls.push(Call {
                            id: text(&block, "id").to_owned(),
                            name: text(&block, "name").to_owned(),
                            arguments,
                        });
                    }
                }
                _ => {}
            }
            content.push(block);
        }
        reply.raw = Some(content.into());
        Ok(reply)
    }
}
