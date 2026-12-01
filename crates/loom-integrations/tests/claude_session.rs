//! The assistant's tool loop on the real app (plan step C4): a scripted
//! model reads the build and proposes a change, which becomes a pending
//! request with the origin `assistant` that waits for the user.

#![expect(clippy::unwrap_used, reason = "tests; a failure should panic")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use loom_app::{App, Config, HostCommand, api};
use loom_integrations::claude::api::{ApiError, Effort, Request};
use loom_integrations::claude::message::{Message, Progress};
use loom_integrations::claude::models::Usage;
use loom_integrations::claude::session::{AssistantEvent, Conversation, Engine, Outcome};
use loom_integrations::claude::tools::{AppTools, CLIENT};
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Script(Mutex<Vec<Message>>);

impl Engine for Script {
    fn send(
        &self,
        _request: &Request,
        _cancel: &AtomicBool,
        _progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Message, ApiError> {
        let mut answers = self.0.lock().unwrap();
        if answers.is_empty() {
            return Err(ApiError::Stream("the script ended".into()));
        }
        Ok(answers.remove(0))
    }
}

fn answer(stop: &str, content: Vec<Value>) -> Message {
    Message {
        id: "m".into(),
        model: "claude-opus-5-5".into(),
        content,
        stop_reason: Some(stop.into()),
        stop_details: None,
        usage: Usage::default(),
        bad_tool_inputs: Vec::new(),
    }
}

fn app(test: &str) -> (Arc<App>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("loom-claude-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut config = Config::new(
        dir.clone(),
        Some(root().join("crates/loom-data/tests/fixtures/bundle-poe1")),
    );
    config.instance = test.to_owned();
    let app = Arc::new(App::start(config, Arc::new(|_| {})).unwrap());
    let text = std::fs::read_to_string(
        root().join("tools/parity-cli/testdata/build-round-trip/synthetic-poe1.xml"),
    )
    .unwrap();
    app.execute(HostCommand::Api(api::Command::ImportText { text }))
        .unwrap();
    for _ in 0..3000 {
        if app.snapshot().calc.state == api::CalcState::Done {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    (app, dir)
}

#[test]
fn a_proposed_change_should_wait_for_the_user_as_the_assistants() {
    let (app, dir) = app("assistant-session");
    app.set_assistant_requests(true);
    let change =
        json!({"set-config-input": {"name": "conditionFullLife", "value": {"boolean": true}}});
    let script = Script(Mutex::new(vec![
        answer(
            "tool_use",
            vec![
                json!({"type": "tool_use", "id": "t1", "name": "get_build", "input": {}}),
                json!({"type": "tool_use", "id": "t2", "name": "preview_build_change", "input": {"change": change}}),
            ],
        ),
        answer(
            "tool_use",
            vec![
                json!({"type": "tool_use", "id": "t3", "name": "request_build_change", "input": {"change": change, "note": "full life"}}),
            ],
        ),
        answer(
            "end_turn",
            vec![json!({"type": "text", "text": "I asked to set full life."})],
        ),
    ]));
    let tools = AppTools::new(Arc::clone(&app));
    let mut conversation = Conversation::new("claude-opus-5-5", Effort::Medium);
    let mut events = Vec::new();
    let result = conversation.ask(
        &script,
        &[&tools],
        "Configuration",
        "Am I at full life?",
        &AtomicBool::new(false),
        &mut |e| events.push(e),
    );
    assert_eq!(result, Ok(Outcome::Answered));

    // Every tool ran without an error.
    let finished: Vec<(String, bool)> = events
        .iter()
        .filter_map(|e| match e {
            AssistantEvent::ToolFinished { name, is_error, .. } => Some((name.clone(), *is_error)),
            _ => None,
        })
        .collect();
    assert_eq!(
        finished,
        vec![
            ("get_build".to_owned(), false),
            ("preview_build_change".to_owned(), false),
            ("request_build_change".to_owned(), false),
        ]
    );

    // The request waits, as the assistant's, and nothing changed yet.
    assert!(!app.snapshot().history.can_undo);
    let status = app.mcp_status();
    let pending: Vec<&api::ChangeRequest> = status
        .requests
        .iter()
        .filter(|r| r.status == api::RequestStatus::Pending)
        .collect();
    assert_eq!(pending.len(), 1, "{:?}", status.requests);
    assert_eq!(pending[0].origin, api::RequestOrigin::Assistant);
    assert_eq!(pending[0].client, CLIENT);
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}
