//! Whether a vendor's sign-in sits in the macOS login keychain.
//!
//! Several agents keep their sign-in as one generic password item, each under a
//! service and account name its vendor chose. Asking whether such an item is
//! there is the same question whichever agent asks it, so it is answered once,
//! here, and each agent names only its own item.
//!
//! Nothing here reads a secret. `find-generic-password` without `-w` prints the
//! item's attributes and never its data, so the server never handles the token
//! and the keychain never prompts to release one.
// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]

#[cfg(target_os = "macos")]
use std::io::ErrorKind;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
#[cfg(target_os = "macos")]
use std::time::Duration;

use crate::agents::application::ProbeFailure;
#[cfg(target_os = "macos")]
use crate::agents::infrastructure::credentials;

/// One vendor's keychain item, named by the vendor.
#[derive(Clone, Copy)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(in crate::agents) struct KeychainItem {
    /// The item's service name.
    pub(in crate::agents) service: &'static str,
    /// The item's account name, for a vendor that sets one.
    pub(in crate::agents) account: Option<&'static str>,
}

/// `errSecItemNotFound`: the keychain looked and there is no such item. This is
/// the tool answering no, not the tool failing.
#[cfg(target_os = "macos")]
const ITEM_NOT_FOUND: i32 = 44;

/// How long the keychain tool gets before the probe stops waiting for it.
///
/// A healthy keychain answers an attribute lookup in single-digit milliseconds,
/// so three seconds is not a budget any real answer needs. A locked keychain
/// does not fail quickly: `security` can sit on a GUI unlock prompt nobody is
/// looking at, and an onboarding request must not sit there with it.
#[cfg(target_os = "macos")]
const DEADLINE: Duration = Duration::from_secs(3);

#[cfg(target_os = "macos")]
fn lookup(item: KeychainItem, output: Stdio) -> std::io::Result<std::process::Child> {
    let mut command = Command::new("/usr/bin/security");
    command.args(["find-generic-password", "-s", item.service]);
    if let Some(account) = item.account {
        command.args(["-a", account]);
    }
    command
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(Stdio::null())
        .spawn()
}

/// Whether the login keychain holds `item`.
///
/// Only the exit status is read. A locked keychain, a missing tool, or a tool
/// that never answers within [`DEADLINE`] is reported as a failure rather than
/// as an absent sign-in, so that the caller can tell the two apart.
#[cfg(target_os = "macos")]
pub(in crate::agents) fn holds(item: KeychainItem) -> Result<bool, ProbeFailure> {
    let mut child = match lookup(item, Stdio::null()) {
        Ok(child) => child,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(ProbeFailure::NothingToAsk)
        }
        Err(_) => return Err(ProbeFailure::Unanswered),
    };
    match credentials::wait_or_kill(&mut child, DEADLINE) {
        Some(status) if status.success() => Ok(true),
        Some(status) if status.code() == Some(ITEM_NOT_FOUND) => Ok(false),
        Some(_) | None => Err(ProbeFailure::Unanswered),
    }
}

/// A host with no keychain has no keychain item, which is a real no rather
/// than a failure to look.
#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn holds(_item: KeychainItem) -> Result<bool, ProbeFailure> {
    Ok(false)
}

/// The item's modified date, which changes when the vendor writes a new
/// sign-in. Read from the item's attributes, never its data.
#[cfg(target_os = "macos")]
pub(in crate::agents) fn modified(item: KeychainItem) -> Option<String> {
    use std::io::Read;
    let mut child = lookup(item, Stdio::piped()).ok()?;
    let status = credentials::wait_or_kill(&mut child, DEADLINE)?;
    if !status.success() {
        return None;
    }
    let mut attributes = String::new();
    child.stdout.take()?.read_to_string(&mut attributes).ok()?;
    modified_attribute(&attributes)
}

/// No keychain, so no keychain item to date.
#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn modified(_item: KeychainItem) -> Option<String> {
    None
}

/// The `mdat` line of `security find-generic-password` attribute output.
#[cfg(any(test, target_os = "macos"))]
pub(in crate::agents) fn modified_attribute(attributes: &str) -> Option<String> {
    attributes
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("\"mdat\""))
        .map(str::to_owned)
}
