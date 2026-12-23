//! What a credential may be given, generated from
//! `protocol/product/names.json`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; 18] = [
    "agents.change",
    "artifacts.change",
    "docs.change",
    "issues.change",
    "issues.read",
    "organization.change",
    "organization.read",
    "plugins.change",
    "projects.change",
    "projects.read",
    "records.change",
    "sessions.change",
    "sessions.read",
    "sharing.change",
    "sharing.read",
    "voice.change",
    "window.change",
    "window.read",
];

/// `others` and every permission of [`WORK`].
pub fn work_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).collect()
}
