//! Nessa gateway with mandatory credential authentication and per-operation authorization.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod bootstrap;
pub mod composition;
mod infrastructure;
pub use nessa_conversation as conversation;
pub use nessa_gateway::{
    agents, app, attachments, browser_session, cli, core, desktop_runtime, env, external_events,
    github, github_relay, guest_bridge, health, host_install, limits, mcp_servers, product, relay,
    remote_gateways, secrets, server, timer, vault, voice, web_app, webhooks,
};
use nessa_gateway_desk::{host_client, terminal};
#[cfg(unix)]
pub use nessa_gateway_machines::workspaces;
pub use nessa_gateway_machines::{agent_warm_up, devices};

pub use bootstrap::run;

#[cfg(test)]
pub(crate) use nessa_conversation_stores::conversation_test_support;

#[cfg(all(test, unix))]
pub(crate) use nessa_conversation_stores::app_call_test_support;
