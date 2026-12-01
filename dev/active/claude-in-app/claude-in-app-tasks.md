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
- [x] Tauri commands `assistant_status`, `assistant_consent`, `assistant_settings`, `assistant_set_key`, `assistant_clear_key`, `assistant_new_chat`, `assistant_send`, `assistant_cancel` (`loom_tauri::assistant`), events on `loom://assistant`; app API v1 `AssistantStatus`, `AssistantSettings`, `AssistantEvent`, `AssistantModel`, `AssistantCut`, `AssistantEngine`, `AssistantEffort`, `AssistantOutcome` (additive); TS bindings and the UI client and fake (`ui/src/api`). The answer runs on its own thread (reqwest's blocking client).
- [x] From the C3/C4 review: `loom-tauri`'s `e2e` forwards `loom-integrations/e2e`; a failure logs only its code (the API's message goes to the panel); `context-full` and `refused` (with the tools that ran) reach the panel as outcomes; the screen name is filtered by the session.
- [x] Consent (its time only) and the settings in `settings.json` (`loom_app::bundles::AssistantSaved`: engine, model, effort, the warning in cents, .00 by default); consent admits the assistant's requests at start and when given.
- [x] Strict offline: `assistant_send` refuses before any connection (`ASSISTANT_OFFLINE`), and `set_update_mode` to strict offline cancels a running answer (test: done `cancelled` within 2 s).
- [x] Leak test (`tests/ipc_workflow.rs`, `assistant::an_answer_should_need_consent_and_a_key_and_leave_nothing_behind`): a key, a question, and an answer seeded with markers; none is in any file under the data folder (`settings.json`, logs, crash records) or the diagnostic package. Tests use `Paths::assistant_engine` (a scripted model) and an in-memory key store: no test connects or touches the user's credentials.
- [ ] Claude Code engine (`ASSISTANT_ENGINE` until C5).

## C7. Side panel
- [x] Panel per the approved mockups (`ui/src/screens/Assistant.tsx`, state `ui/src/store/assistant.ts`): "Ask Claude" in the header opens it as a third column (over the page in a narrow window); the empty state with three examples; messages, tool lines ("Read the build", cut-short and failed marked), the answer streamed, a fallback noted, the estimated cost per answer and chat; the request card (the AI connection page's `Request`) filtered to the assistant's pending requests; Stop while answering; New chat; the error with Try again and the key link, the refusal (the message taken back), the other endings, strict offline, the spending warning (Keep going, New chat, Change the amount). The consent dialog before the first message (and from the settings' "Agree and turn Claude on"); the settings on the AI connection page (engine, Claude Code disabled until C5; key saved, hint, Replace, Remove, the Linux note; model and thinking; the warning; turn off). One wording change from the mockup: the settings are on the AI connection page (there is no Settings page), so the consent's last line says so.
- [x] Restricted rendering (`RichText`: paragraphs, lists, bold; everything else literal text, no links); hostile-payload test (HTML, a script, an image, a `javascript:` link, an anchor rendered inert).
- [x] Keyboard and screen reader: the panel is a labelled `complementary` region with a `log`, the composer labelled with the screen Claude sees, Enter sends and Shift+Enter breaks a line, errors are alerts and endings status; `a11y.test.tsx` covers the panel; the notices' colour pairs in `theme/pairs.ts`.

## C8. e2e and docs
- [x] CI `e2e` with the fake transport: `ui/e2e/workflow.mjs` serves a fake Messages API (recorded streams: a `request_build_change` call, then an answer) at `LOOM_ASSISTANT_URL` (`run.sh`, `run.ps1`), which only an `e2e` build reads (`loom_tauri::e2e_assistant`, the real client with `with_base_url`); the run saves a key, asks, agrees (nothing sent before), approves the change from the panel, undoes it, and checks the requests' API version, key header, and streaming. Not run on this computer (no tauri-driver or msedgedriver here): CI's `e2e` job is its first run.
- [x] `docs/assistant/README.md` (what is sent and to whom, what is kept, cost, engines, offline, safety, the code map); the README's Privacy section; the download page's lead and notes (`site/index.html`: it no longer says nothing is ever sent).
- [x] AGENTS.md network paths list (the client wired through `assistant_send`; the knowledge server as a local child process).
- [x] Handoff, CLAUDE.md, ACTION-PLAN updated.

## C9. Maintainer-run eval
- [ ] 20 questions with expected facts and the rule for "right", written first (`docs/assistant/eval.md`).
- [ ] Both engines; model, effort, app version and spend recorded; at least 18 of 20 right on each.
