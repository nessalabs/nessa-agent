//! GitHub as Nessa's built-in issue provider (#2283): a stdio MCP server
//! speaking the `provider_*` contract (protocol/providers/mcp/README.md).
//! The gateway starts it as `nessa issue-provider github` with a data
//! directory of its own; the provider signs in to GitHub itself and keeps its
//! token and its comment intent record there.
//!
//! One scope per repository (`repository-<id>`), one handle per issue (its
//! GraphQL node id), every item shareable. The rules it follows across
//! scopes are in docs/state/services/gateway/provider-scopes.md.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod infrastructure;
