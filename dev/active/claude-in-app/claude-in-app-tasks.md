Last Updated: 2026-11-30

# Claude in the application: tasks

## C0. Plan and ADR
- [x] Maintainer's decisions recorded (2026-11-30).
- [x] Plan, context, tasks written.
- [x] ADR-017 Amendment 2 drafted (proposed).
- [x] `plan-reviewer` run (2026-11-30); findings applied to the plan and the amendment ("Enforcement").
- [ ] Maintainer accepts ADR-017 Amendment 2.
- [ ] **Terms check, dated (maintainer):** Anthropic's current terms allow a desktop app to run the user's installed Claude Code. Must be recorded before C5 starts.
- [ ] Open question 4 answered (spending warning or hard cap), before C2.

## C1. Change tools and request origin
- [ ] `ChangeRequest.origin` (`mcp` / `assistant`), app API v1 additive.
- [ ] Writer: no standing grant for `assistant`. `admit`: assistant consent instead of the MCP toggle. Tests for both.
- [ ] `preview_*` / `request_*` for gems, socket groups, configuration in `mcp-tools.v1.json`.
- [ ] New request fields; TS bindings; `apply_request`; request card in `Other.tsx`.
- [ ] Contract tests; apply and undo tests.

## C2. Mockups
- [ ] Side panel: empty, streaming, tool lines, an edit card, an error, a refusal, a cut-off result.
- [ ] Consent dialog.
- [ ] Settings: engine, key (Linux note), model, effort, spending.
- [ ] Strict-offline state.
- [ ] Maintainer approves.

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
