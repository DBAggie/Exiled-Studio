//! The tools the assistant may use (plan step C4): the app's own MCP tools
//! (`crate::mcp::tools`), run in-process with the origin `assistant`, so
//! each change request waits for the user's approval (ADR-017 Amendment
//! 2); and the knowledge tools ([`super::knowledge`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use loom_app::{App, api};
use serde_json::{Value, json};

use crate::mcp::tools::{self, CallError};

/// The client name the app shows on the assistant's requests.
pub const CLIENT: &str = "Exiled Studio assistant";
/// How often a running tool looks at the cancel flag.
const POLL: Duration = Duration::from_millis(50);
/// The longest tool description kept, in bytes.
const MAX_DESCRIPTION: usize = 2048;

/// A tool's answer, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    /// The answer's text (JSON for the app's tools).
    pub text: String,
    /// Whether it is an error the model should read and correct.
    pub is_error: bool,
}

impl ToolOutput {
    /// An error answer.
    #[must_use]
    pub fn error(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            is_error: true,
        }
    }

    /// The answer to a call the user stopped.
    #[must_use]
    pub fn cancelled() -> Self {
        Self::error("CANCELLED: the user stopped the answer")
    }
}

/// Something that has tools.
pub trait ToolSource: Send + Sync {
    /// Its tools, in the API's shape (`name`, `description`,
    /// `input_schema`).
    fn tools(&self) -> Vec<Value>;
    /// Runs one, returning soon after `cancel` is set. Never fails: a
    /// failure is an error answer.
    fn call(&self, name: &str, input: &Value, cancel: &AtomicBool) -> ToolOutput;
}

/// Whether `name` is a tool name the API takes: 1 to 64 of ASCII letters,
/// digits, `_`, and `-`.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// An MCP tool definition in the API's shape: its name, its description
/// (at most 2 KiB), and its input schema. `None` for a definition without
/// a valid name or a schema object.
#[must_use]
pub fn api_tool(mcp: &Value) -> Option<Value> {
    let name = mcp.get("name")?.as_str().filter(|n| valid_name(n))?;
    let schema = mcp.get("inputSchema").filter(|s| s.is_object())?.clone();
    let description = mcp
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut end = description.len().min(MAX_DESCRIPTION);
    while !description.is_char_boundary(end) {
        end -= 1;
    }
    let description = description.get(..end).unwrap_or_default();
    Some(json!({"name": name, "description": description, "input_schema": schema}))
}

/// The app's tools, on the open build.
pub struct AppTools {
    app: Arc<App>,
}

impl AppTools {
    /// The tools of `app`.
    #[must_use]
    pub const fn new(app: Arc<App>) -> Self {
        Self { app }
    }
}

fn run(app: &App, name: &str, input: &Value) -> ToolOutput {
    match tools::call(app, CLIENT, api::RequestOrigin::Assistant, name, input) {
        Ok(value) => ToolOutput {
            text: value.to_string(),
            is_error: false,
        },
        Err(CallError::Tool(e)) => ToolOutput::error(&format!("{}: {}", e.code, e.message)),
        Err(CallError::Params(m)) => ToolOutput::error(&format!("INVALID_PARAMS: {m}")),
    }
}

impl ToolSource for AppTools {
    fn tools(&self) -> Vec<Value> {
        tools::list()
            .as_array()
            .map(|list| list.iter().filter_map(api_tool).collect())
            .unwrap_or_default()
    }

    /// Runs on its own thread, so a long one (a preview's calculation)
    /// can be left when the user stops: it finishes in the background and
    /// its answer is dropped. A change request it made still waits for the
    /// user, as any other.
    fn call(&self, name: &str, input: &Value, cancel: &AtomicBool) -> ToolOutput {
        let (tx, rx) = mpsc::channel();
        let app = Arc::clone(&self.app);
        let (name, input) = (name.to_owned(), input.clone());
        std::thread::spawn(move || {
            let _ = tx.send(run(&app, &name, &input));
        });
        loop {
            if cancel.load(Ordering::Relaxed) {
                return ToolOutput::cancelled();
            }
            match rx.recv_timeout(POLL) {
                Ok(output) => return output,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return ToolOutput::error("TOOL_FAILED: the tool stopped");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_and_descriptions_should_be_checked() {
        assert!(valid_name("get_build"));
        assert!(valid_name("a-b_9"));
        assert!(!valid_name(""));
        assert!(!valid_name("has space"));
        assert!(!valid_name(&"x".repeat(65)));
        assert!(api_tool(&json!({"name": "bad name", "inputSchema": {}})).is_none());
        assert!(api_tool(&json!({"name": "ok", "inputSchema": "x"})).is_none());
        let long =
            api_tool(&json!({"name": "ok", "description": "é".repeat(2000), "inputSchema": {}}));
        let kept = long
            .as_ref()
            .and_then(|t| t["description"].as_str())
            .map_or(0, str::len);
        assert!(kept <= MAX_DESCRIPTION && kept > 0);
    }

    #[test]
    fn every_app_tool_should_have_a_valid_name() {
        let listed = tools::list().as_array().map_or(0, Vec::len);
        let app_tools: Vec<Value> = tools::list()
            .as_array()
            .map(|l| l.iter().filter_map(api_tool).collect())
            .unwrap_or_default();
        assert_eq!(app_tools.len(), listed);
    }
}
