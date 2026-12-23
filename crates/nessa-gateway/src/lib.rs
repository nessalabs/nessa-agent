//! The Nessa gateway's request path: sockets, product routes, admission, and
//! the gateway features they reach. `nessa-server` composes it and starts it.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod agent_warm_up;
pub mod agents;
pub mod app;
pub mod attachments;
pub mod browser_session;
pub mod cell;
pub mod cli;
pub use nessa_conversation as conversation;
pub mod compute;
pub mod core;
pub use nessa_conversation::desktop_runtime;
pub mod devices;
pub mod env;
pub mod external_events;
pub mod github;
pub mod github_relay;
pub mod guest_bridge;
pub mod health;
use nessa_gateway_desk::host_client;
pub mod host_install;
pub mod leader_relay;
pub mod limits;
pub mod live_docs;
pub mod local_team;
pub mod mcp_servers;
pub mod nessa_cloud;
pub mod org_attest;
pub mod product;
pub mod providers;
pub mod relay;
pub mod remote_gateways;
pub mod sandbox_runner;
pub mod secrets;
pub mod server;
pub use nessa_conversation::timer;
use nessa_gateway_desk::terminal;
pub mod voice;
pub mod web_app;
pub mod webhooks;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/agents/support.rs"]
pub mod agents_test_support;

#[cfg(any(test, feature = "test-support"))]
pub use nessa_conversation_stores::conversation_test_support;

#[cfg(test)]
#[path = "../tests/installed_apps/mod.rs"]
mod installed_apps_tests;

#[cfg(test)]
pub(crate) mod told_facts;

#[cfg(test)]
pub(crate) use nessa_conversation_stores::app_call_test_support;

#[cfg(test)]
pub(crate) use nessa_conversation_stores::catalogue_receiver_store;

pub mod vault;

#[cfg(unix)]
pub use nessa_conversation::workspaces;
#[cfg(unix)]
pub mod cloud_boxes;
