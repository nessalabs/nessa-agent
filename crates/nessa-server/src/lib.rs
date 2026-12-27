//! Nessa gateway with mandatory credential authentication and per-operation authorization.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod bootstrap;
pub mod composition;
mod infrastructure;
pub use nessa_conversation as conversation;
pub use nessa_gateway::{
    app, attachments, browser_session, desktop_runtime, guest_bridge, health, limits, mcp_servers,
    product, server, timer, web_app,
};
use nessa_gateway_desk::{host_client, terminal};
pub use nessa_gateway_host::{cell, cli, core, env, host_install};
#[cfg(unix)]
pub use nessa_gateway_machines::workspaces;
pub use nessa_gateway_machines::{agent_warm_up, agents, devices};
pub use nessa_gateway_work::github_relay;
pub use nessa_relay::relay;
pub use nessa_webhook_delivery::webhooks;

pub use bootstrap::run;

#[cfg(test)]
pub(crate) use nessa_conversation_stores::conversation_test_support;

#[cfg(all(test, unix))]
pub(crate) use nessa_conversation_stores::app_call_test_support;
