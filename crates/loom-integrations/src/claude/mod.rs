//! Claude in the application (ADR-017 Amendment 2;
//! `dev/active/claude-in-app/`). The API engine's parts so far (plan step
//! C3):
//!
//! - [`api`]: the Messages API client, with the [`api::Connect`] gate, the
//!   fixed host, retries, and cancel.
//! - [`key`]: the user's API key, a [`key::Secret`] kept in the OS store.
//! - [`models`]: the models, their prices, and the features each takes.
//! - [`message`]: a streamed answer put back together.
//! - [`sse`]: the capped server-sent events parser.

pub mod api;
pub mod key;
pub mod message;
pub mod models;
pub mod sse;
