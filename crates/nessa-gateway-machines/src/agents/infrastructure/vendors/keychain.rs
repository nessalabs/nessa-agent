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

#[derive(Clone, Copy)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(in crate::agents) struct KeychainItem {
    pub(in crate::agents) service: &'static str,
    pub(in crate::agents) account: Option<&'static str>,
}

#[cfg(target_os = "macos")]
const ITEM_NOT_FOUND: i32 = 44;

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

#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn holds(_item: KeychainItem) -> Result<bool, ProbeFailure> {
    Ok(false)
}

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

#[cfg(not(target_os = "macos"))]
pub(in crate::agents) fn modified(_item: KeychainItem) -> Option<String> {
    None
}

#[cfg(any(test, target_os = "macos"))]
pub(in crate::agents) fn modified_attribute(attributes: &str) -> Option<String> {
    attributes
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("\"mdat\""))
        .map(str::to_owned)
}
