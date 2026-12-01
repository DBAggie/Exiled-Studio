//! Network-facing adapters: trade, character import, update checks, and the
//! local MCP addon transport (ADR-011, ADR-017). This is the only layer that
//! may use the network. No telemetry.
//!
//! - [`mcp`]: the local MCP server (Phase 4), loopback only.
//! - [`data_feed`]: the signed data feed and pack downloads (Phase 5, P4).
//! - [`claude`]: the assistant's Messages API client (ADR-017 Amendment 2).

pub mod claude;
pub mod data_feed;
pub mod mcp;
