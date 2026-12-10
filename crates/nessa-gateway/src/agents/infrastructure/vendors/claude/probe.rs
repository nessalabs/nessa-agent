//! How Claude Code itself reports being signed in.
//!
//! Claude Code writes its sign-in in places Anthropic chose, not places Nessa
//! chose: a credentials file under `CLAUDE_CONFIG_DIR` and the login keychain
//! on macOS. That is
//! Claude's own knowledge, so it lives in one named place rather than spread
//! through the generic host adapter. `local.rs` orchestrates — it decides the
//! order sources are asked in and what an unanswered source means — and calls
//! in here for every fact that is true of Claude specifically. What makes a
//! file a sign-in lives in `credentials.rs`.
//!
//! Nothing here reads a secret. Every question is whether a credential exists.
use std::path::PathBuf;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;
use crate::agents::infrastructure::vendors::keychain::{self, KeychainItem};

/// Where Claude Code keeps its sign-in on macOS. Asked after, never read.
const KEYCHAIN_ITEM: KeychainItem = KeychainItem {
    service: "Claude Code-credentials",
    account: None,
};

/// What Claude Code names its credentials file inside its config directory.
const CREDENTIALS_FILE: &str = ".credentials.json";

pub(super) const CONFIG_FOLDER: &str = ".claude";

/// Where Claude Code would write its credentials file on this machine.
///
/// `CLAUDE_CONFIG_DIR` when it is set, because that is what Claude Code obeys;
/// otherwise `~/.claude`, its default. A host with neither leaves nowhere to
/// look, which the caller reports as a question it could not ask.
pub(in crate::agents) fn credentials_path() -> Option<PathBuf> {
    credentials::config_directory("CLAUDE_CONFIG_DIR", CONFIG_FOLDER)
        .map(|directory| directory.join(CREDENTIALS_FILE))
}

/// Whether the login keychain holds Claude Code's sign-in.
pub(in crate::agents) fn keychain_sign_in() -> Result<bool, ProbeFailure> {
    keychain::holds(KEYCHAIN_ITEM)
}

/// The keychain item's modified date, which changes when Claude Code writes a
/// new sign-in.
pub(in crate::agents) fn keychain_version() -> Option<String> {
    keychain::modified(KEYCHAIN_ITEM)
}

pub(in crate::agents) fn sign_in(files: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
    let keychain = keychain_sign_in();
    if keychain == Ok(true) {
        return keychain;
    }
    match files.filter(|files| super::auth_status::program(files).is_some()) {
        Some(files) => super::auth_status::signed_in(files),
        None => keychain,
    }
}
