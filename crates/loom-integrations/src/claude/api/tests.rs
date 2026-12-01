//! The client against a loopback fake server that replays recorded
//! streams (plan step C3's tests).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::claude::key::Secret;

/// What the fake server answers to one request.
enum Reply {
    /// A status line, extra headers, and a body.
    Status(u16, &'static str, &'static str),
    /// 200 with this event stream.
    Stream(String),
    /// 200, one event, then nothing for ten seconds.
    Stall,
}

/// One request the server saw: its head (lowercased) and its body.
#[derive(Debug, Clone)]
struct Seen {
    head: String,
    body: Value,
}

fn serve(replies: Vec<Reply>) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|_| unreachable!());
    let base = format!(
        "http://{}",
        listener.local_addr().unwrap_or_else(|_| unreachable!())
    );
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    std::thread::spawn(move || {
        for reply in replies {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut stream = stream;
            let mut reader = BufReader::new(stream.try_clone().unwrap_or_else(|_| unreachable!()));
            let mut head = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                head.push_str(&line.to_ascii_lowercase());
            }
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(0);
            let mut body = vec![0u8; length];
            let _ = reader.read_exact(&mut body);
            if let Ok(mut log) = log.lock() {
                log.push(Seen {
                    head,
                    body: serde_json::from_slice(&body).unwrap_or(Value::Null),
                });
            }
            let out = match reply {
                Reply::Status(code, headers, body) => format!(
                    "HTTP/1.1 {code} X\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                ),
                Reply::Stream(events) => format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{events}"
                ),
                Reply::Stall => {
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\nevent: ping\ndata: {}\n\n",
                    );
                    let _ = stream.flush();
                    std::thread::sleep(Duration::from_secs(10));
                    continue;
                }
            };
            let _ = stream.write_all(out.as_bytes());
            let _ = stream.flush();
        }
    });
    (base, seen)
}

/// A recorded answer: text, then the end.
fn answer(model: &str, text: &str) -> String {
    format!(
        concat!(
            "event: message_start\ndata: {{\"type\":\"message_start\",\"message\":{{\"id\":\"msg_1\",\"model\":\"{model}\",\"content\":[],\"usage\":{{\"input_tokens\":12,\"cache_read_input_tokens\":3000,\"output_tokens\":1}}}}}}\n\n",
            "event: content_block_start\ndata: {{\"type\":\"content_block_start\",\"index\":0,\"content_block\":{{\"type\":\"text\",\"text\":\"\"}}}}\n\n",
            "event: content_block_delta\ndata: {{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{{\"type\":\"text_delta\",\"text\":\"{text}\"}}}}\n\n",
            "event: content_block_stop\ndata: {{\"type\":\"content_block_stop\",\"index\":0}}\n\n",
            "event: message_delta\ndata: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"end_turn\"}},\"usage\":{{\"output_tokens\":7}}}}\n\n",
            "event: message_stop\ndata: {{\"type\":\"message_stop\"}}\n\n",
        ),
        model = model,
        text = text,
    )
}

const KEY: &str = "sk-ant-api03-TESTKEY-abcd";

fn key() -> Secret {
    Secret::new(KEY).unwrap_or_else(|| unreachable!())
}

fn connect() -> Connect {
    Connect::from_mode(UpdateMode::AutomaticCheck).unwrap_or_else(|| unreachable!())
}

fn request(model: &str) -> Request {
    Request {
        model: model.into(),
        max_tokens: 16_000,
        system: vec![json!({"type": "text", "text": "You help with builds."})],
        tools: vec![json!({"name": "get_build", "input_schema": {"type": "object"}})],
        messages: vec![
            Turn {
                role: Role::System,
                content: vec![json!({"type": "text", "text": "The user is on the Dashboard."})],
            },
            Turn {
                role: Role::User,
                content: vec![json!({"type": "text", "text": "Why is my life low?"})],
            },
        ],
        effort: Effort::Medium,
        cache: true,
    }
}

fn client(base: &str) -> Client {
    Client::with_base_url(base)
        .unwrap_or_else(|_| unreachable!())
        .with_backoff(Duration::from_millis(10))
}

fn go(client: &Client, request: &Request) -> (Result<Message, ApiError>, Vec<String>) {
    let cancel = AtomicBool::new(false);
    let mut shown = Vec::new();
    let mut log = |p: Progress<'_>| shown.push(format!("{p:?}"));
    let result = client.stream(&connect(), &key(), request, &cancel, &mut log);
    (result, shown)
}

#[test]
fn strict_offline_should_give_no_permission_to_connect() {
    assert!(Connect::from_mode(UpdateMode::StrictOffline).is_none());
    assert!(Connect::from_mode(UpdateMode::Manual).is_some());
    assert!(Connect::from_mode(UpdateMode::AutomaticCheck).is_some());
}

#[test]
fn opus_should_get_fallbacks_and_system_turns() {
    let (base, seen) = serve(vec![Reply::Stream(answer("claude-opus-5-5", "Hello."))]);
    let (result, shown) = go(&client(&base), &request("claude-opus-5-5"));
    let message = result.unwrap_or_default();
    assert_eq!(message.model, "claude-opus-5-5");
    assert_eq!(
        message.content,
        vec![json!({"type": "text", "text": "Hello."})]
    );
    assert_eq!(message.usage.cache_read, 3000);
    assert_eq!(message.usage.output, 7);
    assert!(shown.contains(&"Text(\"Hello.\")".to_owned()));

    let seen = seen.lock().map(|s| s.clone()).unwrap_or_default();
    let first = seen.first().cloned().unwrap_or_else(|| unreachable!());
    assert!(first.head.starts_with("post /v1/messages "));
    assert!(
        first
            .head
            .contains(&format!("x-api-key: {}", KEY.to_ascii_lowercase()))
    );
    assert!(first.head.contains("anthropic-version: 2026-10-21"));
    assert!(
        first
            .head
            .contains("anthropic-beta: server-side-fallback-2026-07-01")
    );
    let body = first.body;
    assert_eq!(body["model"], "claude-opus-5-5");
    assert_eq!(body["stream"], true);
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
    assert_eq!(body["thinking"], json!({"type": "adaptive"}));
    assert_eq!(body["output_config"], json!({"effort": "medium"}));
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["role"], "user");
    assert_eq!(body["system"][0]["text"], "You help with builds.");
    assert_eq!(body["tools"][0]["name"], "get_build");
    // API version 2026-10-21 refuses sampling parameters.
    for field in ["temperature", "top_p", "top_k"] {
        assert!(body.get(field).is_none(), "{field}");
    }
}

#[test]
fn a_model_not_in_the_table_should_get_the_plain_request() {
    let (base, seen) = serve(vec![Reply::Stream(answer("claude-next", "Hi."))]);
    let (result, _) = go(&client(&base), &request("claude-next"));
    assert!(result.is_ok());
    let seen = seen.lock().map(|s| s.clone()).unwrap_or_default();
    let first = seen.first().cloned().unwrap_or_else(|| unreachable!());
    assert!(!first.head.contains("anthropic-beta"));
    let body = first.body;
    assert!(body.get("fallbacks").is_none());
    // The system turn joined the user's, marked, and nothing was dropped.
    assert_eq!(body["messages"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["messages"][0]["role"], "user");
    assert_eq!(
        body["messages"][0]["content"],
        json!([
            {"type": "text", "text": "[Exiled Studio] The user is on the Dashboard."},
            {"type": "text", "text": "Why is my life low?"},
        ])
    );
}

#[test]
fn sonnet_should_get_system_turns_but_no_fallbacks() {
    let (body, betas) = request("claude-sonnet-5-5").body();
    assert!(betas.is_empty());
    assert!(body.get("fallbacks").is_none());
    assert_eq!(body["messages"][0]["role"], "system");
}

#[test]
fn a_trailing_system_turn_should_join_the_last_user_turn() {
    let turns = vec![
        Turn {
            role: Role::User,
            content: vec![json!({"type": "text", "text": "Q"})],
        },
        Turn {
            role: Role::Assistant,
            content: vec![json!({"type": "text", "text": "A"})],
        },
        Turn {
            role: Role::System,
            content: vec![json!({"type": "text", "text": "Now on Skills."})],
        },
    ];
    let folded = fold_system(&turns);
    assert_eq!(folded.len(), 2);
    assert_eq!(
        folded[0]["content"][1],
        json!({"type": "text", "text": "[Exiled Studio] Now on Skills."})
    );
    let alone = fold_system(&turns[2..]);
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0]["role"], "user");
}

#[test]
fn an_overloaded_api_should_be_tried_again() {
    let (base, seen) = serve(vec![
        Reply::Status(
            529,
            "",
            "{\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}",
        ),
        Reply::Status(429, "retry-after: 0\r\n", ""),
        Reply::Stream(answer("claude-opus-5-5", "Done.")),
    ]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    assert_eq!(
        result.map(|m| m.content),
        Ok(vec![json!({"type": "text", "text": "Done."})])
    );
    assert_eq!(seen.lock().map(|s| s.len()).unwrap_or_default(), 3);
}

#[test]
fn three_failed_tries_should_give_the_last_error() {
    let (base, seen) = serve(vec![
        Reply::Status(529, "", ""),
        Reply::Status(503, "", ""),
        Reply::Status(529, "", ""),
    ]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    let error = result.err().unwrap_or(ApiError::Cancelled);
    assert_eq!(error, ApiError::Overloaded);
    assert_eq!(error.code(), "CLAUDE_OVERLOADED");
    assert_eq!(seen.lock().map(|s| s.len()).unwrap_or_default(), 3);
}

#[test]
fn a_long_retry_after_should_not_be_waited_for() {
    let (base, seen) = serve(vec![Reply::Status(429, "retry-after: 3600\r\n", "")]);
    let started = Instant::now();
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    assert_eq!(result.err(), Some(ApiError::RateLimited));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(seen.lock().map(|s| s.len()).unwrap_or_default(), 1);
}

#[test]
fn a_refused_request_should_not_be_tried_again_and_keep_no_key() {
    let (base, seen) = serve(vec![Reply::Status(
        400,
        "",
        "{\"type\":\"error\",\"error\":{\"type\":\"invalid_request_error\",\"message\":\"max_tokens: too large\"}}",
    )]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    let error = result.err().unwrap_or(ApiError::Cancelled);
    assert_eq!(
        error,
        ApiError::InvalidRequest("max_tokens: too large".into())
    );
    assert_eq!(seen.lock().map(|s| s.len()).unwrap_or_default(), 1);

    let (base, _) = serve(vec![Reply::Status(401, "", "")]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    let error = result.err().unwrap_or(ApiError::Cancelled);
    assert_eq!(error, ApiError::Auth);
    for text in [format!("{error}"), format!("{error:?}")] {
        assert!(!text.contains("TESTKEY"), "{text}");
    }
}

#[test]
fn a_redirect_should_not_be_followed_so_the_key_goes_nowhere_else() {
    let (elsewhere, seen_elsewhere) = serve(vec![Reply::Stream(answer("claude-opus-5-5", "x"))]);
    let location: &'static str =
        Box::leak(format!("location: {elsewhere}/v1/messages\r\n").into_boxed_str());
    let (base, seen) = serve(vec![Reply::Status(307, location, "")]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    assert_eq!(result.err(), Some(ApiError::Server(307)));
    assert_eq!(seen.lock().map(|s| s.len()).unwrap_or_default(), 1);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        seen_elsewhere.lock().map(|s| s.len()).unwrap_or_default(),
        0
    );
}

#[test]
fn a_failed_connection_should_keep_no_key() {
    // A port nothing listens on.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|_| unreachable!());
    let base = format!(
        "http://{}",
        listener.local_addr().unwrap_or_else(|_| unreachable!())
    );
    drop(listener);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    let error = result.err().unwrap_or(ApiError::Cancelled);
    assert_eq!(error.code(), "CLAUDE_CONNECTION");
    for text in [format!("{error}"), format!("{error:?}")] {
        assert!(!text.contains("TESTKEY"), "{text}");
    }
}

#[test]
fn a_stalled_server_should_be_cancelled_within_two_seconds() {
    let (base, _) = serve(vec![Reply::Stall]);
    let client = client(&base);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        flag.store(true, Ordering::Relaxed);
    });
    let started = Instant::now();
    let mut ignore = |_: Progress<'_>| {};
    let result = client.stream(
        &connect(),
        &key(),
        &request("claude-opus-5-5"),
        &cancel,
        &mut ignore,
    );
    assert_eq!(result.err(), Some(ApiError::Cancelled));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_wait_between_tries_should_be_cancelled_too() {
    let (base, _) = serve(vec![Reply::Status(529, "", ""), Reply::Status(529, "", "")]);
    let client = Client::with_base_url(&base)
        .unwrap_or_else(|_| unreachable!())
        .with_backoff(Duration::from_secs(30));
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        flag.store(true, Ordering::Relaxed);
    });
    let started = Instant::now();
    let mut ignore = |_: Progress<'_>| {};
    let result = client.stream(
        &connect(),
        &key(),
        &request("claude-opus-5-5"),
        &cancel,
        &mut ignore,
    );
    assert_eq!(result.err(), Some(ApiError::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn an_answer_cut_short_or_failing_midway_should_be_an_error() {
    let whole = answer("claude-opus-5-5", "Hi.");
    let cut = whole
        .split("event: message_stop")
        .next()
        .unwrap_or_default()
        .to_owned();
    let (base, _) = serve(vec![Reply::Stream(cut)]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    assert_eq!(result.err().map(|e| e.code()), Some("CLAUDE_STREAM"));

    let failing = format!(
        "{}event: error\ndata: {{\"type\":\"error\",\"error\":{{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}}}\n\n",
        whole
            .split("event: message_delta")
            .next()
            .unwrap_or_default()
    );
    let (base, seen) = serve(vec![Reply::Stream(failing)]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    assert_eq!(result.err(), Some(ApiError::Overloaded));
    // Part of the answer had arrived: not tried again.
    assert_eq!(seen.lock().map(|s| s.len()).unwrap_or_default(), 1);
}

#[test]
fn the_cost_should_come_from_the_answering_model() {
    let (base, _) = serve(vec![Reply::Stream(answer("claude-opus-5", "Hi."))]);
    let (result, _) = go(&client(&base), &request("claude-opus-5-5"));
    let message = result.unwrap_or_default();
    // A fallback model served it: priced as Opus 5, not as the model
    // asked for. 12 × 5,000 + 3,000 × 500 + 7 × 25,000 billionths.
    assert_eq!(message.model, "claude-opus-5");
    assert_eq!(
        models::estimate(&message.model, message.usage),
        Some(models::Cost(1_735_000))
    );
    // A model without a price has no estimate rather than a wrong one.
    assert_eq!(models::estimate("claude-opus-4-8", message.usage), None);
}
