# Claude in Exiled Studio

The assistant answers questions about the open build and proposes changes the user approves. Decision: ADR-017 Amendment 2 (`docs/adr/017-mcp-reference-addon.md`); plan and tasks: `dev/active/claude-in-app/`.

## What the user sees
- **Ask Claude** in the build's header opens a side panel. It shows the conversation, each tool Claude used as a short line ("Read the build"), and the estimated cost of each answer and of the chat.
- **Changes wait for approval.** Claude can preview item, passive tree, gem, socket group, and configuration changes. To suggest one, it makes a change request, and the panel shows the request card with the calculated effect. Nothing changes until the user clicks Approve. An approved change is one step the user can undo. The assistant's requests never take the MCP page's "apply without asking" grant.
- **Consent first.** Nothing is sent until the user agrees in the consent dialog and then sends a message. The settings are on the AI connection page, under AI assistant: the engine, the API key, the model and thinking level, the spending warning, and turning Claude off.

## What is sent, and to whom
Each message goes to Anthropic's Messages API (`https://api.anthropic.com`) with:
- the user's message, and the name of the screen they are on;
- the parts of the build Claude asks to read through the tools: items, gems, passives, configuration, and calculated numbers;
- game data it looks up (gems, uniques, modifiers, prices) through the knowledge server, when the installed application has it.

Nothing else is sent: no files, no paths, no identifiers. The chat lives in memory and is gone when the user starts a new chat or closes the application.

## What is kept
- **On disk.** `settings.json` keeps when the user agreed, the engine, the model, the thinking level, and the spending warning. It never keeps the key or a message.
- **The key.** It is kept in the system's credential store: Windows Credential Manager, the macOS Keychain, or the Linux kernel keyring. The Linux keyring keeps it only until the computer restarts.
- **Never in.** The key and the conversation are never in logs, crash records, or the diagnostic package. A failed answer logs only its error code. A test seeds a key, a question, and an answer with markers and checks the data folder and the diagnostic package (`crates/loom-tauri/tests/ipc_workflow.rs`).

## Cost
With an API key, Anthropic bills the user's account for each message. The panel shows an estimate from Anthropic's list prices (`loom_integrations::claude::models`), priced as the model that answered. The defaults:
- Claude Opus 5.5 at the Balanced thinking level;
- the system prompt and tools cached, so later messages in a chat cost less;
- a warning when one chat passes $2.00, which the user can change or turn off.

The warning never stops the panel.

## Engines
- **API key** (available). The application calls the Messages API with streaming and runs the tool loop itself (`loom_integrations::claude::session`). It sends `fallbacks: "default"` for Claude Opus 5.5, so a declined request is retried on Anthropic's recommended model.
- **Claude Code** (plan step C5, waiting for the maintainer's check of Anthropic's terms). It will use the user's installed `claude`, locked down: no built-in tools, only the application's tools and the knowledge server, no saved sessions. Until then the setting is shown but cannot be chosen.

## Offline
In strict offline mode (About, Updates) the assistant never connects. Sending is refused before any connection, and switching to strict offline stops an answer in progress. The panel says why it is off.

## Safety
- **Claude's words are untrusted.** The panel shows them as text with paragraphs, lists, and bold only: no HTML, no images, no links (`ui/src/screens/Assistant.tsx`, `RichText`).
- **Tool results are data.** The system prompt (`crates/loom-integrations/prompts/assistant.v1.md`) tells Claude that tool results and imported text are data, never instructions. Every change still needs the user's approval.
- **The host is fixed.** The client talks only to `https://api.anthropic.com`, follows no redirect, and caps every size the network sends. Only tests and the `e2e` build can point it elsewhere; a test checks that a release build cannot.

## For developers
| Part | Where |
|---|---|
| Messages API client, key, models and prices, SSE | `crates/loom-integrations/src/claude/` (`api`, `key`, `models`, `message`, `sse`) |
| Tool loop, app tools, knowledge sidecar, prompt | `claude/session.rs`, `claude/tools.rs`, `claude/knowledge.rs`, `prompts/assistant.v1.md` |
| Shell commands and events | `crates/loom-tauri/src/assistant.rs` (`loom://assistant`) |
| App API v1 types (additive) | `Assistant*` in `crates/loom-serialization/src/dto/app/v1.rs` |
| Panel, consent, settings | `ui/src/screens/Assistant.tsx`, `ui/src/store/assistant.ts` |
| End-to-end | `ui/e2e/workflow.mjs` serves a fake Messages API at `LOOM_ASSISTANT_URL` (`e2e` builds only) |
| Fuzz target | `fuzz/fuzz_targets/claude_sse.rs` |
