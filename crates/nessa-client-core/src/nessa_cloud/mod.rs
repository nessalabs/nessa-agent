//! The phone's Nessa Cloud account: signing in, the account's devices, and
//! introducing the phone to one of its computers
//! (`design/features/gateway/phone-cloud-account.md`).
//!
//! ```text
//! NessaCloud ──▶ CloudClient / SignedInClient ──▶ Nessa Cloud
//!            ──▶ CloudBrowser: the website's device page, and its answer
//!            ──▶ Book ──▶ PhoneRecord (what each step does)
//!                     ──▶ CloudKeychain (one item)
//! NessaCloud::introduction ──▶ pairing::PhoneIntroduction ──▶ NativeEnrollmentClient::introduce
//! ```
//!
//! Arrows are calls. `domain` holds the decisions and owns no I/O. Tries,
//! signatures and the token's renewal are `nessa_cloud_client`'s. A computer
//! on the list grants nothing; its owner approves the phone there.
mod application;
mod domain;

pub use application::{CloudBrowser, CloudKeychain, CloudSetup, NessaCloud};
pub use domain::{
    phone_name, sign_in_page, CloudAccount, CloudDevice, CloudFailure, CloudPerson,
    ReachableComputer, DEFAULT_PHONE_NAME,
};
pub use nessa_cloud_client::contract::DeviceKind;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/mod.rs"]
mod tests;
