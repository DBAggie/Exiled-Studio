# ADR-017: Local MCP Server as Reference Addon

- Status: Accepted; Amendment 1 (a token kept between starts, accepted 2026-11-14); Amendment 2 (Claude in the application, proposed and accepted as written by the maintainer 2026-11-30)
- Date: 2026-11-08

## Decision
The first Claude integration, and the reference implementation of the addon API (ADR-010), is a **local MCP server** exposed by the application over stdio or localhost.
- Tools and resources map onto the public command/query/event API: read build projections and calculation breakdowns; propose or apply commands (item edits, config changes); compare alternatives.
- **Read-only by default.** Write commands require approval in the app, or a standing grant the user can revoke.
- Write commands go through the normal command path, so they are undoable and recorded in history like any user action.
- The app contains no LLM API key, no model calls, and no outbound network for this feature. MCP clients (Claude Desktop, Claude Code, others) connect to it.
- The MCP surface is versioned with the addon API contract.

## Deferred
An in-app assistant panel that calls the Claude API (key handling, consent for sending build data, cost display).

## Consequences
- MCP tool definitions are a public contract and are tested like the API.
- Localhost transport needs authentication (a bearer token: per session, or kept between starts in the OS's protected store per Amendment 1) and binds to loopback only.

## Amendment 1 (2026-11-14): a token kept between starts (accepted)
Proposed in the UX sprint 2 session (UX-26, `docs/ui/ux-walkthrough.md`); **accepted by the maintainer 2026-11-14** and implemented in the same sprint.

### Context
UX-26: the server takes a new port and a new token at every start, so the user re-runs `claude mcp add` after each restart. The port half needs no decision (this ADR does not fix the port): the shell now tries the last port first and falls back to an ephemeral one (`loom_integrations::mcp::Server::start_on`). The token half does: this ADR says "per-session token", and ADR-011 says credentials use OS-protected storage when required.

### Proposal
- The token is made once and kept between starts in OS-protected storage (Windows Credential Manager, the Secret Service on Linux, the Keychain on macOS), never in `settings.json` or any plain file.
- **Rotate** in the AI connection screen makes a new one at once (the running server takes it; old clients are refused). Stopping the server does not rotate it.
- Where no protected store is available, the token stays per session (today's behaviour), and the screen says why.
- Unchanged: loopback only, the `Host` and `Origin` checks, read-only by default, the standing grant never stored.

### Consequences
- Pro: `claude mcp add` is run once. Con: a long-lived secret on disk (protected by the OS user account) instead of one that dies with the session; a new dependency for the OS store (a reviewed crate, `cargo-deny`).

### Implementation
- `loom_integrations::mcp::token`: `TokenStore`, `OsStore` (the `keyring` crate 3.6.3, MIT or Apache-2.0, with only its native back ends: Windows Credential Manager, the macOS Keychain, the Linux kernel keyring; no D-Bus or C library), `NoStore`, `kept_token`, `rotate`. The credential is named "Exiled Studio MCP server"; it holds only the token.
- The shell (`loom-tauri`) starts the server with the kept token (`Server::start_with`) and has `mcp_rotate`: a new token, kept, and a running server restarted on its port with it. `McpStatus.token_kept` (app API v1, additive) tells the screen which case it is in; the screen has **Rotate token**.
- Linux: the kernel keyring keeps the token for the login session, not across a reboot; after one, a new token is made and kept. Tests and the `e2e` build use `NoStore`, so they never touch the user's credentials.

## Amendment 2 (proposed 2026-11-30, accepted 2026-11-30): Claude in the application
Proposed with the plan `dev/active/claude-in-app/` (PR #190); **accepted as written by the maintainer 2026-11-30**, who chose a spending warning (no hard cap) the same day.

### Context
The maintainer decided on 2026-11-30 that Claude should work inside the application, before 1.0 ("We want to have claude integrated into the application"; "I would like it to be before 1.0"). The maintainer's answers:
- **Engines:** both: the user's own API key, and the user's installed Claude Code.
- **What Claude may do:** answer, and propose edits the user approves.
- **Model:** Claude Opus 5.5 by default.
- **Placement:** a side panel.

The Decision above says the app holds no LLM API key, makes no model calls, and has no outbound network for this feature. "Deferred" names this panel, with its open problems: key handling, consent for sending build data, and cost display.

### Decision
- **An assistant panel** inside the application talks to Claude through one of two engines the user chooses in settings.
- **The API engine:**
  - The user's own Anthropic API key, entered by the user and kept only in the OS's protected store, as the MCP token is (Amendment 1). It never goes in `settings.json`, logs, the diagnostic package, or the UI.
  - The shell calls the Claude API from an integration adapter (`loom_integrations::claude`; ADR-011). The tool loop runs there, over this ADR's tools, called in-process.
- **The Claude Code engine:**
  - The app runs the user's installed Claude Code, connected to a dedicated assistant listener on loopback (not the user's MCP server) and to the knowledge server (ADR-018).
  - The app never reads or stores Claude Code's credentials.
- **The knowledge tools** reach both engines through the shipped knowledge server over stdio; no shipped crate depends on its code.
- **Edits keep this ADR's rules.** Every edit the assistant proposes is a change request with a preview, applied only when the user approves it, through the normal command path (undo, history). There is no standing grant for the assistant.
- **Consent and cost:**
  - Nothing is sent before the user's first message, and nothing at all before a one-time consent that says what is sent (the question, the screen's context, and the tool results Claude asks for) and to whom.
  - The API engine shows each turn's and the session's cost.
- **Offline and privacy:**
  - Strict-offline mode disables the panel, with no connection attempted (ADR-010).
  - No telemetry.
  - Conversations are kept in memory for the session and never written to the build file.
- **Tool results are data, not instructions.** Imported text (notes, item text) reaches Claude only as tool results, and the approval step stands between Claude and any change.

### Enforcement
The outcomes above need these mechanisms, since today's code does otherwise (the plan review of 2026-11-30):
- **A request's origin.** Every change request carries its origin, `mcp` or `assistant`.
  - The writer never applies the standing grant to an `assistant` request.
  - `assistant` requests are admitted by the assistant's consent, not by the MCP screen's requests toggle.
- **The assistant listener** for Claude Code:
  - Its token is fresh, random, never kept, and ends with the session.
  - It does not replace the user's MCP endpoint or grant.
  - It tags every request `assistant`.
  - Its token never appears on a command line.
- **Claude Code locked down:**
  - no built-in tools (shell, files, web);
  - only the app's two servers;
  - none of the user's hooks or settings;
  - an empty working folder;
  - no transcripts saved;
  - the stored API key never in its environment.
- **One fixed API host.** The API host is fixed in release builds; an override exists only for tests.
- **Strict offline at the adapter.** The adapter cannot connect without permission the shell grants from the update mode. Switching to strict offline cancels a running session.
- **No content in records.** The key and the conversation's content never reach logs, crash records, or the diagnostic package; only counts, error codes, and costs do.
- **Model output is untrusted:**
  - rendered as plain text or a small Markdown subset, with no HTML and no remote images;
  - links open only when the user clicks them;
  - the content security policy is unchanged.
- **Linux key lifetime.** On Linux the kernel keyring keeps the key until reboot (Amendment 1), and the settings say so.

### Consequences
- **Pro:**
  - users get help with the build without setting up an MCP client;
  - the same tools and approval flow serve both engines and outside clients.
- **Con:**
  - the app now makes model calls and holds a user's key;
  - a second engine to test;
  - API changes (models, prices, betas) to follow with app updates.
- **Tests:**
  - no connection in strict offline;
  - the key in no file, log, or diagnostic package;
  - the panel against a fake transport in CI's `e2e`.
- **The Claude Code engine depends on Anthropic's terms** for third-party apps that run it. If they rule it out, the API engine ships alone.
- **Unchanged:** the loopback server, its token, and its rules (above and Amendment 1); outside MCP clients keep working as they do.
