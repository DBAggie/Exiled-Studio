//! A streamed Messages API response put back together (plan step C3).
//!
//! Content blocks are kept as the API sent them (`serde_json::Value`), so
//! the tool loop (C4) can send the assistant turn back unchanged: thinking
//! blocks with their signatures, `fallback` blocks where they appeared, and
//! any block type this client does not know. Only the deltas it knows are
//! applied: `text_delta`, `input_json_delta`, `thinking_delta`,
//! `signature_delta`, `citations_delta`.

use serde_json::{Map, Value};

use super::models::Usage;
use super::sse;

/// What the panel shows while a response streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress<'a> {
    /// The response started; the model answering (a fallback model when
    /// one serves the request from the start).
    Started {
        /// The model.
        model: &'a str,
    },
    /// Answer text.
    Text(&'a str),
    /// The model is thinking (its text is not shown).
    Thinking,
    /// The model is calling a tool.
    ToolUse {
        /// The tool's name.
        name: &'a str,
    },
    /// A model declined and another continued (server-side fallback).
    Fallback {
        /// The model that declined.
        from: &'a str,
        /// The model that continued.
        to: &'a str,
    },
}

/// A finished response.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Message {
    /// The message ID.
    pub id: String,
    /// The model that produced it (`response.model`).
    pub model: String,
    /// Its content blocks, as sent.
    pub content: Vec<Value>,
    /// Why it stopped (`end_turn`, `tool_use`, `max_tokens`, `refusal`,
    /// `pause_turn`, ...); `None` if the stream ended without saying.
    pub stop_reason: Option<String>,
    /// The refusal's details, informational only.
    pub stop_details: Option<Value>,
    /// Its token counts.
    pub usage: Usage,
    /// The `tool_use` blocks whose streamed input was not a JSON object:
    /// their IDs. Their `input` is `{}`; the tool loop answers each with
    /// an error result instead of running it.
    pub bad_tool_inputs: Vec<String>,
}

/// Why a stream could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StreamError {
    /// An event that is not the JSON its name says.
    #[error("a stream event could not be read: {0}")]
    Malformed(&'static str),
    /// The API sent an `error` event: its type and message.
    #[error("{kind}: {message}")]
    Api {
        /// The error's type (`overloaded_error`, ...).
        kind: String,
        /// Its message.
        message: String,
    },
    /// The SSE caps or encoding.
    #[error(transparent)]
    Sse(#[from] sse::SseError),
}

/// Puts a response together from its events.
#[derive(Debug, Default)]
pub struct Builder {
    message: Message,
    /// Each open `tool_use` block's input so far, by block index.
    partial: Vec<(usize, String)>,
    started: bool,
    stopped: bool,
}

fn usage_from(value: &Value, usage: &mut Usage) {
    let read = |key: &str| value.get(key).and_then(Value::as_u64);
    if let Some(n) = read("input_tokens") {
        usage.input = n;
    }
    if let Some(n) = read("output_tokens") {
        usage.output = n;
    }
    if let Some(n) = read("cache_creation_input_tokens") {
        usage.cache_write = n;
    }
    if let Some(n) = read("cache_read_input_tokens") {
        usage.cache_read = n;
    }
}

fn append(block: &mut Value, key: &str, text: &str) {
    if let Some(map) = block.as_object_mut() {
        let entry = map
            .entry(key.to_owned())
            .or_insert_with(|| Value::String(String::new()));
        if let Value::String(s) = entry {
            s.push_str(text);
        } else {
            *entry = Value::String(text.to_owned());
        }
    }
}

impl Builder {
    /// A builder for a new response.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `message_stop` arrived.
    #[must_use]
    pub const fn stopped(&self) -> bool {
        self.stopped
    }

    /// Applies one event, telling `progress` what to show.
    ///
    /// # Errors
    /// [`StreamError::Malformed`] for an event that is not the JSON its
    /// name says; [`StreamError::Api`] for an `error` event.
    pub fn apply(
        &mut self,
        event: &sse::Event,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<(), StreamError> {
        if event.name == "ping" {
            return Ok(());
        }
        let value: Value =
            serde_json::from_str(&event.data).map_err(|_| StreamError::Malformed("json"))?;
        let kind = if event.name.is_empty() {
            value
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
        } else {
            event.name.as_str()
        };
        match kind {
            "message_start" => self.start(&value, progress),
            "content_block_start" => self.block_start(&value, progress),
            "content_block_delta" => self.delta(&value, progress),
            "content_block_stop" => self.block_stop(&value),
            "message_delta" => {
                if let Some(delta) = value.get("delta") {
                    if let Some(reason) = delta.get("stop_reason").and_then(Value::as_str) {
                        self.message.stop_reason = Some(reason.to_owned());
                    }
                    if let Some(details) = delta.get("stop_details").filter(|d| !d.is_null()) {
                        self.message.stop_details = Some(details.clone());
                    }
                }
                if let Some(usage) = value.get("usage") {
                    usage_from(usage, &mut self.message.usage);
                }
                Ok(())
            }
            "message_stop" => {
                self.stopped = true;
                Ok(())
            }
            "error" => {
                let error = value.get("error");
                let text = |key: &str| {
                    error
                        .and_then(|e| e.get(key))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                Err(StreamError::Api {
                    kind: text("type"),
                    message: text("message"),
                })
            }
            // Events this client does not know are skipped, as the API's
            // versioning policy asks.
            _ => Ok(()),
        }
    }

    fn start(
        &mut self,
        value: &Value,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<(), StreamError> {
        let message = value
            .get("message")
            .ok_or(StreamError::Malformed("message_start"))?;
        let text = |key: &str| {
            message
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        self.message.id = text("id");
        self.message.model = text("model");
        if let Some(usage) = message.get("usage") {
            usage_from(usage, &mut self.message.usage);
        }
        self.started = true;
        progress(Progress::Started {
            model: &self.message.model,
        });
        Ok(())
    }

    fn index(value: &Value) -> Result<usize, StreamError> {
        value
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|i| usize::try_from(i).ok())
            .ok_or(StreamError::Malformed("index"))
    }

    fn block_start(
        &mut self,
        value: &Value,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<(), StreamError> {
        let index = Self::index(value)?;
        let block = value
            .get("content_block")
            .filter(|b| b.is_object())
            .ok_or(StreamError::Malformed("content_block"))?
            .clone();
        // Blocks arrive in order; an index past the end is malformed.
        if index != self.message.content.len() {
            return Err(StreamError::Malformed("index order"));
        }
        let kind = block
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match kind {
            "tool_use" => {
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                progress(Progress::ToolUse { name });
                self.partial.push((index, String::new()));
            }
            "thinking" | "redacted_thinking" => progress(Progress::Thinking),
            "fallback" => {
                let model = |side: &str| {
                    block
                        .get(side)
                        .and_then(|s| s.get("model"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                };
                progress(Progress::Fallback {
                    from: model("from"),
                    to: model("to"),
                });
            }
            "text" => {
                if let Some(text) = block.get("text").and_then(Value::as_str)
                    && !text.is_empty()
                {
                    progress(Progress::Text(text));
                }
            }
            _ => {}
        }
        self.message.content.push(block);
        Ok(())
    }

    fn delta(
        &mut self,
        value: &Value,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<(), StreamError> {
        let index = Self::index(value)?;
        let delta = value.get("delta").ok_or(StreamError::Malformed("delta"))?;
        let field = |key: &str| delta.get(key).and_then(Value::as_str).unwrap_or_default();
        let kind = field("type");
        if kind == "input_json_delta" {
            let part = self
                .partial
                .iter_mut()
                .find(|(i, _)| *i == index)
                .ok_or(StreamError::Malformed("input_json_delta"))?;
            part.1.push_str(field("partial_json"));
            return Ok(());
        }
        let block = self
            .message
            .content
            .get_mut(index)
            .ok_or(StreamError::Malformed("delta index"))?;
        match kind {
            "text_delta" => {
                let text = field("text");
                append(block, "text", text);
                progress(Progress::Text(text));
            }
            "thinking_delta" => append(block, "thinking", field("thinking")),
            "signature_delta" => append(block, "signature", field("signature")),
            "citations_delta" => {
                if let (Some(citation), Some(map)) = (delta.get("citation"), block.as_object_mut())
                {
                    let list = map
                        .entry("citations")
                        .or_insert_with(|| Value::Array(Vec::new()));
                    if let Value::Array(items) = list {
                        items.push(citation.clone());
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn block_stop(&mut self, value: &Value) -> Result<(), StreamError> {
        let index = Self::index(value)?;
        let Some(at) = self.partial.iter().position(|(i, _)| *i == index) else {
            return Ok(());
        };
        let (_, json) = self.partial.swap_remove(at);
        let input = if json.trim().is_empty() {
            Some(Value::Object(Map::new()))
        } else {
            serde_json::from_str::<Value>(&json)
                .ok()
                .filter(Value::is_object)
        };
        let block = self
            .message
            .content
            .get_mut(index)
            .and_then(Value::as_object_mut)
            .ok_or(StreamError::Malformed("block_stop index"))?;
        let ok = input.is_some();
        block.insert(
            "input".to_owned(),
            input.unwrap_or_else(|| Value::Object(Map::new())),
        );
        if !ok {
            let id = block
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            self.message.bad_tool_inputs.push(id);
        }
        Ok(())
    }

    /// The response so far: whole after `message_stop`, cut short before
    /// it (the caller decides what a cut-short response means).
    #[must_use]
    pub fn finish(mut self) -> Message {
        // A tool_use block whose stop never came has unfinished input.
        for (index, _) in std::mem::take(&mut self.partial) {
            if let Some(block) = self
                .message
                .content
                .get_mut(index)
                .and_then(Value::as_object_mut)
            {
                block.insert("input".to_owned(), Value::Object(Map::new()));
                let id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.message.bad_tool_inputs.push(id);
            }
        }
        self.message
    }

    /// Whether `message_start` arrived.
    #[must_use]
    pub const fn started(&self) -> bool {
        self.started
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(stream: &str) -> (Result<Message, StreamError>, Vec<String>) {
        let mut parser = sse::Parser::new(sse::Caps::CLIENT);
        let mut events = Vec::new();
        let mut shown = Vec::new();
        if let Err(e) = parser.feed(stream.as_bytes(), &mut events) {
            return (Err(e.into()), shown);
        }
        let mut builder = Builder::new();
        for event in &events {
            let mut log = |p: Progress<'_>| shown.push(format!("{p:?}"));
            if let Err(e) = builder.apply(event, &mut log) {
                return (Err(e), shown);
            }
        }
        (Ok(builder.finish()), shown)
    }

    const TOOL_TURN: &str = concat!(
        "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"model\":\"claude-opus-5-5\",\"content\":[],\"usage\":{\"input_tokens\":10,\"cache_creation_input_tokens\":2000,\"cache_read_input_tokens\":0,\"output_tokens\":1}}}\n\n",
        "event: ping\ndata: {\"type\":\"ping\"}\n\n",
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2ln\"}}\n\n",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Let me \"}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"look.\"}}\n\n",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"get_build\",\"input\":{}}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"sum\"}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"mary\\\": true}\"}}\n\n",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":2}\n\n",
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":42}}\n\n",
        "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
    );

    #[test]
    fn the_fuzz_seed_should_read_as_the_same_tool_turn() {
        let seed = include_str!("../../tests/fixtures/claude/tool-turn.sse");
        let (from_seed, _) = run(seed);
        let (from_test, _) = run(TOOL_TURN);
        assert!(from_seed.is_ok());
        assert_eq!(from_seed, from_test);
    }

    #[test]
    fn a_tool_turn_should_be_put_back_together() {
        let (message, shown) = run(TOOL_TURN);
        let message = message.unwrap_or_default();
        assert_eq!(message.id, "msg_1");
        assert_eq!(message.model, "claude-opus-5-5");
        assert_eq!(message.stop_reason.as_deref(), Some("tool_use"));
        assert_eq!(
            message.usage,
            Usage {
                input: 10,
                output: 42,
                cache_write: 2000,
                cache_read: 0
            }
        );
        assert_eq!(
            message.content,
            vec![
                serde_json::json!({"type": "thinking", "thinking": "", "signature": "c2ln"}),
                serde_json::json!({"type": "text", "text": "Let me look."}),
                serde_json::json!({"type": "tool_use", "id": "toolu_1", "name": "get_build", "input": {"summary": true}}),
            ]
        );
        assert!(message.bad_tool_inputs.is_empty());
        assert_eq!(
            shown,
            vec![
                "Started { model: \"claude-opus-5-5\" }",
                "Thinking",
                "Text(\"Let me \")",
                "Text(\"look.\")",
                "ToolUse { name: \"get_build\" }",
            ]
        );
    }

    #[test]
    fn a_tool_input_that_is_not_an_object_should_be_reported() {
        let stream = TOOL_TURN.replace("mary\\\": true}", "mary\\\": tr");
        assert_ne!(stream, TOOL_TURN);
        let (message, _) = run(&stream);
        let message = message.unwrap_or_default();
        assert_eq!(message.bad_tool_inputs, vec!["toolu_1".to_owned()]);
        assert_eq!(
            message.content.get(2).and_then(|b| b.get("input")),
            Some(&serde_json::json!({}))
        );
    }

    #[test]
    fn a_fallback_and_a_refusal_should_be_kept() {
        let stream = concat!(
            "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m\",\"model\":\"claude-opus-5\",\"usage\":{\"input_tokens\":5}}}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"fallback\",\"from\":{\"model\":\"claude-opus-5-5\"},\"to\":{\"model\":\"claude-opus-5\"}}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\",\"stop_details\":{\"category\":\"cyber\"}},\"usage\":{\"output_tokens\":0}}\n\n",
            "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
        );
        let (message, shown) = run(stream);
        let message = message.unwrap_or_default();
        assert_eq!(message.stop_reason.as_deref(), Some("refusal"));
        assert_eq!(
            message.stop_details,
            Some(serde_json::json!({"category": "cyber"}))
        );
        assert_eq!(
            message.content.first().and_then(|b| b.get("type")),
            Some(&serde_json::json!("fallback"))
        );
        assert!(
            shown.contains(
                &"Fallback { from: \"claude-opus-5-5\", to: \"claude-opus-5\" }".to_owned()
            )
        );
    }

    #[test]
    fn an_error_event_and_bad_events_should_be_errors() {
        let (error, _) = run(
            "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n",
        );
        assert_eq!(
            error,
            Err(StreamError::Api {
                kind: "overloaded_error".into(),
                message: "Overloaded".into()
            })
        );
        let (bad, _) =
            run("event: content_block_start\ndata: {\"index\":3,\"content_block\":{}}\n\n");
        assert_eq!(bad, Err(StreamError::Malformed("index order")));
        let (bad, _) = run("event: message_start\ndata: not json\n\n");
        assert_eq!(bad, Err(StreamError::Malformed("json")));
    }

    #[test]
    fn unknown_events_and_blocks_should_be_kept_or_skipped() {
        let stream = concat!(
            "event: message_start\ndata: {\"message\":{\"id\":\"m\",\"model\":\"x\"}}\n\n",
            "event: something_new\ndata: {\"a\":1}\n\n",
            "event: content_block_start\ndata: {\"index\":0,\"content_block\":{\"type\":\"new_block\",\"x\":1}}\n\n",
            "event: content_block_delta\ndata: {\"index\":0,\"delta\":{\"type\":\"new_delta\"}}\n\n",
            "event: content_block_stop\ndata: {\"index\":0}\n\n",
        );
        let (message, _) = run(stream);
        let message = message.unwrap_or_default();
        assert_eq!(
            message.content,
            vec![serde_json::json!({"type": "new_block", "x": 1})]
        );
        assert_eq!(message.stop_reason, None);
    }
}
