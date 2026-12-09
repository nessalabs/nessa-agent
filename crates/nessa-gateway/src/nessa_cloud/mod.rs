//! Nessa Cloud account enrollment and encrypted connection ownership.
//!
//! ```text
//! composition -> config / gateway Ed25519 key / vault store / loopback callback / durable audit
//! product::nessa_cloud -> application::NessaCloudConnections -> domain value objects
//! ```
//! Arrows represent construction or inward calls. Domain types hold no I/O,
//! clock, or transport dependencies.
pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod webhooks;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/enrollment.rs"]
mod enrollment_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/webhooks.rs"]
mod webhooks_tests;
