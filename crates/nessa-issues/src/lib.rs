//! Issues (nessa-agent#1540): durable pieces of work in a project, which
//! threads work on them (exactly one lead, any number of helpers), and their
//! append-only timeline of comments and events.
//!
//! ```text
//! infrastructure ──▶ application ──▶ domain
//! (SQLite, Cedar)    (service, ports) (Issue and its moves)
//! ```
//! Arrows point at what a layer uses. The statechart is
//! `docs/state/services/gateway/issue-lifecycle.md`. The rest of the gateway
//! knows issues only through `nessa-gateway`'s `product/issues.rs` and the
//! `IssueTools` built-in server, so removing this crate removes the feature.
// Outside tests, time is read only through nessa_timer::clock (clippy.toml;
// CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod infrastructure;
