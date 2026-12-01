Last Updated: 2026-11-30

# Claude in the application: context

## Key files
- `crates/loom-integrations/src/mcp/tools.rs`:
  - `list()` gives the tool definitions;
  - `call(app, client, name, args)` runs a tool. The assistant's tool loop calls this directly.
- `crates/loom-integrations/src/mcp/mod.rs`, `http.rs`, `token.rs`:
  - the loopback server and its bearer token (OS store);
  - the Claude Code engine attaches to this server.
- `crates/loom-app/src/app.rs`:
  - `request_change` and `request_tree_change`;
  - `new_request` and `submit`;
  - the standing grant, which lives only while the server runs.
- `crates/loom-integrations/src/data_feed.rs`: the `reqwest` pattern (blocking client, native TLS, system proxy).
- `crates/loom-tauri/src/data_updates.rs`: the strict-offline check (`offline()`), which the assistant's commands reuse.
- `tools/knowledge-mcp/src/` (`lib.rs`, `tools.rs`):
  - the knowledge tools;
  - reached by both engines as the shipped sidecar over stdio (decided after the plan review: no shipped crate may depend on `tools/`, AGENTS.md).
- `schemas/mcp-tools.v1.json` and `schemas/knowledge-mcp-tools.v1.json`: the tool contracts. C4 adds to the first, additively.
- `ui/src/screens/Other.tsx`:
  - the AI connection screen (MCP start, token, Rotate);
  - the assistant's settings go beside it.
- `ui/src/test/a11y.test.tsx`: accessibility checks to extend.

## ADRs
- **ADR-017** (the MCP reference addon): forbids the key, model calls, and outbound network for "this feature", and defers the in-app panel. **Amendment 2 (proposed 2026-11-30) changes this.**
- **ADR-010:**
  - strict offline;
  - addons through the public API only;
  - writes need the user's approval.
- **ADR-011:**
  - no telemetry;
  - network only in integration adapters;
  - credentials in OS-protected storage.
- **ADR-008:** WCAG 2.2 AA; the panel must work with the keyboard and a screen reader.
- **ADR-016:** core crates stay wasm32. All of this lives in `loom-integrations` and `loom-tauri` (host layer).
- **ADR-012 Amendment 1:** one bundled PR.
- **ADR-018:** the knowledge server. Its tools are reused here.

## The Claude API (from Anthropic's reference, cached 2026-11-03; re-check at C2)
- **No official Rust SDK.** Use HTTP to `POST https://api.anthropic.com/v1/messages`, with headers `x-api-key`, `anthropic-version`, and `content-type`.
- **Streaming:**
  - server-sent events;
  - set `eager_input_streaming: true` on client tools, and validate each tool input against its schema before running it;
  - check `stop_reason` (`refusal`, `max_tokens`) before running tools.
- **Models and prices** (per million tokens, input / output):

  | Model | ID | Input | Output |
  |---|---|---|---|
  | Claude Opus 5.5 (default) | `claude-opus-5-5` | $4 | $20 |
  | Claude Sonnet 5.5 | `claude-sonnet-5-5` | $2 | $10 |
  | Claude Haiku 5.5 | `claude-haiku-5-5` | $0.10 | $0.50 |

  Cache reads cost $0.20 on Opus 5.5.
- **Opus 5.5 specifics:**
  - thinking is adaptive and cannot be disabled;
  - effort defaults to `medium` (set it explicitly);
  - forced `tool_choice` `any` and `tool` return a 400 (use `auto`);
  - no assistant prefill.
- **Refusals:** HTTP 200 with `stop_reason: "refusal"`. Use server-side fallback (beta `server-side-fallback-2026-07-01`, `fallbacks: "default"`).
- **Prompt caching:** stable tools and system prompt first, with `cache_control` breakpoints. Screen context goes as a mid-conversation `role: "system"` message, so the cached prefix holds.
- **Long chats:** compaction (beta `compact-2026-01-12`) when a conversation nears the context limit; append the whole `response.content` each turn.
- **Parallel tool calls:** return all results in one user message; a failure goes back as `is_error: true`.

## Decisions (maintainer, 2026-11-30)
1. **In 1.0:** before the release, as a must-do item.
2. **Engines:** both the API key and Claude Code.
3. **Edits:** answer and propose edits, each approved in the panel.
4. **Model:** Opus 5.5 by default, changeable.
5. **Placement:** a side panel; mockups first.

## Defaults this plan takes (the maintainer may change them)
- **Effort:** `medium`.
- **Turn limit:** 12 tool rounds per message.
- **Conversations:** session-only; never written to the build file.
- **Standing grant:** none for the assistant in 1.0.
- **Engine:** the API key path is used when both engines are configured.
- **Context:** screen context is sent with each message (the screen's name and the selection); the build itself only through tools.


## The plan review (2026-11-30)
The `plan-reviewer` agent's findings are applied in the plan and in the amendment's "Enforcement" section. Confirmed in the code:
- the writer applies any request under a standing grant (`app.rs`, around line 1847);
- `admit` needs the MCP requests toggle (`app.rs`, `admit`);
- the MCP server keeps one client name and one token, and `Server::start_with` sets the app's endpoint (`mcp/mod.rs`, line 156).

## Open questions
1. **Claude Code engine terms** (maintainer, at C0, before C5). Check that Anthropic's current terms allow a third-party desktop app to run the user's installed Claude Code with their subscription. The app never touches the user's credentials. If the terms do not allow it, the engine moves to 1.x (plan, fallback).
2. **Consent wording:** approved by the maintainer with the mockups, 2026-11-30.
3. **Knowledge tools:** decided, through the sidecar (above).
4. **Spending:** decided 2026-11-30, a warning only: an amount per session in settings; when it is reached the panel shows a notice and keeps working. No hard cap.
