//! Claude in the application (ADR-017 Amendment 2;
//! `dev/active/claude-in-app/`). The API engine:
//!
//! - [`api`]: the Messages API client, with the [`api::Connect`] gate, the
//!   fixed host, retries, and cancel (plan step C3).
//! - [`key`]: the user's API key, a [`key::Secret`] kept in the OS store.
//! - [`models`]: the models, their prices, and the features each takes.
//! - [`message`]: a streamed answer put back together.
//! - [`sse`]: the capped server-sent events parser.
//! - [`session`]: the conversation and its tool loop (plan step C4).
//! - [`tools`]: the app's tools under the origin `assistant`.
//! - [`knowledge`]: the knowledge tools through the sidecar over stdio.

pub mod api;
pub mod key;
pub mod knowledge;
pub mod message;
pub mod models;
pub mod session;
pub mod sse;
pub mod tools;
