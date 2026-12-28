use std::path::PathBuf;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;
use crate::agents::infrastructure::vendors::keychain::{self, KeychainItem};

const KEYCHAIN_ITEM: KeychainItem = KeychainItem {
    service: "Claude Code-credentials",
    account: None,
};

const CREDENTIALS_FILE: &str = ".credentials.json";

pub(super) const CONFIG_FOLDER: &str = ".claude";

pub(in crate::agents) fn credentials_path() -> Option<PathBuf> {
    credentials::config_directory("CLAUDE_CONFIG_DIR", CONFIG_FOLDER)
        .map(|directory| directory.join(CREDENTIALS_FILE))
}

pub(in crate::agents) fn keychain_sign_in() -> Result<bool, ProbeFailure> {
    keychain::holds(KEYCHAIN_ITEM)
}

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
