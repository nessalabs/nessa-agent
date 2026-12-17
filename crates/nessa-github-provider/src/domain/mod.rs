//! What the GitHub provider decides, with no I/O.
//!
//! ```text
//! scope ── names a repository by id
//! issue ── a GitHub issue read whole ──▶ workflow state, address, comments
//! reaction ── contract name ⇄ GitHub's GraphQL enum
//! sync::cursor ── where a scope's listing stands; when it expires
//! intent ── whether a comment intent posts, answers again, or is uncertain
//! ```
pub mod intent;
pub mod issue;
pub mod reaction;
pub mod scope;
pub mod sync;
