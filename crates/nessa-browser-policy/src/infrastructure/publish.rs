//! Turn a policy file the host already read into a published gate.
//!
//! Decoding stays here. The gate only sees a [`BrowserPolicy`](crate::BrowserPolicy).

use std::io;

use nessa_browser_contracts::policy::PolicySnapshot;

use crate::application::{EnforcementGate, InstallFault};
use crate::infrastructure::decode_policy;

/// Publish `text` when it decodes and its revision may follow.
pub fn install_document(
    gate: &mut EnforcementGate,
    text: &str,
) -> Result<PolicySnapshot, InstallFault> {
    match decode_policy(text) {
        Ok(decoded) => gate.install(decoded.policy().clone()),
        Err(_) => gate.note_invalid(),
    }
}

/// Apply a file the host already read.
///
/// `NotFound` leaves the gate as it is. Any other read error is unreadable.
pub fn apply_file(
    gate: &mut EnforcementGate,
    read: io::Result<String>,
) -> Result<Option<PolicySnapshot>, InstallFault> {
    match read {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => gate.note_unreadable().map(|()| None),
        Ok(text) => install_document(gate, &text).map(Some),
    }
}
