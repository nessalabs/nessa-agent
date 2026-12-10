//! Nessa Cloud account enrollment, encrypted connection ownership, the
//! account's device directory listing and phone introductions.
//!
//! ```text
//! composition -> config / gateway Ed25519 key / vault store / loopback callback / durable audit
//! product::nessa_cloud -> application::NessaCloudConnections -> domain value objects
//! product::nessa_cloud -> directory::NessaCloudDirectory (state) -> NessaCloudConnections
//! NessaCloudConnections::disconnect -> CloudDeparture (directory removal first)
//! native pairing runtime -> infrastructure::CloudIntroductionVerifier -> NessaCloudConnections
//! ```
//! Arrows represent construction or inward calls. Domain types hold no I/O,
//! clock, or transport dependencies.
pub mod application;
pub mod directory;
pub mod domain;
pub mod infrastructure;
pub mod webhooks;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/enrollment.rs"]
mod enrollment_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/webhooks.rs"]
mod webhooks_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/directory_support.rs"]
pub(crate) mod directory_support;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/directory.rs"]
mod directory_tests;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/phone_introduction.rs"]
mod phone_introduction_tests;
