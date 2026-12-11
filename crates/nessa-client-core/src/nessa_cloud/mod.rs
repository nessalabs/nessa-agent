//! The phone's Nessa Cloud account and the account device directory
//! (`nessa-cloud/docs/device-directory-spec.md`, section 5.7; ADR 2111).
//!
//! ```text
//! sign_in ──▶ CloudBrowser: nessa-cloud phone/enroll?phone_key&state ──▶ callback bundle
//!         ──▶ domain::admit: phone token under the pinned issuer, A_p, user, plan, expiry
//!         ──▶ CloudKeychain: A_p seed + account, one item
//!         ──▶ SignedDirectory ──PUT /v1/devices/self──▶ DirectoryHttp
//! gateways ──▶ SignedDirectory ──GET /v1/devices?kind=gateway──▶ DirectoryHttp
//!          ──▶ domain::accepted_gateways: attestation, account, keys, signatures, seq
//! sign_out ──▶ SignedDirectory ──DELETE /v1/devices/self──▶ then CloudKeychain::remove
//! introduction ──▶ pairing::PhoneIntroduction signed by A_p ──▶ NativeEnrollmentClient::introduce
//! ```
//!
//! Arrows are calls. `domain` holds the checks and owns no I/O; it consumes
//! `nessa_protocol::nessa_cloud` for every byte layout, token and name rule.
//! `application` owns the ports (keychain, directory HTTP, browser,
//! entropy) and the one service, [`NessaCloud`]; the wall clock is
//! `nessa_auth`'s port. `infrastructure` puts the ports on `ReqwestHttp` and
//! the operating system's randomness. Signed out, nothing is sent: every
//! request first needs the kept account. A gateway the directory lists
//! grants nothing; its owner approves the phone on the gateway.
mod application;
mod domain;
mod infrastructure;

pub use application::{
    CloudBrowser, CloudEntropy, CloudKeychain, DirectoryAnswer, DirectoryHttp, DirectoryMethod,
    DirectoryRequest, NessaCloud,
};
pub use domain::{
    accepted_gateways, admit, callback_bundle, enroll_address, phone_name, CloudAccount,
    CloudFailure, CloudGateway, PhoneKey, SeenRecords, ACCESS_DENIED, DEFAULT_PHONE_NAME,
};
pub use infrastructure::OsCloudEntropy;

#[cfg(test)]
#[path = "../../tests/nessa_cloud/mod.rs"]
mod tests;
