//! Nessa gateway with mandatory credential authentication and per-operation authorization.
//!
//! This crate is composition only: it reads configuration, wires the gateway
//! (`nessa-gateway`) to its stores and features, and starts it. The gateway's
//! modules are re-exported under their old paths.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod bootstrap;
pub mod composition;
pub use nessa_conversation as conversation;
pub use nessa_gateway::{
    agents, app, attachments, browser_session, cli, core, desktop_runtime, env, external_events,
    github, github_relay, guest_bridge, health, host_client, host_install, installed_apps, limits,
    mcp_servers, product, relay, remote_gateways, secrets, server, terminal, timer, vault, voice,
    web_app, webhooks,
};
#[cfg(unix)]
pub use nessa_gateway_machines::workspaces;

pub use nessa_gateway_machines::{agent_warm_up, devices};

pub use bootstrap::run;

#[cfg(test)]
pub(crate) use nessa_conversation::conversation_test_support;

#[cfg(all(test, unix))]
pub(crate) use nessa_conversation::app_call_test_support;
