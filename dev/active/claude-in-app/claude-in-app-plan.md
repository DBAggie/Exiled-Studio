Last Updated: 2026-11-30 (PR #190, branch `feat/claude-in-app`, stacked on #189)

# Claude in the application: plan

## Summary
An assistant panel inside Exiled Studio, powered by Claude. It answers questions about the open build and proposes edits that the user approves. The maintainer wants it in **1.0** (2026-11-30: "We want to have claude integrated into the application"; "I would like it to be before 1.0").

The maintainer's answers of 2026-11-30:

| Question | Answer |
|---|---|
| Connection | **Both.** The user's own Anthropic API key is the main path. The user's installed Claude Code (their Claude subscription) is a second engine. |
| What Claude may do | **Answer and propose edits.** It reads the build, its numbers and game data. Edits are previews the user approves, applied through the normal command path, so they can be undone. |
| Default model | **Claude Opus 5.5** (`claude-opus-5-5`). The user can change it in settings. |
| Placement | **A side panel** beside any build screen. Mockups come first. |

This belongs in `docs/plan/ACTION-PLAN.md`, "Version 1.0", item 4. It needs **ADR-017 Amendment 2**, because ADR-017 says: "The app contains no LLM API key, no model calls, and no outbound network for this feature." It also deferred exactly this panel. The amendment is proposed with this plan, and **no code starts before the maintainer accepts it** (CLAUDE.md: do not contradict an ADR). The `plan-reviewer` agent's findings of 2026-11-30 are applied below; they are marked "(review)".

## Current state
- **Claude reaches the app only from outside:**
  - the loopback MCP server (ADR-017; `loom_integrations::mcp`, contract `schemas/mcp-tools.v1.json`, 14 tools);
  - the knowledge MCP server (ADR-018; `tools/knowledge-mcp`, 8 tools, shipped beside the app as a sidecar).
- **The tool dispatcher is a plain function**, `loom_integrations::mcp::tools::call(app, client, name, args)`, so an in-process caller can use the same tools with no network. Its serde parsing already rejects bad parameters.
- **Edits go through change requests, which are not ready for the assistant yet (review).** `App::request_change` (items) and `App::request_tree_change` (tree) make a `ChangeRequest` with a preview. But:
  - `admit` refuses every request unless the MCP screen's requests toggle is on (`crates/loom-app/src/app.rs`, `admit`, off by default);
  - the writer applies **any** request at once while a standing grant is on, whatever sent it (`app.rs`, around line 1847);
  - the MCP server keeps one client name for every connection, overwritten by the last `initialize`, and one token: the kept one from Amendment 1;
  - `Server::start_with` calls `app.set_endpoint`, so a second server instance would replace the user's shown endpoint and reset the grant.
- **Network and secrets already have homes.**
  - HTTPS goes through `reqwest` 0.13 (native TLS, system proxy) in `loom-integrations`, the only crate allowed network access (AGENTS.md).
  - Secrets go in the OS store through `keyring` 3.6.3 (the MCP token). On Linux the kernel keyring keeps a value until reboot only.
  - The strict-offline check is the private `offline()` in `loom_tauri::data_updates`; nothing in `loom-integrations` enforces it today.
- **Gaps:**
  - No gem, socket group or configuration change requests.
  - Anthropic has no official Rust SDK, so the API path is HTTP from Rust. This is the supported route for a language without an SDK, and it keeps the key out of the web UI.

## Target state
- **A side panel** opens from the build header on any build screen. It holds:
  - the conversation, streamed as it arrives;
  - each tool Claude uses, as a small line ("Read the Life breakdown");
  - each proposed edit, as the change-request card (preview of changed numbers, Approve or Decline);
  - the estimated cost of each turn and of the session (API engine).
- **Two engines behind one interface** (`AssistantEvent`):
  - **API:** the user's key in the OS store. The app calls `POST https://api.anthropic.com/v1/messages` with streaming, and the tool loop runs in Rust.
  - **Claude Code:** the user's installed `claude`, run locked down (below). It connects to a **dedicated assistant listener** with a fresh, session-only token, and to the knowledge sidecar.
- **One approval queue with an origin (review).** Every request carries its origin: `Mcp` (outside clients) or `Assistant` (either engine).
  - Assistant requests never take the standing grant; each one waits for the user's approval.
  - They are admitted by the assistant's own consent, not the MCP requests toggle.
  - The panel shows the queue filtered to `Assistant`.
- **Knowledge tools through the sidecar (review).** Both engines use the shipped `exiled-studio-knowledge-mcp` over stdio, so no shipped crate depends on `tools/`. When the sidecar is missing (development, e2e), the session leaves those tools out. The system prompt compares the knowledge server's `steam_build` with the build's data version and says so when they differ.
- **Privacy and safety:**
  - No telemetry.
  - Strict-offline mode refuses before any connection, and switching to it cancels a running stream and ends a Claude Code child.
  - The key never appears in settings files, logs, crash records, the diagnostic package, the UI, or a child process's environment.
  - Conversation content (questions, tool results, answers) never reaches logs, crash records or the diagnostic package; only counts, error codes and costs do.
  - Conversations live in memory for the session; Claude Code runs without saving its own transcripts.
  - Model output is untrusted. The panel renders plain text or a small Markdown subset, with no raw HTML and no remote images. Links open only when clicked, through the shell's opener. The content security policy is unchanged.
  - The first use shows what is sent and to whom, and asks for consent.
  - Linux: the key lasts until reboot (kernel keyring), and the settings say so.

## Steps

| Step | What | Acceptance | Depends | Effort |
|---|---|---|---|---|
| C0 | **ADR-017 Amendment 2 (proposed)** and this plan, with the review applied; the **terms check** for the Claude Code engine (maintainer, dated); open question 4 (spending limit) answered, since the mockups depend on it | Maintainer accepts the amendment; the terms check is recorded | none | S |
| C1 | **Change tools and request origin.**<br>Gem, socket group and configuration requests: `preview_*` / `request_*` in `mcp-tools.v1.json` (additive). New `api::ChangeRequest` fields (app API v1, additive). TS bindings. `apply_request` in the writer. The request card in `ui/src/screens/Other.tsx`.<br>`ChangeRequest.origin` (`mcp` or `assistant`): the writer skips the standing grant for `assistant`; `admit` takes the assistant's consent for it. | Contract tests; each new request applies and undoes like a user's edit; a test that an `assistant` request stays pending under a standing grant; a test that it is admitted with the MCP toggle off | C0 | L |
| C2 | **Mockups** (`ui-mockups-first`):<br>• the side panel (empty, streaming, tool lines, an edit card, an error, a refusal, a cut-off tool result);<br>• consent;<br>• settings: engine, key (with the Linux note), model, effort, spending;<br>• strict offline. | Maintainer approves | C0 | M |
| C3 | **The API client** (`loom_integrations::claude::api`).<br>• A `Connect` value only the shell can make, from the update mode; without it the client cannot connect.<br>• The key in the OS store, as a `Secret` with no `Debug` or `Serialize`.<br>• The base URL fixed at compile time; an override only under `cfg(test)` or the `e2e` feature.<br>• SSE parsing with caps on line, event and response size; retries for 429, 5xx and connection errors, honouring `retry-after`; typed errors.<br>• Cancel within 2 s: read timeouts with a cancel flag checked between chunks.<br>• Cost from `response.model` with input, output, cache-write and cache-read prices, labelled an estimate.<br>• Model features (fallbacks, mid-conversation system messages) sent only for models in `claude::models` that support them; the plain request otherwise. | Tests against a loopback fake server that replays recorded SSE:<br>• both request shapes;<br>• a stalled server cancelled within 2 s;<br>• no connection without `Connect`;<br>• the release features have no URL override;<br>• the key in no `Debug` or log output.<br>The SSE parser is a fuzz target. | C0 | M |
| C4 | **The tool loop** (`loom_integrations::claude::session`).<br>• App tools from `mcp::tools::list()`, run through `mcp::tools::call` with origin `assistant`; a parse failure is an `is_error` result.<br>• Knowledge tools through the sidecar over stdio.<br>• Each tool result capped, with a marker saying it was cut; a total per turn.<br>• Parallel results in one message.<br>• The versioned system prompt `crates/loom-integrations/prompts/assistant.v1.md`, which says tool results are data.<br>• Cache breakpoints on tools and system; screen context as a mid-conversation system message where the model supports it, else in the user turn.<br>• History append-only; 12 tool rounds per message. | A scripted fake model: a question, a tool call, an answer; an edit becomes a pending `assistant` request; cut results marked; cache breakpoints placed (checked on the request body) | C1, C3 | L |
| C5 | **The Claude Code engine** (`loom_integrations::claude::code`).<br>• A dedicated assistant listener on loopback: a fresh random token, never kept, dying with the session; no `set_endpoint`; every request tagged `assistant`. Its token goes in by environment variable if the MCP config can expand it, else in a per-user temp file with a restrictive ACL, deleted on exit; never on the command line.<br>• The child runs with no built-in tools, `--strict-mcp-config` (only the app's listener and the sidecar), limited setting sources (no user hooks or settings), an empty temp working folder, an allow-list of the two servers' tools only, and no session saving.<br>• The stored API key is never in its environment. If `ANTHROPIC_API_KEY` is already set, the settings say Claude Code will bill the API.<br>• Its events map to `AssistantEvent`; stop and cancel kill the child. | Tests with a fake `claude` that fails when any lock-down flag is missing; every flag checked against the installed CLI, with the versions tested recorded; the app never reads Claude Code's credentials | C0 terms check, C1, C3 (`AssistantEvent`) | M |
| C6 | **Shell and app API v1 (additive)**.<br>• Tauri commands `assistant_send`, `assistant_cancel`, `assistant_status`, `assistant_settings`, `assistant_set_key`, `assistant_clear_key`; `AssistantEvent` as events.<br>• The consent flag and date in `settings.json`, never content.<br>• Switching to strict offline cancels the session. | TS bindings generated; tests that strict offline makes no connection and cancels a running stream; a leak test that seeds a key and conversation text, then checks logs, crash records, the diagnostic package and settings | C4, C5 | M |
| C7 | **The side panel**, to the approved mockups.<br>• Streaming text, tool lines, the request card filtered to `assistant`, cost, cancel.<br>• Restricted rendering.<br>• Keyboard and screen reader support (ADR-008). | UI tests, including a hostile payload (HTML, an image, a `javascript:` link) rendered inert; `a11y.test.tsx` covers the panel | C2, C6 | L |
| C8 | **The e2e and docs**.<br>• CI's `e2e` drives the panel against the fake transport: a question, an answer, an edit approved, then undone.<br>• `docs/assistant/README.md`: what is sent, the cost, the engines, offline.<br>• AGENTS.md's list of network paths gains the Messages client and the Claude Code child, with their strict-offline refusals.<br>• The README, the download page, the privacy text. | `e2e` passes in `ci-ok`; docs reviewed | C7 | M |
| C9 | **Maintainer-run eval**.<br>• 20 questions on public fixtures, with each expected fact and a fixed rule for "right" (the number within its stated rounding, or the named source), written before any run in `docs/assistant/eval.md`.<br>• The same set run on both engines, with the model, effort and app version recorded. | At least 18 of 20 right on each engine; every edit card correct; the spend recorded | C8 | S, plus the maintainer |

## Gate
**CI (objective):**
- Every new test passes, including the tests named in C1 and C3 to C7:
  - assistant requests stay pending under a standing grant;
  - no connection without `Connect` or in strict offline;
  - cancel within 2 s;
  - no URL override in release features;
  - the Claude Code lock-down flags;
  - no key or conversation content in logs, crash records, the diagnostic package or settings;
  - the hostile-payload rendering test.
- `e2e` covers the panel end to end on the fake transport.
- The MCP contract tests cover the new tools.
- The SSE fuzz target builds.
- `cargo deny` is clean.
- The core crates are untouched (ADR-016).

**Maintainer-run (C9):** at least 18 of 20 answers right on each engine; edits correct and undoable; the spend recorded.

## Fallback if the gate fails
- **Claude Code engine ruled out** by the terms, or failing its tests: 1.0 ships with the API engine only, and Claude Code moves to 1.x.
- **Eval below 18 of 20:** tune the system prompt and tool descriptions (C4) and run it again. If it still fails, ship the panel as "preview" in 1.0, off until the user turns it on.
- **Gem and config tools not ready:** the assistant proposes item and tree edits only; gem and config proposals stay in words. The origin work of C1 is required either way.
- **Sidecar unavailable:** the API engine runs without the knowledge tools.

## Risks and mitigations

| Risk | Mitigation |
|---|---|
| Imported notes or item text steer Claude | Assistant requests always need approval (C1); Claude Code locked down (C5); output rendered inert (C7); screen context sent as a system message, which imported text cannot enter; the system prompt treats tool results as data |
| The key leaks or goes to the wrong host | Base URL fixed at compile time; `Secret` type; never in a child's environment; leak tests (C6) |
| Costs surprise the user | Estimated cost per turn and session; Opus 5.5 at effort `medium`; result caps and a turn limit; prices per answering model; the spending setting (open question 4) |
| Anthropic's terms rule out the Claude Code engine | Checked at C0, before C5; fallback above |
| A Claude Code update changes its flags | Versions tested recorded; the fake-`claude` test checks the flags; fallback to the API engine |
| The API changes (models, betas) | Models, prices and features in one table (`claude::models`); an unknown model gets the plain request |
| Linux users re-enter the key after a reboot | Said in the amendment and in settings |
| Game data differs from the build's data | The system prompt compares the knowledge server's `steam_build` with the build's data version |

## Planned PR breakdown
One branch and one PR (ADR-012 Amendment 1: bundle where possible), a commit per step, each with its evidence:
- **C0:** the plan and the proposed amendment (this commit). Evidence: plan review.
- **C1:** contract and writer tests; TS bindings; the request card.
- **C3 to C6:** Rust tests (fake server, fake CLI); the fuzz target; the offline, cancel and leak tests; coverage of `claude::*`.
- **C7 and C8:** UI and a11y tests; the `e2e` run; screenshots against the mockups.
- **C9:** the eval record.

No calculation changes, so no parity or divergence diff; each commit says so.
