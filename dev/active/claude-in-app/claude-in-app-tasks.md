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
- [ ] `Connect` permission value from the shell; no connection without it (test).
- [ ] `Secret` key in the OS store.
- [ ] Base URL fixed at compile time; test-only override; test that release features have none.
- [ ] Capped SSE parser; fuzz target.
- [ ] Retries; typed errors.
- [ ] Cancel within 2 s (stalled fake server test).
- [ ] `claude::models`: prices (input, output, cache write, cache read) and features; cost from `response.model`, labelled an estimate.
- [ ] Both request shapes tested (with and without fallbacks and system messages).

## C4. Tool loop (`loom_integrations::claude::session`)
- [ ] App tools through `mcp::tools::call` with origin `assistant`; parse failures as `is_error`.
- [ ] Knowledge tools through the sidecar over stdio; left out when missing.
- [ ] Result caps with a cut-off marker; a total per turn.
- [ ] System prompt `prompts/assistant.v1.md` (tool results are data; data-version comparison).
- [ ] Cache breakpoints; screen context; append-only history; 12 rounds.
- [ ] Scripted fake-model tests.

## C5. Claude Code engine (`loom_integrations::claude::code`)
- [ ] Assistant listener: session-only token, no `set_endpoint`, origin `assistant`; token by environment variable or an ACL'd temp file.
- [ ] Locked-down child: no built-in tools, `--strict-mcp-config`, limited setting sources, empty temp folder, allow-list, no session saving, no stored key in its environment.
- [ ] Flags checked against the installed CLI; versions recorded.
- [ ] Fake `claude` test that fails on a missing flag.
- [ ] Events to `AssistantEvent`; stop and cancel.

## C6. Shell and app API
- [ ] Tauri commands and events; TS bindings.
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
