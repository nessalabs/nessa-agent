//! Configures and opens a Kiro session through shared ACP sessions.
//!
//! ```text
//! host config -> KiroAcpProvider -> private process home -> ACP session
//!                                     |
//!                       Kiro agent selection and its checks
//! ```
//! Arrows show construction and validation. Process startup, resume, and the
//! launch fingerprint remain shared ACP responsibilities. Each process gets a
//! private home, so no sign-in or setting of the person's own Kiro is read;
//! credentials enter only through the caller-supplied
//! [`crate::infrastructure::acp::sessions::AcpConfig`] credential environment.
mod binding;
mod deletion;
mod profile;
pub use binding::{KiroAcpProvider, PROVIDER_NAME};
