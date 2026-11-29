//! Shared domain language for credentials Nessa gives local coding agents.
//!
//! Credential adapters can share these validated values without moving
//! keychain names or operating-system effects into the domain.
//!
//! ```text
//! gateway source ──▶ AgentCredential
//!                          │
//!                          └── private validated text + credential kind
//! ```
//! Arrows mean construction or consumption of the immutable domain value.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod domain;
pub use domain::value_objects::{
    AgentCredential, AgentCredentialError, AgentCredentialKind, CredentialAgent,
    CredentialNamespace, CredentialNamespaceError,
};
