//! Configures and opens an Opencode context through shared ACP sessions.
//!
//! ```text
//! host config -> OpencodeAcpProvider -> private process root -> ACP session
//!                                         |
//!                          Opencode selections and their checks
//! ```
//! Arrows show construction and validation. Process startup, resume, and the
//! launch-input fingerprint that identifies a restorable context remain shared
//! ACP responsibilities, not provider-specific lifecycle implementations. The
//! private process root isolates code-loading configuration and account data.
//! Credentials can enter only through the caller-supplied
//! [`crate::infrastructure::acp::sessions::AcpConfig`]
//! credential environment; this module does not discover an account itself.
//! `deletion` reports a successful `session/delete` as acknowledged only: what
//! Opencode does on it is not known to this binding.
mod binding;
mod deletion;
mod profile;
#[cfg(all(test, unix))]
pub(crate) use binding::SESSION_POLICY;
pub use binding::{OpencodeAcpProvider, PROVIDER_NAME};
