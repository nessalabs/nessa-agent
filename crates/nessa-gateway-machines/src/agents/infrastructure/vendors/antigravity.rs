use crate::agents::application::ProbeFailure;
#[cfg(target_os = "macos")]
use crate::agents::infrastructure::vendors::keychain::{self, KeychainItem};

#[cfg(target_os = "macos")]
const KEYCHAIN_ITEM: KeychainItem = KeychainItem {
    service: "gemini",
    account: Some("antigravity"),
};

#[cfg(target_os = "macos")]
pub(in crate::agents) fn sign_in() -> Result<bool, ProbeFailure> {
    keychain::holds(KEYCHAIN_ITEM)
}

#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn sign_in() -> Result<bool, ProbeFailure> {
    Err(ProbeFailure::NothingToAsk)
}

#[cfg(target_os = "macos")]
pub(in crate::agents) fn version() -> Option<String> {
    keychain::modified(KEYCHAIN_ITEM)
}

#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn version() -> Option<String> {
    None
}
