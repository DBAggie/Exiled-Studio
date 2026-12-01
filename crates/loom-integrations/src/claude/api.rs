//! The Messages API client (ADR-017 Amendment 2; plan step C3): one
//! streamed request, `POST /v1/messages`, with the user's key.
//!
//! - **No connection without [`Connect`]**, which only a mode that allows
//!   connections makes (strict offline never does; ADR-010, ADR-011).
//! - **The host is fixed**: `https://api.anthropic.com`. Another base URL
//!   is possible only in unit tests and under the `e2e` feature, which no
//!   release build has ([`overridable`]).
//! - **Caps** on every size the network sends ([`super::sse::Caps`]); an
//!   error body is read up to 64 KiB.
//! - **Retries** for 429, 5xx, 529, and a failed connection, before any of
//!   the answer has arrived: at most three tries, waiting as
//!   `retry-after` says (up to a minute) or 1 s, then 2 s.
//! - **Cancel** within a fraction of a second: the request runs on its own
//!   thread and the caller's loop checks the flag between chunks, so a
//!   stalled server cannot hold it.
//! - **The request a model takes**: `fallbacks: "default"` and
//!   mid-conversation system messages only for the models in
//!   [`super::models`] that take them; the plain request otherwise.
//!
//! Nothing here logs. The key is a [`Secret`], sent in one header marked
//! sensitive.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::key::Secret;
use super::message::{Builder, Message, Progress, StreamError};
use super::models;
use super::sse;
use loom_app::api::UpdateMode;

/// The API host. Fixed at compile time.
const BASE_URL: &str = "https://api.anthropic.com";
/// The API version this client speaks (no sampling parameters).
pub const API_VERSION: &str = "2026-10-21";
/// The beta header that turns on server-side fallbacks.
pub const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// How long a connection may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// How long one read may wait. The API sends `ping` events while the
/// model thinks, so a longer silence is a stalled connection.
const READ_TIMEOUT: Duration = Duration::from_secs(120);
/// How often the caller's loop looks at the cancel flag.
const POLL: Duration = Duration::from_millis(50);
/// The most an error body is read.
const ERROR_BODY_CAP: u64 = 64 * 1024;
/// The longest `retry-after` the client waits for.
const RETRY_AFTER_CAP: Duration = Duration::from_secs(60);

/// Whether this build can point the client at another host: unit tests
/// and the `e2e` feature only. A test checks that a build without the
/// feature cannot (`tests/claude_release.rs`).
#[must_use]
pub const fn overridable() -> bool {
    cfg!(any(test, feature = "e2e"))
}

/// Permission to connect, made only from a mode that allows connections.
/// Every call that reaches the network takes one.
#[derive(Debug)]
pub struct Connect(());

impl Connect {
    /// Permission under `mode`: none in strict offline.
    #[must_use]
    pub fn from_mode(mode: UpdateMode) -> Option<Self> {
        (mode != UpdateMode::StrictOffline).then_some(Self(()))
    }
}

/// How much the model thinks (`output_config.effort`). The settings call
/// them Quick, Balanced, and Thorough.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Effort {
    /// `low`.
    Low,
    /// `medium`, the default.
    #[default]
    Medium,
    /// `high`.
    High,
}

impl Effort {
    const fn wire(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Who a turn is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The user, or tool results.
    User,
    /// The model.
    Assistant,
    /// The application, in the middle of the conversation (the screen the
    /// user is on, for example).
    System,
}

/// One turn: its role and its content blocks, as the API takes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    /// Who it is from.
    pub role: Role,
    /// Its blocks.
    pub content: Vec<Value>,
}

/// One request.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// The model ID.
    pub model: String,
    /// The most output tokens, thinking included.
    pub max_tokens: u32,
    /// The system prompt's blocks.
    pub system: Vec<Value>,
    /// The tools.
    pub tools: Vec<Value>,
    /// The conversation.
    pub messages: Vec<Turn>,
    /// How much the model thinks.
    pub effort: Effort,
    /// Whether the growing conversation is cached too (top-level automatic
    /// caching, 5 minutes); the system prompt and tools carry their own
    /// breakpoints in their blocks.
    pub cache: bool,
}

fn text_block(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

impl Request {
    /// The request body and the beta headers it needs.
    ///
    /// For a model in [`models::MODELS`] that takes them, server-side
    /// fallbacks (`fallbacks: "default"`) and `role: "system"` turns are
    /// sent as they are. For any other model, the plain request: no
    /// fallbacks, and each system turn's blocks move into the next user
    /// turn (or the last one, when none follows), so nothing is dropped.
    #[must_use]
    pub fn body(&self) -> (Value, Vec<&'static str>) {
        let model = models::find(&self.model);
        let fallbacks = model.is_some_and(|m| m.fallbacks);
        let system_messages = model.is_some_and(|m| m.system_messages);
        let messages = if system_messages {
            self.messages
                .iter()
                .map(|t| turn_json(t.role, &t.content))
                .collect()
        } else {
            fold_system(&self.messages)
        };
        let mut body = json!({
            "model": self.model,
            "max_tokens": self.max_tokens,
            "stream": true,
            "thinking": {"type": "adaptive"},
            "output_config": {"effort": self.effort.wire()},
            "messages": messages,
        });
        if let Some(map) = body.as_object_mut() {
            if !self.system.is_empty() {
                map.insert("system".into(), Value::Array(self.system.clone()));
            }
            if !self.tools.is_empty() {
                map.insert("tools".into(), Value::Array(self.tools.clone()));
            }
            if fallbacks {
                map.insert("fallbacks".into(), json!("default"));
            }
            if self.cache {
                map.insert("cache_control".into(), json!({"type": "ephemeral"}));
            }
        }
        let betas = if fallbacks {
            vec![FALLBACK_BETA]
        } else {
            Vec::new()
        };
        (body, betas)
    }
}

fn turn_json(role: Role, content: &[Value]) -> Value {
    let role = match role {
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::System => "system",
    };
    json!({"role": role, "content": content})
}

/// The plain request's conversation: each system turn's blocks, marked
/// as the application's, join the next user turn (or the last one).
fn fold_system(turns: &[Turn]) -> Vec<Value> {
    let mut out: Vec<(Role, Vec<Value>)> = Vec::new();
    let mut held: Vec<Value> = Vec::new();
    for turn in turns {
        match turn.role {
            Role::System => {
                for block in &turn.content {
                    let text = block
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    held.push(text_block(&format!("[Exiled Studio] {text}")));
                }
            }
            Role::User => {
                let mut content = std::mem::take(&mut held);
                content.extend(turn.content.iter().cloned());
                out.push((Role::User, content));
            }
            Role::Assistant => out.push((Role::Assistant, turn.content.clone())),
        }
    }
    if !held.is_empty() {
        match out.iter_mut().rev().find(|(r, _)| *r == Role::User) {
            Some((_, content)) => content.extend(held),
            None => out.push((Role::User, held)),
        }
    }
    out.iter().map(|(r, c)| turn_json(*r, c)).collect()
}

/// Why a request failed. Each has a stable code (ADR-014); none holds the
/// key or the conversation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiError {
    /// The key was refused (401).
    #[error("the API key was refused")]
    Auth,
    /// The key may not use this model or feature (403).
    #[error("the API key may not do this")]
    Permission,
    /// The request was refused (400, 404), with the API's message.
    #[error("the request was refused: {0}")]
    InvalidRequest(String),
    /// The request is larger than the API takes (413).
    #[error("the request is too large")]
    RequestTooLarge,
    /// Too many requests, after the retries (429).
    #[error("too many requests")]
    RateLimited,
    /// The API is overloaded, after the retries (529).
    #[error("the API is overloaded")]
    Overloaded,
    /// A server error, after the retries (5xx), or another status.
    #[error("the API answered {0}")]
    Server(u16),
    /// No connection, or it failed or stalled.
    #[error("the connection failed: {0}")]
    Connection(String),
    /// The stream was malformed, ended early, or carried an error.
    #[error("the answer could not be read: {0}")]
    Stream(String),
    /// The response passed a size cap.
    #[error(transparent)]
    TooLarge(sse::SseError),
    /// The user cancelled.
    #[error("cancelled")]
    Cancelled,
}

impl ApiError {
    /// Stable code (ADR-014).
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Auth => "CLAUDE_AUTH",
            Self::Permission => "CLAUDE_PERMISSION",
            Self::InvalidRequest(_) => "CLAUDE_INVALID_REQUEST",
            Self::RequestTooLarge => "CLAUDE_REQUEST_TOO_LARGE",
            Self::RateLimited => "CLAUDE_RATE_LIMITED",
            Self::Overloaded => "CLAUDE_OVERLOADED",
            Self::Server(_) => "CLAUDE_SERVER",
            Self::Connection(_) => "CLAUDE_CONNECTION",
            Self::Stream(_) => "CLAUDE_STREAM",
            Self::TooLarge(_) => "CLAUDE_TOO_LARGE",
            Self::Cancelled => "CLAUDE_CANCELLED",
        }
    }

    fn from_status(status: u16, body: &[u8]) -> Self {
        match status {
            401 => Self::Auth,
            403 => Self::Permission,
            400 | 404 => {
                let message = serde_json::from_slice::<Value>(body)
                    .ok()
                    .and_then(|v| v.get("error")?.get("message")?.as_str().map(str::to_owned))
                    .unwrap_or_default();
                Self::InvalidRequest(message)
            }
            413 => Self::RequestTooLarge,
            429 => Self::RateLimited,
            529 => Self::Overloaded,
            _ => Self::Server(status),
        }
    }

    fn from_stream(error: StreamError) -> Self {
        match error {
            StreamError::Sse(e) => Self::TooLarge(e),
            StreamError::Api { kind, message } => match kind.as_str() {
                "overloaded_error" => Self::Overloaded,
                "rate_limit_error" => Self::RateLimited,
                "api_error" => Self::Server(500),
                _ => Self::Stream(format!("{kind}: {message}")),
            },
            StreamError::Malformed(what) => Self::Stream(format!("malformed {what}")),
        }
    }
}

const fn retryable(status: u16) -> bool {
    matches!(status, 429 | 500 | 502 | 503 | 504 | 529)
}

/// What the request's thread sends back.
enum Chunk {
    /// The answer's status: success, or an error with its body and
    /// `retry-after`.
    Head {
        status: u16,
        retry_after: Option<Duration>,
        body: Vec<u8>,
    },
    Data(Vec<u8>),
    End,
    Failed(String),
}

/// The client.
pub struct Client {
    http: reqwest::blocking::Client,
    base: String,
    /// The waits between tries: 1 s, then 2 s.
    backoff: Duration,
    tries: u32,
}

impl Client {
    /// The client for the fixed host.
    ///
    /// # Errors
    /// [`ApiError::Connection`] when the HTTP client cannot be made.
    pub fn new() -> Result<Self, ApiError> {
        Self::build(BASE_URL, true)
    }

    /// A client for another host: unit tests and the `e2e` feature only.
    ///
    /// # Errors
    /// As [`Client::new`].
    #[cfg(any(test, feature = "e2e"))]
    pub fn with_base_url(base: &str) -> Result<Self, ApiError> {
        Self::build(base, false)
    }

    fn build(base: &str, https_only: bool) -> Result<Self, ApiError> {
        let http = reqwest::blocking::Client::builder()
            .https_only(https_only)
            // No redirects: reqwest would carry `x-api-key` to another
            // host (it strips only the standard credential headers). A
            // 3xx is an error.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(READ_TIMEOUT)
            .user_agent(concat!("exiled-studio/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ApiError::Connection(e.to_string()))?;
        Ok(Self {
            http,
            base: base.trim_end_matches('/').to_owned(),
            backoff: Duration::from_secs(1),
            tries: 3,
        })
    }

    #[cfg(test)]
    const fn with_backoff(mut self, backoff: Duration) -> Self {
        self.backoff = backoff;
        self
    }

    /// Sends `request` and streams the answer, telling `progress` what to
    /// show, until the message ends, fails, or `cancel` is set.
    ///
    /// # Errors
    /// [`ApiError`].
    pub fn stream(
        &self,
        _connect: &Connect,
        key: &Secret,
        request: &Request,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Message, ApiError> {
        let (body, betas) = request.body();
        let body = serde_json::to_vec(&body).map_err(|e| ApiError::Stream(e.to_string()))?;
        let mut last = ApiError::Connection("no try made".into());
        for attempt in 0..self.tries {
            if cancel.load(Ordering::Relaxed) {
                return Err(ApiError::Cancelled);
            }
            let rx = self.send(key, &body, &betas);
            let (status, retry_after, error_body) = match recv(&rx, cancel)? {
                Chunk::Head {
                    status,
                    retry_after,
                    body,
                } => (status, retry_after, body),
                Chunk::Failed(reason) => (0, None, reason.into_bytes()),
                Chunk::Data(_) | Chunk::End => {
                    return Err(ApiError::Stream("no status".into()));
                }
            };
            if (200..300).contains(&status) {
                return read_stream(&rx, cancel, progress);
            }
            last = if status == 0 {
                ApiError::Connection(String::from_utf8_lossy(&error_body).into_owned())
            } else {
                ApiError::from_status(status, &error_body)
            };
            let again = status == 0 || retryable(status);
            if !again || attempt + 1 == self.tries {
                break;
            }
            let wait = self.backoff.saturating_mul(1 << attempt);
            let wait = match retry_after {
                Some(after) if after > RETRY_AFTER_CAP => break,
                Some(after) => after.max(wait),
                None => wait,
            };
            sleep(wait, cancel)?;
        }
        Err(last)
    }

    /// Starts one try on its own thread.
    fn send(&self, key: &Secret, body: &[u8], betas: &[&'static str]) -> mpsc::Receiver<Chunk> {
        let (tx, rx) = mpsc::sync_channel(64);
        let mut api_key = match reqwest::header::HeaderValue::from_str(key.expose()) {
            Ok(v) => v,
            Err(_) => {
                let _ = tx.send(Chunk::Head {
                    status: 401,
                    retry_after: None,
                    body: Vec::new(),
                });
                return rx;
            }
        };
        api_key.set_sensitive(true);
        let mut builder = self
            .http
            .post(format!("{}/v1/messages", self.base))
            .header("x-api-key", api_key)
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json")
            .header("accept", "text/event-stream")
            .body(body.to_vec());
        if !betas.is_empty() {
            builder = builder.header("anthropic-beta", betas.join(","));
        }
        std::thread::spawn(move || run(builder, &tx));
        rx
    }
}

/// The request's thread: sends, then passes the answer on in chunks. It
/// ends when the answer ends, fails, or the caller stops listening.
fn run(builder: reqwest::blocking::RequestBuilder, tx: &mpsc::SyncSender<Chunk>) {
    let mut response = match builder.send() {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(Chunk::Failed(e.without_url().to_string()));
            return;
        }
    };
    let status = response.status().as_u16();
    if !response.status().is_success() {
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(Duration::from_secs);
        let mut body = Vec::new();
        let _ = (&mut response).take(ERROR_BODY_CAP).read_to_end(&mut body);
        let _ = tx.send(Chunk::Head {
            status,
            retry_after,
            body,
        });
        return;
    }
    if tx
        .send(Chunk::Head {
            status,
            retry_after: None,
            body: Vec::new(),
        })
        .is_err()
    {
        return;
    }
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        match response.read(&mut buf) {
            Ok(0) => {
                let _ = tx.send(Chunk::End);
                return;
            }
            Ok(n) => {
                let chunk = buf.get(..n).unwrap_or_default().to_vec();
                if tx.send(Chunk::Data(chunk)).is_err() {
                    return;
                }
            }
            Err(e) => {
                let _ = tx.send(Chunk::Failed(e.to_string()));
                return;
            }
        }
    }
}

/// The next chunk, looking at `cancel` every [`POLL`].
fn recv(rx: &mpsc::Receiver<Chunk>, cancel: &AtomicBool) -> Result<Chunk, ApiError> {
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(ApiError::Cancelled);
        }
        match rx.recv_timeout(POLL) {
            Ok(chunk) => return Ok(chunk),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(ApiError::Connection("the connection closed".into()));
            }
        }
    }
}

/// Waits `wait`, or less if `cancel` is set.
fn sleep(wait: Duration, cancel: &AtomicBool) -> Result<(), ApiError> {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if cancel.load(Ordering::Relaxed) {
            return Err(ApiError::Cancelled);
        }
        std::thread::sleep(POLL.min(until.saturating_duration_since(Instant::now())));
    }
    Ok(())
}

fn read_stream(
    rx: &mpsc::Receiver<Chunk>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<Message, ApiError> {
    let mut parser = sse::Parser::new(sse::Caps::CLIENT);
    let mut builder = Builder::new();
    let mut events = Vec::new();
    loop {
        match recv(rx, cancel)? {
            Chunk::Data(bytes) => {
                parser
                    .feed(&bytes, &mut events)
                    .map_err(ApiError::TooLarge)?;
                for event in events.drain(..) {
                    builder
                        .apply(&event, progress)
                        .map_err(ApiError::from_stream)?;
                }
            }
            Chunk::End => break,
            Chunk::Failed(reason) => return Err(ApiError::Connection(reason)),
            Chunk::Head { .. } => return Err(ApiError::Stream("a second status".into())),
        }
    }
    if !builder.stopped() {
        return Err(ApiError::Stream("the answer ended early".into()));
    }
    Ok(builder.finish())
}

#[cfg(test)]
mod tests;
