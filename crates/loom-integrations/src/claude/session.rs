//! The assistant's conversation and its tool loop, for the API engine
//! (ADR-017 Amendment 2; plan step C4).
//!
//! - **The tools**: the app's (origin `assistant`) and the knowledge
//!   server's when it runs, fixed at the conversation's first message so
//!   the prompt's prefix never changes.
//! - **Caps**: each tool result at [`RESULT_CAP`] characters, with a note
//!   that it was cut; all of one message's results at [`TURN_CAP`].
//! - **Rounds**: at most [`MAX_ROUNDS`] tool rounds per message.
//! - **Cache**: breakpoints on the last tool and the system prompt, and
//!   the growing conversation by automatic caching.
//! - **Append-only**: turns are only added, never edited, so the model's
//!   thinking stays valid (the one exception: a refused message is taken
//!   back, since nothing after it was kept). The screen the user is on goes
//!   in as a system turn when it changes.
//! - **Nothing is kept** after the conversation is dropped, and nothing
//!   here logs.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::api::{ApiError, Client, Connect, Effort, Request, Role, Turn};
use super::key::Secret;
use super::message::{Message, Progress};
use super::models::{self, Cost};
use super::tools::{ToolOutput, ToolSource};

/// The system prompt, versioned with the file's name.
pub const SYSTEM_PROMPT: &str = include_str!("../../prompts/assistant.v1.md");
/// The prompt's version, for the eval's record (plan step C9).
pub const PROMPT_VERSION: &str = "assistant.v1";
/// The most characters of one tool result sent to the model.
pub const RESULT_CAP: usize = 40_000;
/// The most characters of tool results for one user message.
pub const TURN_CAP: usize = 160_000;
/// The most tool rounds for one user message.
pub const MAX_ROUNDS: usize = 12;
/// The most output tokens of one answer, thinking included.
pub const MAX_TOKENS: u32 = 32_000;
/// The longest message the user may send, in characters.
pub const MAX_QUESTION: usize = 20_000;
/// The longest screen name passed to the model.
const MAX_SCREEN: usize = 40;

/// What sends one request: the API client with its key, or a scripted
/// model in tests.
pub trait Engine {
    /// Sends `request` and returns the whole answer.
    ///
    /// # Errors
    /// [`ApiError`].
    fn send(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Message, ApiError>;
}

/// The API engine: the client, permission to connect, and the key.
pub struct ApiEngine<'a> {
    /// The client.
    pub client: &'a Client,
    /// Permission to connect.
    pub connect: &'a Connect,
    /// The key.
    pub key: &'a Secret,
}

impl Engine for ApiEngine<'_> {
    fn send(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Message, ApiError> {
        self.client
            .stream(self.connect, self.key, request, cancel, progress)
    }
}

/// What the panel shows as the assistant works. Both engines give these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantEvent {
    /// Answer text, as it streams.
    Text(String),
    /// The model is thinking.
    Thinking,
    /// A tool is running.
    ToolStarted {
        /// Its name.
        name: String,
    },
    /// A tool finished.
    ToolFinished {
        /// Its name.
        name: String,
        /// Whether it answered with an error.
        is_error: bool,
        /// The characters it gave and how many were sent, when it was cut.
        cut: Option<(usize, usize)>,
    },
    /// A model declined and another continued.
    Fallback {
        /// The model that declined.
        from: String,
        /// The model that continued.
        to: String,
    },
    /// The estimated cost so far.
    Cost {
        /// This message's.
        message: Cost,
        /// The conversation's.
        conversation: Cost,
        /// Whether some answer came from a model without a price, so the
        /// estimate is low.
        partial: bool,
    },
}

/// How a message ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The model answered.
    Answered,
    /// The model declined; the message was taken back. The tools that
    /// ran first are counted: a change request one of them made still
    /// waits for the user.
    Refused {
        /// How many tools ran before the model declined.
        tools_run: usize,
    },
    /// The conversation is longer than the model reads: start a new one.
    ContextFull,
    /// The answer reached its output limit and was cut off.
    CutOff,
    /// The tool rounds ran out before the model answered.
    RoundLimit,
}

/// One conversation: its settings, history, tools, and cost.
pub struct Conversation {
    model: String,
    effort: Effort,
    history: Vec<Turn>,
    tools: Option<Vec<Value>>,
    screen: Option<String>,
    cost: Cost,
    partial: bool,
}

/// `text` cut to at most `cap` characters, with a note saying so; the
/// characters it had and sent when it was cut.
fn cap(text: String, cap: usize) -> (String, Option<(usize, usize)>) {
    let total = text.chars().count();
    if total <= cap {
        return (text, None);
    }
    let mut out: String = text.chars().take(cap).collect();
    out.push_str(&format!(
        "\n[Exiled Studio: cut short. The first {cap} of {total} characters were sent. Ask for less to see the rest.]"
    ));
    (out, Some((total, cap)))
}

fn tool_result(id: &str, output: &ToolOutput) -> Value {
    json!({
        "type": "tool_result",
        "tool_use_id": id,
        "content": output.text,
        "is_error": output.is_error,
    })
}

fn text(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

/// The screen's name as the model reads it: letters, digits, and spaces
/// only, at most [`MAX_SCREEN`] characters (it comes from the app, but the
/// model reads it as the application's words).
fn screen_name(screen: &str) -> String {
    let name: String = screen
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .take(MAX_SCREEN)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "unknown".to_owned()
    } else {
        name.to_owned()
    }
}

/// An answer cut off by its output limit may end in a thinking block
/// without its signature, which the API refuses when it is sent back:
/// such blocks are dropped.
fn signed_only(content: Vec<Value>) -> Vec<Value> {
    content
        .into_iter()
        .filter(|b| {
            let kept = |key: &str| {
                b.get(key)
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
            };
            match b.get("type").and_then(Value::as_str) {
                Some("thinking") => kept("signature"),
                Some("redacted_thinking") => kept("data"),
                _ => true,
            }
        })
        .collect()
}

/// The conversation as it was before a message, to take the message back.
struct Mark {
    len: usize,
    last: Option<Turn>,
    screen: Option<String>,
}

impl Conversation {
    /// A new conversation with `model` and `effort`.
    #[must_use]
    pub fn new(model: &str, effort: Effort) -> Self {
        Self {
            model: model.to_owned(),
            effort,
            history: Vec::new(),
            tools: None,
            screen: None,
            cost: Cost::default(),
            partial: false,
        }
    }

    /// The turns so far.
    #[must_use]
    pub fn history(&self) -> &[Turn] {
        &self.history
    }

    /// The estimated cost so far.
    #[must_use]
    pub const fn cost(&self) -> Cost {
        self.cost
    }

    /// Whether some answer came from a model without a price, so the
    /// estimate is low.
    #[must_use]
    pub const fn cost_partial(&self) -> bool {
        self.partial
    }

    /// The tools, fixed at the first message: each source's, a name
    /// already taken skipped, the last one marked as a cache breakpoint.
    fn tools(&mut self, sources: &[&dyn ToolSource]) -> Vec<Value> {
        if let Some(tools) = &self.tools {
            return tools.clone();
        }
        let mut tools: Vec<Value> = Vec::new();
        for source in sources {
            for tool in source.tools() {
                let name = tool.get("name").cloned();
                if !tools.iter().any(|t| t.get("name") == name.as_ref()) {
                    tools.push(tool);
                }
            }
        }
        if let Some(last) = tools.last_mut().and_then(Value::as_object_mut) {
            last.insert("cache_control".into(), json!({"type": "ephemeral"}));
        }
        self.tools = Some(tools.clone());
        tools
    }

    fn request(&self, tools: Vec<Value>) -> Request {
        Request {
            model: self.model.clone(),
            max_tokens: MAX_TOKENS,
            system: vec![
                json!({"type": "text", "text": SYSTEM_PROMPT, "cache_control": {"type": "ephemeral"}}),
            ],
            tools,
            messages: self.history.clone(),
            effort: self.effort,
            cache: true,
        }
    }

    /// Adds the user's message, with the screen when it changed. After a
    /// message that ended on tool results (an error, a cancel, the round
    /// limit), the new text joins that user turn, after its results.
    /// The first message's screen goes in the user turn (a conversation
    /// does not start with a system turn); later changes are system turns.
    fn push_question(&mut self, screen: &str, question: &str) {
        let screen = screen_name(screen);
        let screen_note = (self.screen.as_deref() != Some(screen.as_str()))
            .then(|| format!("The user is on the {screen} screen of Exiled Studio."));
        self.screen = Some(screen);
        if self.history.is_empty() {
            let mut content = Vec::new();
            if let Some(note) = screen_note {
                content.push(text(&format!("[Exiled Studio] {note}")));
            }
            content.push(text(question));
            self.history.push(Turn {
                role: Role::User,
                content,
            });
            return;
        }
        if let Some(last) = self.history.last_mut()
            && last.role == Role::User
        {
            if let Some(note) = screen_note {
                last.content.push(text(&format!("[Exiled Studio] {note}")));
            }
            last.content.push(text(question));
            return;
        }
        if let Some(note) = screen_note {
            self.history.push(Turn {
                role: Role::System,
                content: vec![text(&note)],
            });
        }
        self.history.push(Turn {
            role: Role::User,
            content: vec![text(question)],
        });
    }

    fn mark(&self) -> Mark {
        Mark {
            len: self.history.len(),
            last: self.history.last().cloned(),
            screen: self.screen.clone(),
        }
    }

    /// Takes the message back to `mark`.
    fn rollback(&mut self, mark: Mark) {
        self.history.truncate(mark.len);
        if let (Some(last), Some(saved)) = (self.history.last_mut(), mark.last) {
            // The question may have joined the last turn.
            *last = saved;
        }
        self.screen = mark.screen;
    }

    fn add_cost(&mut self, message: &Message, this: &mut Cost) {
        match models::estimate(&message.model, message.usage) {
            Some(cost) => {
                *this = this.plus(cost);
                self.cost = self.cost.plus(cost);
            }
            None => self.partial = true,
        }
    }

    /// Asks `question` from the `screen` the user is on, running the tools
    /// the model calls, until it answers, declines, or a limit is reached.
    ///
    /// # Errors
    /// [`ApiError`]: the request failed or was cancelled. The conversation
    /// stays usable: a message that failed before any answer is taken
    /// back (the panel keeps its text to send again); otherwise the next
    /// message continues it. [`ApiError::InvalidRequest`] for a message
    /// that is empty or longer than [`MAX_QUESTION`].
    pub fn ask(
        &mut self,
        engine: &dyn Engine,
        sources: &[&dyn ToolSource],
        screen: &str,
        question: &str,
        cancel: &AtomicBool,
        on: &mut dyn FnMut(AssistantEvent),
    ) -> Result<Outcome, ApiError> {
        let question = question.trim();
        if question.is_empty() || question.chars().count() > MAX_QUESTION {
            return Err(ApiError::InvalidRequest(format!(
                "a message must have 1 to {MAX_QUESTION} characters"
            )));
        }
        let mut mark = Some(self.mark());
        let mut refusal_mark = Some(self.mark());
        let tools = self.tools(sources);
        self.push_question(screen, question);
        let mut spent = Cost::default();
        let mut sent = 0usize;
        let mut tools_run = 0usize;
        for round in 1..=MAX_ROUNDS {
            let request = self.request(tools.clone());
            let mut progress = |p: Progress<'_>| match p {
                Progress::Text(t) => on(AssistantEvent::Text(t.to_owned())),
                Progress::Thinking => on(AssistantEvent::Thinking),
                Progress::Fallback { from, to } => on(AssistantEvent::Fallback {
                    from: from.to_owned(),
                    to: to.to_owned(),
                }),
                Progress::Started { .. } | Progress::ToolUse { .. } => {}
            };
            let message = match engine.send(&request, cancel, &mut progress) {
                Ok(m) => m,
                Err(e) => {
                    // Nothing answered yet: take the message back.
                    if let Some(mark) = mark.take() {
                        self.rollback(mark);
                    }
                    return Err(e);
                }
            };
            self.add_cost(&message, &mut spent);
            on(AssistantEvent::Cost {
                message: spent,
                conversation: self.cost,
                partial: self.partial,
            });
            let stop = message.stop_reason.as_deref().unwrap_or("end_turn");
            if stop == "refusal" {
                // Nothing after the question is kept: take it back.
                if let Some(mark) = refusal_mark.take() {
                    self.rollback(mark);
                }
                return Ok(Outcome::Refused { tools_run });
            }
            if stop == "model_context_window_exceeded" {
                if let Some(mark) = mark.take() {
                    self.rollback(mark);
                }
                return Ok(Outcome::ContextFull);
            }
            let content = if stop == "max_tokens" {
                signed_only(message.content.clone())
            } else {
                message.content.clone()
            };
            if content.is_empty() {
                return Ok(if stop == "max_tokens" {
                    Outcome::CutOff
                } else {
                    Outcome::Answered
                });
            }
            let calls: Vec<(String, String, Value)> = content
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
                .map(|b| {
                    let field = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or_default();
                    (
                        field("id").to_owned(),
                        field("name").to_owned(),
                        b.get("input").cloned().unwrap_or(Value::Null),
                    )
                })
                .collect();
            self.history.push(Turn {
                role: Role::Assistant,
                content,
            });
            // An answer came: an error from here on keeps the message.
            mark = None;
            if calls.is_empty() {
                match stop {
                    // The API paused a long turn: send it again to go on.
                    "pause_turn" => continue,
                    "max_tokens" => return Ok(Outcome::CutOff),
                    _ => return Ok(Outcome::Answered),
                }
            }
            // Every call gets a result, in one user turn, even when it is
            // not run: the history must stay valid for the next message.
            let run = stop == "tool_use";
            let mut results = Vec::with_capacity(calls.len());
            let mut cancelled = false;
            for (id, name, input) in &calls {
                let output = if cancelled || cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    ToolOutput::error("CANCELLED: the user stopped the answer")
                } else if !run {
                    ToolOutput::error(
                        "NOT_RUN: the answer was cut off before this call was complete",
                    )
                } else if message.bad_tool_inputs.contains(id) {
                    ToolOutput::error(
                        "INVALID_JSON: the tool input was not a JSON object; send it again",
                    )
                } else if !tools.iter().any(|t| t["name"] == name.as_str()) {
                    ToolOutput::error(&format!("UNKNOWN_TOOL: no tool is named {name}"))
                } else if sent >= TURN_CAP {
                    ToolOutput::error(
                        "LEFT_OUT: this message's tool results passed their total limit; answer with what you have",
                    )
                } else {
                    on(AssistantEvent::ToolStarted { name: name.clone() });
                    tools_run += 1;
                    let source = sources
                        .iter()
                        .find(|s| s.tools().iter().any(|t| t["name"] == name.as_str()));
                    let output = source.map_or_else(
                        || ToolOutput::error(&format!("UNKNOWN_TOOL: {name} is not available now")),
                        |s| s.call(name, input, cancel),
                    );
                    let room = RESULT_CAP.min(TURN_CAP - sent);
                    let (text, cut) = cap(output.text, room);
                    sent += text.chars().count().min(room);
                    on(AssistantEvent::ToolFinished {
                        name: name.clone(),
                        is_error: output.is_error,
                        cut,
                    });
                    ToolOutput {
                        text,
                        is_error: output.is_error,
                    }
                };
                results.push(tool_result(id, &output));
            }
            self.history.push(Turn {
                role: Role::User,
                content: results,
            });
            if cancelled {
                return Err(ApiError::Cancelled);
            }
            if !run {
                return Ok(Outcome::CutOff);
            }
            if round == MAX_ROUNDS {
                return Ok(Outcome::RoundLimit);
            }
        }
        Ok(Outcome::RoundLimit)
    }
}

#[cfg(test)]
mod tests;
