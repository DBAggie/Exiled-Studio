//! The knowledge tools, through the shipped sidecar
//! `exiled-studio-knowledge-mcp` over stdio (ADR-018, ADR-017 Amendment 2;
//! plan step C4). No shipped crate depends on `tools/`: the assistant
//! starts the program and speaks MCP to it, one JSON-RPC message per line.
//!
//! When the program is missing or fails to start, the session runs without
//! these tools (development, the e2e). Its answers are game data and dated
//! prices; they are data to the model, never instructions.
//!
//! Bounds: a line at most 4 MiB (a longer one is skipped, read in bounded
//! pieces), 64 lines queued, 64 tools, one deadline of 30 s per request
//! however many notifications come first, and the user's cancel checked
//! every 50 ms. After one timeout or failed write the server is taken as
//! gone: the program is stopped and every later call fails at once.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::tools::{ToolOutput, ToolSource, api_tool};

/// How long one answer may take, notifications included.
const TIMEOUT: Duration = Duration::from_secs(30);
/// How often a wait looks at the cancel flag.
const POLL: Duration = Duration::from_millis(50);
/// The longest line read from the program.
const MAX_LINE: u64 = 4 << 20;
/// The most lines queued before the reader waits.
const QUEUE: usize = 64;
/// The most tools kept from the program.
const MAX_TOOLS: usize = 64;
/// The MCP version this client asks for.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// Why the sidecar could not be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KnowledgeError {
    /// The program could not be started.
    #[error("the knowledge server could not start: {0}")]
    Start(String),
    /// It did not answer in time, or stopped.
    #[error("the knowledge server stopped answering")]
    Gone,
    /// The user stopped the answer.
    #[error("cancelled")]
    Cancelled,
    /// Its answer was not what MCP says.
    #[error("the knowledge server answered badly: {0}")]
    Protocol(String),
}

struct Pipe {
    writer: Box<dyn Write + Send>,
    lines: mpsc::Receiver<Value>,
    next: u64,
    gone: bool,
    child: Option<Child>,
}

impl Pipe {
    fn send(&mut self, message: &Value) -> Result<(), KnowledgeError> {
        let mut line = message.to_string();
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|_| KnowledgeError::Gone)
    }

    /// Stops the program; later calls fail at once.
    fn stop(&mut self) {
        self.gone = true;
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.child = None;
    }

    fn request(
        &mut self,
        method: &str,
        params: Value,
        cancel: &AtomicBool,
    ) -> Result<Value, KnowledgeError> {
        if self.gone {
            return Err(KnowledgeError::Gone);
        }
        let result = self.exchange(method, params, cancel);
        if result == Err(KnowledgeError::Gone) {
            self.stop();
        }
        result
    }

    fn exchange(
        &mut self,
        method: &str,
        params: Value,
        cancel: &AtomicBool,
    ) -> Result<Value, KnowledgeError> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(KnowledgeError::Cancelled);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(KnowledgeError::Gone);
            }
            let message = match self.lines.recv_timeout(POLL.min(left)) {
                Ok(m) => m,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(KnowledgeError::Gone),
            };
            // Notifications and stale answers (of a cancelled call) are
            // skipped.
            if message.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = message.get("error") {
                let text = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("error");
                return Err(KnowledgeError::Protocol(text.to_owned()));
            }
            return message
                .get("result")
                .cloned()
                .ok_or_else(|| KnowledgeError::Protocol("no result".into()));
        }
    }
}

/// Reads the program's lines into a bounded queue, each at most
/// [`MAX_LINE`] bytes; a longer or malformed line is skipped.
fn reader(output: impl Read + Send + 'static) -> mpsc::Receiver<Value> {
    let (tx, rx) = mpsc::sync_channel(QUEUE);
    std::thread::spawn(move || {
        let mut input = BufReader::new(output);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match input.by_ref().take(MAX_LINE).read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            if buf.last() != Some(&b'\n') && buf.len() as u64 >= MAX_LINE {
                // Too long: skip the rest of the line, a bounded piece at
                // a time.
                loop {
                    buf.clear();
                    match input.by_ref().take(MAX_LINE).read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(_) if buf.last() == Some(&b'\n') => break,
                        Ok(_) => {}
                    }
                }
                continue;
            }
            if let Ok(value) = serde_json::from_slice::<Value>(&buf)
                && tx.send(value).is_err()
            {
                return;
            }
        }
    });
    rx
}

/// The knowledge server: its tools, and calls to them.
pub struct Knowledge {
    pipe: Mutex<Pipe>,
    tools: Vec<Value>,
}

impl Knowledge {
    /// Starts `program`, reading the app's data in `data_dir`, and asks
    /// for its tools. A start that fails stops the program.
    ///
    /// # Errors
    /// [`KnowledgeError`].
    pub fn start(program: &Path, data_dir: Option<&Path>) -> Result<Self, KnowledgeError> {
        let mut command = Command::new(program);
        if let Some(dir) = data_dir {
            command.arg("--data-dir").arg(dir);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console flashes up.
            command.creation_flags(0x0800_0000);
        }
        let mut child = command
            .spawn()
            .map_err(|e| KnowledgeError::Start(e.to_string()))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(KnowledgeError::Start("no pipes".into()));
        };
        Self::open(Box::new(stdin), stdout, Some(child))
    }

    /// The client over any pair of pipes (the tests' fake server).
    ///
    /// # Errors
    /// [`KnowledgeError`].
    pub fn over(
        writer: Box<dyn Write + Send>,
        output: impl Read + Send + 'static,
    ) -> Result<Self, KnowledgeError> {
        Self::open(writer, output, None)
    }

    fn open(
        writer: Box<dyn Write + Send>,
        output: impl Read + Send + 'static,
        child: Option<Child>,
    ) -> Result<Self, KnowledgeError> {
        let mut pipe = Pipe {
            writer,
            lines: reader(output),
            next: 0,
            gone: false,
            child,
        };
        match Self::handshake(&mut pipe) {
            Ok(tools) => Ok(Self {
                pipe: Mutex::new(pipe),
                tools,
            }),
            Err(e) => {
                pipe.stop();
                Err(e)
            }
        }
    }

    fn handshake(pipe: &mut Pipe) -> Result<Vec<Value>, KnowledgeError> {
        let never = AtomicBool::new(false);
        pipe.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "exiled-studio-assistant", "version": env!("CARGO_PKG_VERSION")}
            }),
            &never,
        )?;
        pipe.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        let listed = pipe.request("tools/list", json!({}), &never)?;
        Ok(listed
            .get("tools")
            .and_then(Value::as_array)
            .ok_or_else(|| KnowledgeError::Protocol("no tools".into()))?
            .iter()
            .filter_map(api_tool)
            .take(MAX_TOOLS)
            .collect())
    }
}

impl ToolSource for Knowledge {
    fn tools(&self) -> Vec<Value> {
        self.tools.clone()
    }

    fn call(&self, name: &str, input: &Value, cancel: &AtomicBool) -> ToolOutput {
        let Ok(mut pipe) = self.pipe.lock() else {
            return ToolOutput::error("KNOWLEDGE_GONE: the knowledge server stopped");
        };
        match pipe.request(
            "tools/call",
            json!({"name": name, "arguments": input}),
            cancel,
        ) {
            Ok(result) => {
                let is_error = result.get("isError").and_then(Value::as_bool) == Some(true);
                let text = result
                    .get("structuredContent")
                    .map(Value::to_string)
                    .or_else(|| {
                        result
                            .get("content")
                            .and_then(Value::as_array)
                            .map(|blocks| {
                                blocks
                                    .iter()
                                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                    })
                    .unwrap_or_default();
                ToolOutput { text, is_error }
            }
            Err(KnowledgeError::Protocol(message)) => {
                ToolOutput::error(&format!("INVALID_PARAMS: {message}"))
            }
            Err(KnowledgeError::Cancelled) => ToolOutput::cancelled(),
            Err(e) => ToolOutput::error(&format!("KNOWLEDGE_GONE: {e}")),
        }
    }
}

impl Drop for Knowledge {
    fn drop(&mut self) {
        if let Ok(mut pipe) = self.pipe.lock() {
            pipe.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake server on in-memory pipes: answers `initialize`, lists one
    /// tool, and echoes calls; a call named `fail` is a parameter error, a
    /// call named `hang` gets no answer.
    fn fake() -> Knowledge {
        let (from_client, to_server) = std::io::pipe().unwrap_or_else(|_| unreachable!());
        let (from_server, to_client) = std::io::pipe().unwrap_or_else(|_| unreachable!());
        std::thread::spawn(move || {
            let mut out = to_client;
            for line in BufReader::new(from_client).lines() {
                let Ok(line) = line else { return };
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let Some(id) = msg.get("id").cloned() else {
                    continue;
                };
                let answer = match msg["method"].as_str().unwrap_or_default() {
                    "initialize" => {
                        json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": PROTOCOL_VERSION}})
                    }
                    "tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": [
                        {"name": "get_gem", "title": "Get a gem", "description": "A gem's data.", "inputSchema": {"type": "object"}, "annotations": {"readOnlyHint": true}},
                        {"name": "bad name", "description": "", "inputSchema": {"type": "object"}}
                    ]}}),
                    _ if msg["params"]["name"] == "hang" => continue,
                    _ if msg["params"]["name"] == "fail" => {
                        json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "name: missing"}})
                    }
                    _ => {
                        json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": "x"}], "structuredContent": {"echo": msg["params"]["arguments"]}, "isError": false}})
                    }
                };
                // A notification first, which the client must skip.
                let _ = writeln!(
                    out,
                    "{}",
                    json!({"jsonrpc": "2.0", "method": "notifications/message"})
                );
                let _ = writeln!(out, "{answer}");
            }
        });
        Knowledge::over(Box::new(to_server), from_server).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn its_tools_should_be_listed_in_the_api_shape() {
        let k = fake();
        // The tool with a name the API refuses is left out.
        assert_eq!(
            k.tools(),
            vec![
                json!({"name": "get_gem", "description": "A gem's data.", "input_schema": {"type": "object"}})
            ]
        );
    }

    #[test]
    fn a_call_should_return_its_structured_answer() {
        let k = fake();
        let never = AtomicBool::new(false);
        let out = k.call("get_gem", &json!({"name": "Ice Nova"}), &never);
        assert!(!out.is_error);
        assert_eq!(out.text, json!({"echo": {"name": "Ice Nova"}}).to_string());
        let bad = k.call("fail", &json!({}), &never);
        assert!(bad.is_error);
        assert_eq!(bad.text, "INVALID_PARAMS: name: missing");
    }

    #[test]
    fn a_call_that_never_answers_should_be_cancelled_within_two_seconds() {
        let k = fake();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flag = std::sync::Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            flag.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        let out = k.call("hang", &json!({}), &cancel);
        assert_eq!(out, ToolOutput::cancelled());
        assert!(started.elapsed() < Duration::from_secs(2));
        // The server still answers the next call; the stale answer is
        // never sent, and nothing waits for it.
        let never = AtomicBool::new(false);
        assert!(!k.call("get_gem", &json!({}), &never).is_error);
    }

    #[test]
    fn a_server_that_closes_should_fail_every_call_at_once() {
        let (from_client, to_server) = std::io::pipe().unwrap_or_else(|_| unreachable!());
        let (from_server, to_client) = std::io::pipe().unwrap_or_else(|_| unreachable!());
        // Answers the handshake, then closes.
        std::thread::spawn(move || {
            let mut out = to_client;
            let mut lines = BufReader::new(from_client).lines();
            for _ in 0..3 {
                let Some(Ok(line)) = lines.next() else { return };
                let msg: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                if let Some(id) = msg.get("id") {
                    let result = if msg["method"] == "tools/list" {
                        json!({"tools": []})
                    } else {
                        json!({})
                    };
                    let _ = writeln!(
                        out,
                        "{}",
                        json!({"jsonrpc": "2.0", "id": id, "result": result})
                    );
                }
            }
        });
        let k =
            Knowledge::over(Box::new(to_server), from_server).unwrap_or_else(|_| unreachable!());
        let never = AtomicBool::new(false);
        let first = k.call("get_gem", &json!({}), &never);
        assert!(first.text.starts_with("KNOWLEDGE_GONE"), "{}", first.text);
        let started = Instant::now();
        let second = k.call("get_gem", &json!({}), &never);
        assert!(second.text.starts_with("KNOWLEDGE_GONE"));
        assert!(started.elapsed() < Duration::from_millis(100));
    }

    #[test]
    fn an_endless_line_should_be_skipped_in_bounded_pieces() {
        let mut input = vec![b'x'; (MAX_LINE as usize) * 2 + 10];
        input.extend_from_slice(b"\n{\"id\": 1}\n");
        let rx = reader(std::io::Cursor::new(input));
        let first = rx.recv_timeout(Duration::from_secs(5));
        assert_eq!(first.ok(), Some(json!({"id": 1})));
    }

    #[test]
    fn a_missing_program_should_fail_to_start() {
        let started = Knowledge::start(Path::new("no-such-knowledge-server-program"), None);
        assert!(matches!(started, Err(KnowledgeError::Start(_))));
    }
}
