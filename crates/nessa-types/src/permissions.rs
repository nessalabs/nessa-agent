//! What a credential may be given, generated from
//! `protocol/product/names.json`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; 19] = [
    "agents.change",
    "artifacts.change",
    "docs.change",
    "issues.change",
    "issues.read",
    "organization.change",
    "organization.read",
    "organization.visit",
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

/// What reading the gateway and what it keeps asks for.
pub const READ: [&str; 8] = [
    "agents.read",
    "artifacts.read",
    "docs.read",
    "machines.read",
    "plugins.read",
    "records.read",
    "sessions.history",
    "voice.read",
];

/// Every permission a credential may hold.
pub const KNOWN: [&str; 30] = [
    "agents.change",
    "agents.read",
    "app.identity",
    "artifacts.change",
    "artifacts.read",
    "credential.manage",
    "docs.change",
    "docs.read",
    "environment.serve",
    "issues.change",
    "issues.read",
    "machines.read",
    "organization.change",
    "organization.read",
    "organization.visit",
    "plugins.change",
    "plugins.read",
    "projects.change",
    "projects.read",
    "records.change",
    "records.read",
    "sessions.change",
    "sessions.history",
    "sessions.read",
    "sharing.change",
    "sharing.read",
    "voice.change",
    "voice.read",
    "window.change",
    "window.read",
];

/// What an owner's phone is given, in the order it is issued: what the methods
/// its app may call ask for, and nothing else.
pub const OWNER_PHONE: [&str; 10] = [
    "sessions.history",
    "agents.read",
    "artifacts.change",
    "artifacts.read",
    "issues.change",
    "issues.read",
    "machines.read",
    "projects.read",
    "sessions.change",
    "sessions.read",
];

/// What a paired device or gateway that reads is given, in the order it is
/// issued. A share decides which conversations it reads.
pub const PAIRED_READER: [&str; 2] = ["sessions.history", "artifacts.read"];

/// `others` and every permission of [`WORK`].
pub fn work_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).collect()
}

/// `others` and every permission of [`WORK`] and [`READ`].
pub fn person_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(WORK).chain(READ).collect()
}
