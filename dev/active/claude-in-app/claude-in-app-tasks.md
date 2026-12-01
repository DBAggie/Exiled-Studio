Last Updated: 2026-11-30

# Claude in the application: tasks

## C0. Plan and ADR
- [x] Maintainer's decisions recorded (2026-11-30).
- [x] Plan, context, tasks written.
- [x] ADR-017 Amendment 2 drafted (proposed).
- [x] `plan-reviewer` run (2026-11-30); findings applied to the plan and the amendment ("Enforcement").
- [x] Maintainer accepts ADR-017 Amendment 2 (as written, 2026-11-30).
- [ ] **Terms check, dated (maintainer):** Anthropic's current terms allow a desktop app to run the user's installed Claude Code. Must be recorded before C5 starts.
- [x] Open question 4 answered: a spending warning only, no hard cap (2026-11-30).

## C1. Change tools and request origin
- [x] `ChangeRequest.origin` (`mcp` / `assistant`), app API v1 additive.
- [x] Writer: no standing grant for `assistant`. `admit`: assistant consent (`App::set_assistant_requests`) instead of the MCP toggle. Tests for both (`loom-app` workflow test `assistant_requests_should_need_their_own_consent_and_always_wait`).
- [x] One pair for all of them, `preview_build_change` / `request_build_change` (`BuildChange`: eight variants for gems, socket groups, config inputs), and the read-only `find_gems` for gem IDs, in `mcp-tools.v1.json`.
- [x] New request fields (`change`, `change-preview`); TS bindings regenerated; `apply_request` through `Session::apply_change`; the request card in `Other.tsx` says the change in words.
- [x] Contract tests (`build_change_tools_should_preview_and_request_changes_the_user_approves`, `find_gems_should_need_game_data_and_a_query`); apply and undo; UI test (`workflow.test.tsx`).

## C2. Mockups
- [x] Drawn 2026-11-30 on the design canvas "Claude assistant panel mockups" (https://claude.ai/artifact/A5nSrjERG4U6UPjaS394Z8; private to the maintainer), four artboards: the panel in use; consent; settings; the other states (empty, strict offline, error and refusal with a cut-off result, the spending warning).
- [x] Consent dialog (artboard 2).
- [x] Settings: engine, key (Linux note), model, thinking, spending (artboard 3).
- [x] Strict-offline state (artboard 4).
- [x] Maintainer approved 2026-11-30, with the consent wording as drawn.

## C3. API client (`loom_integrations::claude::api`)
- [x] `Connect` permission value (`Connect::from_mode`; none in strict offline); every network call takes one (test `strict_offline_should_give_no_permission_to_connect`).
- [x] `Secret` key (no `Debug`, `Display`, `Serialize`, `Clone`) in the OS store (`claude::key`, service "Exiled Studio assistant"); the header marked sensitive; tests that errors carry no key.
- [x] Base URL fixed at compile time (`https://api.anthropic.com`); `Client::with_base_url` only under `cfg(test)` or the `e2e` feature; `tests/claude_release.rs` checks a build without it has no override and the shell does not turn it on.
- [x] Capped SSE parser (`claude::sse`: line, event, response); fuzz target `fuzz/fuzz_targets/claude_sse.rs` (parser and message builder), seeded from `tests/fixtures/claude/tool-turn.sse`.
- [x] Retries (429, 5xx, 529, failed connection; at most 3 tries; `retry-after` up to a minute); typed errors with stable codes (`CLAUDE_*`).
- [x] Cancel: the request on its own thread, the flag checked every 50 ms; stalled-server and retry-wait tests cancel within 2 s.
- [x] `claude::models`: prices (input, output, cache write, cache read; Haiku 5.5's second card), features (fallbacks for Opus 5.5 only, system messages), Opus 5 priced as a fallback target; cost from `response.model`, an estimate; none for an unpriced model (Opus 4.8).
- [x] Both request shapes tested: Opus 5.5 (`fallbacks: "default"`, its beta header, system turns) and the plain request (a model not in the table: system turns folded into the user turn, marked, nothing dropped); API version `2026-10-21`, no sampling parameters.

## C4. Tool loop (`loom_integrations::claude::session`)
- [x] App tools through `mcp::tools::call` with origin `assistant` (`claude::tools::AppTools`, client "Exiled Studio assistant"); parse failures, bad tool input, and unknown tools as `is_error` results.
- [x] Knowledge tools through the sidecar over stdio (`claude::knowledge`, MCP one message per line, 30 s per answer, 4 MiB per line); left out when missing (`Knowledge::start` fails, the session runs on the app tools).
- [x] Result caps with a cut-off marker (40,000 characters each), a total per message (160,000; later results `LEFT_OUT`).
- [x] System prompt `crates/loom-integrations/prompts/assistant.v1.md` (tool results are data; numbers from the calculation; changes by request only; the data-version comparison).
- [x] Cache breakpoints (the last tool, the system prompt, automatic caching of the conversation); the screen as a system turn when it changes; append-only history (the refused message taken back is the one exception); 12 rounds; the tools fixed at the first message.
- [x] Scripted fake-model tests (`claude::session` unit tests; `tests/claude_session.rs`: an edit becomes a pending `assistant` request on the real app).

## C5. Claude Code engine (`loom_integrations::claude::code`)
- [ ] Assistant listener: session-only token, no `set_endpoint`, origin `assistant`; token by environment variable or an ACL'd temp file.
- [ ] Locked-down child: no built-in tools, `--strict-mcp-config`, limited setting sources, empty temp folder, allow-list, no session saving, no stored key in its environment.
- [ ] Flags checked against the installed CLI; versions recorded.
- [ ] Fake `claude` test that fails on a missing flag.
- [ ] Events to `AssistantEvent`; stop and cancel.

## C6. Shell and app API
- [ ] Tauri commands and events; TS bindings. The `claude::api::Client` is reqwest's blocking client: make, use, and drop it on a blocking thread (`spawn_blocking` or the session's own thread), never inside the async runtime, where reqwest panics.
- [ ] From the C3/C4 review (2026-11-30), for the shell: `loom-tauri`'s `e2e` feature forwards `loom-integrations/e2e`; `ApiError::InvalidRequest`'s message (it can quote the request) goes to the panel only, and logs, crash records, and the diagnostic package get the code; `Outcome::ContextFull` and a 400 about the context length show "start a new chat"; `Outcome::Refused { tools_run }` with a pending request says so; the screen passed as a fixed name (`session::screen_name` filters it anyway).
- [ ] Consent flag in `settings.json`.
- [ ] Strict offline: no connection, and a running stream cancelled (tests).
- [ ] Leak test: key and conversation text absent from logs, crash records, the diagnostic package, settings.

## C7. Side panel
- [ ] Panel per the approved mockups; request card filtered to `assistant`; cost; cancel.
- [ ] Restricted rendering; hostile-payload test.
- [ ] Keyboard and screen reader; `a11y.test.tsx`.

## C8. e2e and docs
- [ ] CI `e2e` with the fake transport: a question, an edit approved, then undone.
- [ ] `docs/assistant/README.md`; README; download page; privacy text.
- [ ] AGENTS.md network paths list.
- [ ] Handoff, CLAUDE.md, ACTION-PLAN updated.

## C9. Maintainer-run eval
- [ ] 20 questions with expected facts and the rule for "right", written first (`docs/assistant/eval.md`).
- [ ] Both engines; model, effort, app version and spend recorded; at least 18 of 20 right on each.
