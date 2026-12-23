//! The one bounded fold of a conversation's committed SDK records into the
//! view the gateway answers `conversation.read` with and a device shows
//! offline.
//!
//! ```text
//! projection --> records --> nessa-protocol (view shapes)
//!            --> tool_uis (port: a tool's declared UI)
//!            --> nessa-agent-engine (committed records)
//! ```
//! Arrows are compile-time dependencies.
//!
//! The view's shapes are the protocol's, so a client can read a view without
//! the SDK. Reading SDK records into them is here, so the protocol does not
//! depend on the SDK.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod projection;
pub mod records;
pub mod tool_uis;
pub mod transcript;
mod view_of;

pub use projection::*;
pub use tool_uis::{McpToolUis, NoMcpToolUis};
pub use view_of::{IntoView, ViewOf};
