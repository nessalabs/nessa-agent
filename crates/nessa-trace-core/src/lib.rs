//! Pure turn and session traceability folds, steer classification, and rule-citation parsing.
//!
//! ```text
//! nessa-session-records / metadata.sqlite3
//!              |
//!              v
//!   +----------------------+
//!   |   nessa-trace-core   |
//!   |  - timeline          |
//!   |  - tools             |
//!   |  - steers            |
//!   |  - rule_citations    |
//!   +----------------------+
//!              |
//!              v
//! nessa-projection / nessa-conversation -> SessionView -> ChatDetails
//! ```
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod rule_citations;
pub mod steers;
#[cfg(kani)]
mod steers_proofs;
pub mod timeline;
#[cfg(kani)]
mod timeline_proofs;
pub mod tools;
