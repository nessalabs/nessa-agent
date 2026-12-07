//! How Antigravity's own CLI reports being signed in.
//!
//! `agy` keeps its Google sign-in as one login keychain item on macOS. Nessa
//! asks only whether that item is there; it never reads, copies or moves it.
//! On other hosts nothing names where `agy` keeps its sign-in, so the question
//! is one this machine cannot ask, and the first turn's sign-in error decides.

use crate::agents::application::ProbeFailure;
#[cfg(target_os = "macos")]
use crate::agents::infrastructure::vendors::keychain::{self, KeychainItem};

/// The item `agy` writes when a person signs in. Asked after, never read.
#[cfg(target_os = "macos")]
const KEYCHAIN_ITEM: KeychainItem = KeychainItem {
    service: "gemini",
    account: Some("antigravity"),
};

/// Whether the login keychain holds Antigravity's sign-in.
#[cfg(target_os = "macos")]
pub(in crate::agents) fn sign_in() -> Result<bool, ProbeFailure> {
    keychain::holds(KEYCHAIN_ITEM)
}

/// No known place to look, which is a question not asked rather than a no.
#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn sign_in() -> Result<bool, ProbeFailure> {
    Err(ProbeFailure::NothingToAsk)
}

/// The keychain item's modified date, which changes when `agy` signs in again.
#[cfg(target_os = "macos")]
pub(in crate::agents) fn version() -> Option<String> {
    keychain::modified(KEYCHAIN_ITEM)
}

/// No keychain item to date.
#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn version() -> Option<String> {
    None
}
