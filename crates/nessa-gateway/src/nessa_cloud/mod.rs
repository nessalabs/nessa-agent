//! Nessa Cloud account enrollment and encrypted connection ownership.
//!
//! ```text
//! composition -> config / gateway Ed25519 key / vault store / loopback callback / durable audit
//! product::nessa_cloud -> application::NessaCloudConnections -> domain value objects
//! ```
//! Arrows represent construction or inward calls. Domain types hold no I/O,
//! clock, or transport dependencies.
pub mod account_key;
pub mod application;
pub mod builders;
pub mod copies;
pub mod directory;
pub mod domain;
pub mod infrastructure;
pub mod publish;
pub mod shared_docs;
pub mod usage;
pub mod webhooks;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/enrollment.rs"]
mod enrollment_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/webhooks/mod.rs"]
mod webhooks_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/directory_support.rs"]
pub(crate) mod directory_support;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/directory.rs"]
mod directory_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/device_introduction.rs"]
mod device_introduction;
#[cfg(test)]
#[path = "../../tests/nessa_cloud/phone_introduction.rs"]
mod phone_introduction_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/one_sign_in.rs"]
mod one_sign_in_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/usage.rs"]
pub(crate) mod usage_tests;
