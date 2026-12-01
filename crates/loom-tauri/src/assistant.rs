//! The assistant panel's commands (ADR-017 Amendment 2; plan step C6): the
//! user's consent, key, and settings, and one message at a time to Claude
//! through `loom_integrations::claude`.
//!
//! - **Consent** first: nothing is sent before the user agrees, and the
//!   agreement (its time only) is kept in `settings.json`. It also admits
//!   the assistant's change requests (`App::set_assistant_requests`),
//!   which always wait for the user's approval.
//! - **Strict offline** refuses before any connection (no
//!   `claude::api::Connect` is made), and switching to it stops a running
//!   answer ([`Assistant::cancel`], called by `set_update_mode`).
//! - **The key** is kept in the OS store and never crosses the IPC
//!   boundary back: the UI sees whether one is saved and its hint.
//! - **Nothing of the chat is kept**: it lives in memory until a new chat
//!   or the application closes. Logs get error codes only.
//! - The answer runs on its own thread: reqwest's blocking client must not
//!   run on the async runtime.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use loom_app::App;
use loom_app::api;
use loom_app::bundles::{AssistantSaved, Settings};
use loom_integrations::claude::api::{ApiError as ClaudeError, Client, Connect, Effort, Request};
use loom_integrations::claude::key::{KeyStore, Secret};
use loom_integrations::claude::knowledge::Knowledge;
use loom_integrations::claude::message::{Message, Progress};
use loom_integrations::claude::models;
use loom_integrations::claude::session::{self, AssistantEvent, Conversation, Engine, Outcome};
use loom_integrations::claude::tools::{AppTools, ToolSource};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::{Answer, Ctx, updates};

/// The assistant's event channel (the UI listens).
pub const ASSISTANT_EVENT: &str = "loom://assistant";
/// The knowledge server's program, shipped beside the application
/// (`tauri.knowledge.conf.json`).
const SIDECAR: &str = "exiled-studio-knowledge-mcp";
/// The default spending warning, in cents (the approved mockup's $2.00).
const DEFAULT_WARNING_CENTS: u32 = 200;

/// Makes the model a message is sent to. The application sends to
/// Anthropic's API; tests pass a scripted model, so no test connects.
#[derive(Clone)]
pub struct EngineHook(pub Arc<dyn Fn() -> Box<dyn Engine + Send> + Send + Sync>);

impl std::fmt::Debug for EngineHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EngineHook")
    }
}

/// The API engine, owning its client, permission, and key.
struct ApiModel {
    client: Client,
    connect: Connect,
    key: Secret,
}

impl Engine for ApiModel {
    fn send(
        &self,
        request: &Request,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Message, ClaudeError> {
        self.client
            .stream(&self.connect, &self.key, request, cancel, progress)
    }
}

struct Chat {
    conversation: Conversation,
    knowledge: Option<Knowledge>,
    tried_knowledge: bool,
}

impl Chat {
    fn new(saved: &AssistantSaved) -> Self {
        Self {
            conversation: Conversation::new(&model_of(saved), effort_of(saved.effort)),
            knowledge: None,
            tried_knowledge: false,
        }
    }
}

/// The assistant's state in the shell.
pub struct Assistant {
    keys: Box<dyn KeyStore>,
    hook: Option<EngineHook>,
    sidecar: Option<PathBuf>,
    data: PathBuf,
    settings: PathBuf,
    chat: Arc<Mutex<Chat>>,
    cancel: Mutex<Arc<AtomicBool>>,
    running: Arc<AtomicBool>,
}

fn model_of(saved: &AssistantSaved) -> String {
    saved
        .model
        .clone()
        .filter(|m| models::find(m).is_some_and(|m| m.offered))
        .unwrap_or_else(|| models::DEFAULT.to_owned())
}

const fn effort_of(effort: api::AssistantEffort) -> Effort {
    match effort {
        api::AssistantEffort::Quick => Effort::Low,
        api::AssistantEffort::Balanced => Effort::Medium,
        api::AssistantEffort::Thorough => Effort::High,
    }
}

fn error(code: &str, message: &str) -> api::ApiError {
    api::ApiError::new(code, message)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn dollars(cost: models::Cost) -> f64 {
    cost.dollars()
}

impl Assistant {
    /// The assistant, keeping its key in `keys`, its settings in
    /// `settings`; `hook` replaces the API in tests.
    #[must_use]
    pub fn new(
        keys: Box<dyn KeyStore>,
        hook: Option<EngineHook>,
        data: &Path,
        settings: PathBuf,
    ) -> Self {
        // The knowledge server beside the application, when it is there
        // (an installed application; not a development run or a test).
        let sidecar = if hook.is_some() {
            None
        } else {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .map(|dir| dir.join(format!("{SIDECAR}{}", std::env::consts::EXE_SUFFIX)))
                .filter(|p| p.is_file())
        };
        let saved = Settings::load(&settings).assistant.unwrap_or_default();
        Self {
            keys,
            hook,
            sidecar,
            data: data.to_owned(),
            settings,
            chat: Arc::new(Mutex::new(Chat::new(&saved))),
            cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    fn saved(&self) -> AssistantSaved {
        Settings::load(&self.settings).assistant.unwrap_or_default()
    }

    fn chat(&self) -> MutexGuard<'_, Chat> {
        self.chat.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the user agreed to what the assistant sends.
    #[must_use]
    pub fn consented(&self) -> bool {
        self.saved().consented_at.is_some()
    }

    /// Stops a running answer.
    pub fn cancel(&self) {
        self.cancel
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .store(true, Ordering::Relaxed);
    }

    /// The assistant's state under the update `mode`.
    #[must_use]
    pub fn status(&self, mode: api::UpdateMode) -> api::AssistantStatus {
        let saved = self.saved();
        let key = self.keys.load();
        let running = self.running.load(Ordering::Relaxed);
        // While an answer runs, the chat is locked: its numbers wait.
        let (chatting, cost, partial) = match self.chat.try_lock() {
            Ok(chat) => (
                !chat.conversation.history().is_empty(),
                dollars(chat.conversation.cost()),
                chat.conversation.cost_partial(),
            ),
            Err(_) => (true, 0.0, false),
        };
        api::AssistantStatus {
            consented: saved.consented_at.is_some(),
            consented_at: saved.consented_at,
            engine: saved.engine,
            model: model_of(&saved),
            effort: saved.effort,
            spend_warning: match saved.spend_warning_cents.unwrap_or(DEFAULT_WARNING_CENTS) {
                0 => None,
                cents => Some(f64::from(cents) / 100.0),
            },
            key_saved: key.is_some(),
            key_hint: key.map(|k| k.hint()),
            key_until_restart: cfg!(target_os = "linux"),
            models: models::MODELS
                .iter()
                .filter(|m| m.offered)
                .map(|m| api::AssistantModel {
                    id: m.id.to_owned(),
                    name: m.name.to_owned(),
                })
                .collect(),
            offline: mode == api::UpdateMode::StrictOffline,
            answering: running,
            chatting,
            cost,
            cost_partial: partial,
        }
    }

    /// Records the user's consent, or withdraws it (which also stops a
    /// running answer and forgets the chat).
    pub fn consent(&self, app: &App, agree: bool) {
        Settings::update(&self.settings, |s| {
            let a = s.assistant.get_or_insert_with(AssistantSaved::default);
            a.consented_at = agree.then(now);
        });
        app.set_assistant_requests(agree);
        if !agree {
            self.cancel();
            if !self.running.load(Ordering::Relaxed) {
                *self.chat() = Chat::new(&self.saved());
            }
        }
    }

    /// Saves the settings; a new model or effort applies from the next
    /// chat (at once when the chat is empty).
    ///
    /// # Errors
    /// `ASSISTANT_SETTINGS` for a model the settings do not offer or a
    /// warning outside $0.01 to $1,000.
    pub fn set(&self, settings: &api::AssistantSettings) -> Answer<()> {
        if !models::find(&settings.model).is_some_and(|m| m.offered) {
            return Err(error(
                "ASSISTANT_SETTINGS",
                "not a model the settings offer",
            ));
        }
        let cents = match settings.spend_warning {
            None => 0,
            Some(d) if d.is_finite() && (0.01..=1000.0).contains(&d) => {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "checked to be between 0.01 and 1,000 above"
                )]
                let c = (d * 100.0).round() as u32;
                c
            }
            Some(_) => {
                return Err(error(
                    "ASSISTANT_SETTINGS",
                    "the warning must be between $0.01 and $1,000",
                ));
            }
        };
        Settings::update(&self.settings, |s| {
            let a = s.assistant.get_or_insert_with(AssistantSaved::default);
            a.engine = settings.engine;
            a.model = Some(settings.model.clone()).filter(|m| m != models::DEFAULT);
            a.effort = settings.effort;
            a.spend_warning_cents = Some(cents);
        });
        if !self.running.load(Ordering::Relaxed) {
            let mut chat = self.chat();
            if chat.conversation.history().is_empty() {
                *chat = Chat::new(&self.saved());
            }
        }
        Ok(())
    }

    /// Saves the user's API key in the OS store.
    ///
    /// # Errors
    /// `ASSISTANT_KEY` for text that is not a key, or a store that does not
    /// keep it.
    pub fn set_key(&self, text: &str) -> Answer<()> {
        let key = Secret::new(text).ok_or_else(|| {
            error(
                "ASSISTANT_KEY",
                "not an API key (paste the key from console.anthropic.com)",
            )
        })?;
        if !self.keys.save(&key) {
            return Err(error(
                "ASSISTANT_KEY",
                "the system's credential store did not keep the key",
            ));
        }
        Ok(())
    }

    /// Forgets the key.
    ///
    /// # Errors
    /// `ASSISTANT_KEY` when the store does not forget it.
    pub fn clear_key(&self) -> Answer<()> {
        if self.keys.clear() {
            Ok(())
        } else {
            Err(error(
                "ASSISTANT_KEY",
                "the system's credential store did not forget the key",
            ))
        }
    }

    /// Starts a new chat.
    ///
    /// # Errors
    /// `ASSISTANT_BUSY` while an answer is written.
    pub fn new_chat(&self) -> Answer<()> {
        if self.running.load(Ordering::Relaxed) {
            return Err(error("ASSISTANT_BUSY", "Claude is still answering"));
        }
        *self.chat() = Chat::new(&self.saved());
        Ok(())
    }

    /// Sends a message from `screen`; the answer comes on
    /// [`ASSISTANT_EVENT`] through `emit`.
    ///
    /// # Errors
    /// `ASSISTANT_OFFLINE` in strict-offline mode, `ASSISTANT_CONSENT`
    /// before the user agreed, `ASSISTANT_ENGINE` for Claude Code (not yet
    /// available), `ASSISTANT_NO_KEY` without a key, `ASSISTANT_BUSY` while
    /// an answer is written, `ASSISTANT_MESSAGE` for an empty or too long
    /// message.
    pub fn send(
        &self,
        app: Arc<App>,
        mode: api::UpdateMode,
        screen: &str,
        text: &str,
        emit: impl Fn(api::AssistantEvent) + Send + 'static,
    ) -> Answer<()> {
        let connect = Connect::from_mode(mode).ok_or_else(|| {
            error(
                "ASSISTANT_OFFLINE",
                "strict-offline mode: the application never connects",
            )
        })?;
        let saved = self.saved();
        if saved.consented_at.is_none() {
            return Err(error(
                "ASSISTANT_CONSENT",
                "agree to what the assistant sends first",
            ));
        }
        if saved.engine == api::AssistantEngine::ClaudeCode {
            return Err(error(
                "ASSISTANT_ENGINE",
                "Claude Code is not available yet; use an API key",
            ));
        }
        let text = text.trim();
        if text.is_empty() || text.chars().count() > session::MAX_QUESTION {
            return Err(error(
                "ASSISTANT_MESSAGE",
                "a message must have 1 to 20,000 characters",
            ));
        }
        let key = self.keys.load().ok_or_else(|| {
            error(
                "ASSISTANT_NO_KEY",
                "save your Anthropic API key in the assistant's settings",
            )
        })?;
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(error("ASSISTANT_BUSY", "Claude is still answering"));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *self.cancel.lock().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&cancel);
        // A switch to strict offline between the check and here stops it
        // through `cancel` too.
        let job = Job {
            chat: Arc::clone(&self.chat),
            running: Arc::clone(&self.running),
            hook: self.hook.clone(),
            sidecar: self.sidecar.clone(),
            data: self.data.clone(),
            app,
            connect,
            key,
            cancel,
            screen: screen.to_owned(),
            text: text.to_owned(),
        };
        std::thread::spawn(move || job.run(&emit));
        Ok(())
    }
}

/// One message's work, on its own thread.
struct Job {
    chat: Arc<Mutex<Chat>>,
    running: Arc<AtomicBool>,
    hook: Option<EngineHook>,
    sidecar: Option<PathBuf>,
    data: PathBuf,
    app: Arc<App>,
    connect: Connect,
    key: Secret,
    cancel: Arc<AtomicBool>,
    screen: String,
    text: String,
}

/// Marks the assistant idle when the job ends, however it ends.
struct Idle(Arc<AtomicBool>);

impl Drop for Idle {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn event(e: AssistantEvent) -> api::AssistantEvent {
    match e {
        AssistantEvent::Text(text) => api::AssistantEvent::Text { text },
        AssistantEvent::Thinking => api::AssistantEvent::Thinking,
        AssistantEvent::ToolStarted { name } => api::AssistantEvent::ToolStarted { name },
        AssistantEvent::ToolFinished {
            name,
            is_error,
            cut,
        } => api::AssistantEvent::ToolFinished {
            name,
            error: is_error,
            cut: cut.map(|(total, sent)| api::AssistantCut {
                total: u64::try_from(total).unwrap_or(u64::MAX),
                sent: u64::try_from(sent).unwrap_or(u64::MAX),
            }),
        },
        AssistantEvent::Fallback { from, to } => api::AssistantEvent::Fallback { from, to },
        AssistantEvent::Cost {
            message,
            conversation,
            partial,
        } => api::AssistantEvent::Cost {
            message: dollars(message),
            chat: dollars(conversation),
            partial,
        },
    }
}

impl Job {
    /// Answers, then marks the assistant idle and unlocks the chat before
    /// the last event, so a status read on `done` or `failed` is current.
    fn run(self, emit: &(impl Fn(api::AssistantEvent) + Send)) {
        let idle = Idle(Arc::clone(&self.running));
        let last = match self.answer(emit) {
            Ok((outcome, tools)) => api::AssistantEvent::Done { outcome, tools },
            Err(e) => {
                tracing::info!(code = e.code(), "the assistant's answer failed");
                // The API's message can quote the request: the panel gets
                // it, the log only the code.
                api::AssistantEvent::Failed {
                    error: error(e.code(), &e.to_string()),
                }
            }
        };
        drop(idle);
        emit(last);
    }

    fn answer(
        self,
        emit: &(impl Fn(api::AssistantEvent) + Send),
    ) -> Result<(api::AssistantOutcome, u32), ClaudeError> {
        let engine: Box<dyn Engine + Send> = match &self.hook {
            Some(hook) => (hook.0)(),
            None => Box::new(ApiModel {
                client: Client::new()?,
                connect: self.connect,
                key: self.key,
            }),
        };
        let mut chat = self.chat.lock().unwrap_or_else(PoisonError::into_inner);
        if !chat.tried_knowledge {
            chat.tried_knowledge = true;
            chat.knowledge = self
                .sidecar
                .as_deref()
                .and_then(|p| Knowledge::start(p, Some(&self.data)).ok());
        }
        let app_tools = AppTools::new(Arc::clone(&self.app));
        let Chat {
            conversation,
            knowledge,
            ..
        } = &mut *chat;
        let mut sources: Vec<&dyn ToolSource> = vec![&app_tools];
        if let Some(k) = knowledge.as_ref() {
            sources.push(k);
        }
        let mut tools = 0u32;
        let result = conversation.ask(
            engine.as_ref(),
            &sources,
            &self.screen,
            &self.text,
            &self.cancel,
            &mut |e| {
                if matches!(e, AssistantEvent::ToolStarted { .. }) {
                    tools += 1;
                }
                emit(event(e));
            },
        );
        let outcome = match result {
            Ok(Outcome::Answered) => api::AssistantOutcome::Answered,
            Ok(Outcome::Refused { .. }) => api::AssistantOutcome::Refused,
            Ok(Outcome::CutOff) => api::AssistantOutcome::CutOff,
            Ok(Outcome::RoundLimit) => api::AssistantOutcome::RoundLimit,
            Ok(Outcome::ContextFull) => api::AssistantOutcome::ContextFull,
            Err(ClaudeError::Cancelled) => api::AssistantOutcome::Cancelled,
            Err(e) => return Err(e),
        };
        Ok((outcome, tools))
    }
}

fn mode<R: Runtime>(handle: &AppHandle<R>) -> api::UpdateMode {
    handle
        .try_state::<updates::Updates>()
        .map_or(api::UpdateMode::AutomaticCheck, |u| u.mode())
}

/// The assistant's state.
#[tauri::command]
pub fn assistant_status<R: Runtime>(
    handle: AppHandle<R>,
    assistant: State<'_, Assistant>,
) -> api::AssistantStatus {
    assistant.status(mode(&handle))
}

/// Records or withdraws the user's consent.
#[tauri::command]
pub fn assistant_consent<R: Runtime>(
    handle: AppHandle<R>,
    ctx: State<'_, Ctx>,
    assistant: State<'_, Assistant>,
    agree: bool,
) -> api::AssistantStatus {
    assistant.consent(ctx.app(), agree);
    assistant.status(mode(&handle))
}

/// Saves the assistant's settings.
///
/// # Errors
/// `ASSISTANT_SETTINGS`.
#[tauri::command]
pub fn assistant_settings<R: Runtime>(
    handle: AppHandle<R>,
    assistant: State<'_, Assistant>,
    settings: api::AssistantSettings,
) -> Answer<api::AssistantStatus> {
    assistant.set(&settings)?;
    Ok(assistant.status(mode(&handle)))
}

/// Saves the API key in the OS store.
///
/// # Errors
/// `ASSISTANT_KEY`.
#[tauri::command]
pub fn assistant_set_key<R: Runtime>(
    handle: AppHandle<R>,
    assistant: State<'_, Assistant>,
    key: String,
) -> Answer<api::AssistantStatus> {
    assistant.set_key(&key)?;
    Ok(assistant.status(mode(&handle)))
}

/// Forgets the API key.
///
/// # Errors
/// `ASSISTANT_KEY`.
#[tauri::command]
pub fn assistant_clear_key<R: Runtime>(
    handle: AppHandle<R>,
    assistant: State<'_, Assistant>,
) -> Answer<api::AssistantStatus> {
    assistant.clear_key()?;
    Ok(assistant.status(mode(&handle)))
}

/// Starts a new chat.
///
/// # Errors
/// `ASSISTANT_BUSY`.
#[tauri::command]
pub fn assistant_new_chat<R: Runtime>(
    handle: AppHandle<R>,
    assistant: State<'_, Assistant>,
) -> Answer<api::AssistantStatus> {
    assistant.new_chat()?;
    Ok(assistant.status(mode(&handle)))
}

/// Sends a message from `screen`; the answer streams on
/// [`ASSISTANT_EVENT`].
///
/// # Errors
/// As [`Assistant::send`].
#[tauri::command]
pub fn assistant_send<R: Runtime>(
    handle: AppHandle<R>,
    ctx: State<'_, Ctx>,
    assistant: State<'_, Assistant>,
    screen: String,
    text: String,
) -> Answer<()> {
    let emitter = handle.clone();
    assistant.send(
        Arc::clone(ctx.app()),
        mode(&handle),
        &screen,
        &text,
        move |e| {
            let _ = emitter.emit(ASSISTANT_EVENT, e);
        },
    )
}

/// Stops the running answer.
#[tauri::command]
pub fn assistant_cancel(assistant: State<'_, Assistant>) {
    assistant.cancel();
}
