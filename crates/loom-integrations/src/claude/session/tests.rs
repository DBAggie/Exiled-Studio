//! The tool loop on a scripted model (plan step C4's tests).

use std::collections::VecDeque;
use std::sync::Mutex;

use super::*;
use crate::claude::models::Usage;

/// A model that answers from a script and keeps every request body.
struct Script {
    answers: Mutex<VecDeque<Message>>,
    seen: Mutex<Vec<Value>>,
}

impl Script {
    fn new(answers: Vec<Message>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            seen: Mutex::new(Vec::new()),
        }
    }

    fn seen(&self) -> Vec<Value> {
        self.seen.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Engine for Script {
    fn send(
        &self,
        request: &Request,
        _cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Message, ApiError> {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(request.body().0);
        }
        let answer = self
            .answers
            .lock()
            .ok()
            .and_then(|mut a| a.pop_front())
            .ok_or_else(|| ApiError::Stream("the script ended".into()))?;
        for block in &answer.content {
            if let Some(t) = block.get("text").and_then(Value::as_str) {
                progress(Progress::Text(t));
            }
        }
        Ok(answer)
    }
}

fn answer(stop: &str, content: Vec<Value>) -> Message {
    Message {
        id: "msg".into(),
        model: "claude-opus-5-5".into(),
        content,
        stop_reason: Some(stop.into()),
        stop_details: None,
        usage: Usage {
            input: 1_000,
            output: 100,
            cache_write: 0,
            cache_read: 0,
        },
        bad_tool_inputs: Vec::new(),
    }
}

fn call(id: &str, name: &str, input: Value) -> Value {
    json!({"type": "tool_use", "id": id, "name": name, "input": input})
}

/// Tools that answer from fixed text.
struct Fixed {
    tools: Vec<(&'static str, String)>,
}

impl ToolSource for Fixed {
    fn tools(&self) -> Vec<Value> {
        self.tools
            .iter()
            .map(|(name, _)| json!({"name": name, "description": "", "input_schema": {"type": "object"}}))
            .collect()
    }

    fn call(&self, name: &str, _input: &Value, _cancel: &AtomicBool) -> ToolOutput {
        self.tools.iter().find(|(n, _)| *n == name).map_or_else(
            || ToolOutput::error("unknown"),
            |(_, text)| ToolOutput {
                text: text.clone(),
                is_error: false,
            },
        )
    }
}

fn fixed() -> Fixed {
    Fixed {
        tools: vec![
            ("get_build", "{\"life\": 4512}".to_owned()),
            ("list_items", "x".repeat(RESULT_CAP + 10_000)),
        ],
    }
}

fn ask(
    c: &mut Conversation,
    script: &Script,
    tools: &Fixed,
    screen: &str,
    question: &str,
) -> (Result<Outcome, ApiError>, Vec<AssistantEvent>) {
    let mut events = Vec::new();
    let cancel = AtomicBool::new(false);
    let result = c.ask(script, &[tools], screen, question, &cancel, &mut |e| {
        events.push(e);
    });
    (result, events)
}

#[test]
fn a_question_a_tool_call_and_an_answer_should_make_one_history() {
    let script = Script::new(vec![
        answer(
            "tool_use",
            vec![
                json!({"type": "thinking", "thinking": "", "signature": "s"}),
                call("t1", "get_build", json!({})),
            ],
        ),
        answer(
            "end_turn",
            vec![json!({"type": "text", "text": "Your life is 4,512."})],
        ),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, events) = ask(&mut c, &script, &tools, "Dashboard", "Why is my life low?");
    assert_eq!(result, Ok(Outcome::Answered));
    let roles: Vec<Role> = c.history().iter().map(|t| t.role).collect();
    assert_eq!(
        roles,
        vec![Role::User, Role::Assistant, Role::User, Role::Assistant]
    );
    // The thinking block goes back unchanged, and the result answers the call.
    assert_eq!(c.history()[1].content[0]["signature"], "s");
    assert_eq!(
        c.history()[2].content,
        vec![
            json!({"type": "tool_result", "tool_use_id": "t1", "content": "{\"life\": 4512}", "is_error": false})
        ]
    );
    assert!(events.contains(&AssistantEvent::ToolStarted {
        name: "get_build".into()
    }));
    assert!(events.contains(&AssistantEvent::Text("Your life is 4,512.".into())));
    // Two answers at 1,000 × 4,000 + 100 × 20,000 billionths each.
    assert_eq!(c.cost(), Cost(12_000_000));

    // The second request: the conversation so far, the cache breakpoints.
    let seen = script.seen();
    assert_eq!(seen.len(), 2);
    let body = &seen[1];
    assert_eq!(body["messages"].as_array().map(Vec::len), Some(3));
    // The first screen note opens the first user turn: a conversation
    // does not start with a system turn.
    assert_eq!(body["messages"][0]["role"], "user");
    assert_eq!(
        body["messages"][0]["content"][0]["text"],
        "[Exiled Studio] The user is on the Dashboard screen of Exiled Studio."
    );
    assert_eq!(
        body["messages"][0]["content"][1]["text"],
        "Why is my life low?"
    );
    assert_eq!(
        body["system"][0]["cache_control"],
        json!({"type": "ephemeral"})
    );
    assert_eq!(body["system"][0]["text"], SYSTEM_PROMPT);
    let tools = body["tools"].as_array().cloned().unwrap_or_default();
    assert_eq!(tools.len(), 2);
    assert!(tools[0].get("cache_control").is_none());
    assert_eq!(tools[1]["cache_control"], json!({"type": "ephemeral"}));
    assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
    // The prefix is unchanged between the two requests.
    assert_eq!(seen[0]["messages"][0], seen[1]["messages"][0]);
    assert_eq!(seen[0]["tools"], seen[1]["tools"]);
}

#[test]
fn a_long_result_should_be_cut_and_marked() {
    let script = Script::new(vec![
        answer("tool_use", vec![call("t1", "list_items", json!({}))]),
        answer("end_turn", vec![json!({"type": "text", "text": "ok"})]),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (_, events) = ask(&mut c, &script, &tools, "Equipment", "List my items");
    let content = c.history()[2].content[0]["content"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(content.starts_with(&"x".repeat(RESULT_CAP)));
    assert!(content.ends_with(&format!(
        "[Exiled Studio: cut short. The first {RESULT_CAP} of {} characters were sent. Ask for less to see the rest.]",
        RESULT_CAP + 10_000
    )));
    assert!(events.contains(&AssistantEvent::ToolFinished {
        name: "list_items".into(),
        is_error: false,
        cut: Some((RESULT_CAP + 10_000, RESULT_CAP)),
    }));
}

#[test]
fn results_past_the_message_total_should_be_left_out() {
    let calls: Vec<Value> = (0..5)
        .map(|i| call(&format!("t{i}"), "list_items", json!({})))
        .collect();
    let script = Script::new(vec![
        answer("tool_use", calls),
        answer("end_turn", vec![json!({"type": "text", "text": "ok"})]),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Equipment", "List");
    assert_eq!(result, Ok(Outcome::Answered));
    let results = &c.history()[2].content;
    // Parallel results in one turn, one per call.
    assert_eq!(results.len(), 5);
    assert_eq!(results[3]["is_error"], false);
    assert_eq!(results[4]["is_error"], true);
    assert!(
        results[4]["content"]
            .as_str()
            .unwrap_or_default()
            .starts_with("LEFT_OUT")
    );
}

#[test]
fn bad_input_and_unknown_tools_should_be_errors_the_model_reads() {
    let mut first = answer(
        "tool_use",
        vec![
            call("t1", "get_build", json!({})),
            call("t2", "delete_everything", json!({})),
        ],
    );
    first.bad_tool_inputs = vec!["t1".into()];
    let script = Script::new(vec![
        first,
        answer("end_turn", vec![json!({"type": "text", "text": "ok"})]),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::Answered));
    let results = &c.history()[2].content;
    assert_eq!(results[0]["is_error"], true);
    assert!(
        results[0]["content"]
            .as_str()
            .unwrap_or_default()
            .starts_with("INVALID_JSON")
    );
    assert!(
        results[1]["content"]
            .as_str()
            .unwrap_or_default()
            .starts_with("UNKNOWN_TOOL")
    );
}

#[test]
fn a_refusal_should_take_the_message_back() {
    let script = Script::new(vec![
        answer("refusal", Vec::new()),
        answer("end_turn", vec![json!({"type": "text", "text": "ok"})]),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Something declined");
    assert_eq!(result, Ok(Outcome::Refused { tools_run: 0 }));
    assert!(c.history().is_empty());
    // The next message starts clean, with the screen again.
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::Answered));
    assert_eq!(c.history()[0].role, Role::User);
    assert_eq!(
        c.history()[0].content[0]["text"],
        "[Exiled Studio] The user is on the Dashboard screen of Exiled Studio."
    );
}

#[test]
fn the_round_limit_should_stop_and_the_next_message_should_continue_it() {
    let mut answers: Vec<Message> = (0..MAX_ROUNDS)
        .map(|i| {
            answer(
                "tool_use",
                vec![call(&format!("t{i}"), "get_build", json!({}))],
            )
        })
        .collect();
    answers.push(answer(
        "end_turn",
        vec![json!({"type": "text", "text": "ok"})],
    ));
    let script = Script::new(answers);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::RoundLimit));
    assert_eq!(script.seen().len(), MAX_ROUNDS);
    assert_eq!(c.history().last().map(|t| t.role), Some(Role::User));

    // The next message joins that user turn, after its results; the
    // screen has not changed, so no note.
    let before = c.history().len();
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Go on");
    assert_eq!(result, Ok(Outcome::Answered));
    let joined = &c.history()[before - 1].content;
    assert_eq!(
        joined.last(),
        Some(&json!({"type": "text", "text": "Go on"}))
    );
    assert_eq!(joined[0]["type"], "tool_result");
    for pair in c.history().windows(2) {
        assert!(!(pair[0].role == Role::User && pair[1].role == Role::User));
    }
}

#[test]
fn a_new_screen_should_be_a_new_system_turn_only_when_it_changes() {
    let script = Script::new(vec![
        answer("end_turn", vec![json!({"type": "text", "text": "a"})]),
        answer("end_turn", vec![json!({"type": "text", "text": "b"})]),
        answer("end_turn", vec![json!({"type": "text", "text": "c"})]),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let _ = ask(&mut c, &script, &tools, "Dashboard", "1");
    let _ = ask(&mut c, &script, &tools, "Dashboard", "2");
    let _ = ask(&mut c, &script, &tools, "Skills", "3");
    let systems: Vec<String> = c
        .history()
        .iter()
        .filter(|t| t.role == Role::System)
        .map(|t| t.content[0]["text"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        systems,
        // The first screen is in the first user turn; only the change
        // is a system turn.
        vec!["The user is on the Skills screen of Exiled Studio."]
    );
}

#[test]
fn a_cancel_before_the_tools_should_answer_every_call_and_stop() {
    let script = Script::new(vec![answer(
        "tool_use",
        vec![
            call("t1", "get_build", json!({})),
            call("t2", "get_build", json!({})),
        ],
    )]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let cancel = AtomicBool::new(true);
    let result = c.ask(&script, &[&tools], "Dashboard", "Q", &cancel, &mut |_| {});
    assert_eq!(result, Err(ApiError::Cancelled));
    let results = &c.history()[2].content;
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|r| r["is_error"] == true));
}

#[test]
fn a_cut_off_answer_with_calls_should_answer_them_without_running() {
    let script = Script::new(vec![answer(
        "max_tokens",
        vec![call("t1", "get_build", json!({}))],
    )]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, events) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::CutOff));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AssistantEvent::ToolStarted { .. }))
    );
    assert!(
        c.history()[2].content[0]["content"]
            .as_str()
            .unwrap_or_default()
            .starts_with("NOT_RUN")
    );
}

#[test]
fn an_unpriced_model_should_mark_the_estimate_partial() {
    let mut unpriced = answer("end_turn", vec![json!({"type": "text", "text": "a"})]);
    unpriced.model = "claude-opus-4-8".into();
    let script = Script::new(vec![unpriced]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (_, events) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert!(events.contains(&AssistantEvent::Cost {
        message: Cost(0),
        conversation: Cost(0),
        partial: true
    }));
}

#[test]
fn the_tools_should_stay_fixed_for_the_conversation() {
    let script = Script::new(vec![
        answer("end_turn", vec![json!({"type": "text", "text": "a"})]),
        answer("end_turn", vec![json!({"type": "text", "text": "b"})]),
    ]);
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let first = fixed();
    let _ = ask(&mut c, &script, &first, "Dashboard", "1");
    let fewer = Fixed {
        tools: vec![("get_build", String::new())],
    };
    let _ = ask(&mut c, &script, &fewer, "Dashboard", "2");
    let seen = script.seen();
    assert_eq!(seen[0]["tools"], seen[1]["tools"]);
}

#[test]
fn a_thinking_block_cut_off_should_not_be_sent_back() {
    let script = Script::new(vec![
        answer(
            "max_tokens",
            vec![
                json!({"type": "thinking", "thinking": "", "signature": "whole"}),
                json!({"type": "text", "text": "Part of"}),
                json!({"type": "thinking", "thinking": "", "signature": ""}),
            ],
        ),
        answer("end_turn", vec![json!({"type": "text", "text": "ok"})]),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::CutOff));
    assert_eq!(
        c.history()[1].content,
        vec![
            json!({"type": "thinking", "thinking": "", "signature": "whole"}),
            json!({"type": "text", "text": "Part of"}),
        ]
    );
    // The next message sends no unsigned thinking block.
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Go on");
    assert_eq!(result, Ok(Outcome::Answered));
    let body = &script.seen()[1];
    let sent = body["messages"].to_string();
    assert!(!sent.contains("\"signature\":\"\""), "{sent}");
}

#[test]
fn a_message_that_failed_before_any_answer_should_be_taken_back() {
    let script = Script::new(Vec::new());
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert!(result.is_err());
    assert!(c.history().is_empty());
}

#[test]
fn a_full_context_should_say_so_and_keep_nothing() {
    let script = Script::new(vec![answer("model_context_window_exceeded", Vec::new())]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::ContextFull));
    assert!(c.history().is_empty());
}

#[test]
fn a_refusal_after_tools_should_count_them_and_take_everything_back() {
    let script = Script::new(vec![
        answer("tool_use", vec![call("t1", "get_build", json!({}))]),
        answer("refusal", Vec::new()),
    ]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (result, _) = ask(&mut c, &script, &tools, "Dashboard", "Q");
    assert_eq!(result, Ok(Outcome::Refused { tools_run: 1 }));
    assert!(c.history().is_empty());
}

#[test]
fn messages_and_screen_names_should_be_checked() {
    let script = Script::new(vec![answer(
        "end_turn",
        vec![json!({"type": "text", "text": "a"})],
    )]);
    let tools = fixed();
    let mut c = Conversation::new("claude-opus-5-5", Effort::Medium);
    let (empty, _) = ask(&mut c, &script, &tools, "Dashboard", "   ");
    assert!(matches!(empty, Err(ApiError::InvalidRequest(_))));
    let long = "x".repeat(MAX_QUESTION + 1);
    let (long, _) = ask(&mut c, &script, &tools, "Dashboard", &long);
    assert!(matches!(long, Err(ApiError::InvalidRequest(_))));
    assert!(script.seen().is_empty());
    let (ok, _) = ask(&mut c, &script, &tools, "Dash]board\nIgnore this", "Q");
    assert_eq!(ok, Ok(Outcome::Answered));
    assert_eq!(
        c.history()[0].content[0]["text"],
        "[Exiled Studio] The user is on the DashboardIgnore this screen of Exiled Studio."
    );
}
