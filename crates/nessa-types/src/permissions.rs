//! What a credential may be given, generated from
//! `protocol/product/names.json`. Do not edit.

/// What a person's own work asks for, one permission for each thing and what
/// is done to it. The gateway's policy decides who may hold each.
pub const WORK: [&str; 21] = [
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
    "workflows.change",
    "workflows.read",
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

/// What administering the gateway asks for.
pub const MANAGE: [&str; 23] = [
    "account.manage",
    "agents.manage",
    "cloud.manage",
    "cloudDevices.change",
    "cloudDevices.read",
    "compute.manage",
    "copies.change",
    "copies.read",
    "issues.manage",
    "machines.manage",
    "messages.manage",
    "organization.manage",
    "pages.publish",
    "pages.read",
    "pages.share",
    "plugins.manage",
    "sessions.manage",
    "sharing.manage",
    "simulators.manage",
    "terminals.manage",
    "usage.manage",
    "voice.manage",
    "window.manage",
];

/// What seeing whether the gateway and its agents are well asks for.
pub const GATEWAY_READER: [&str; 2] = ["machines.read", "agents.read"];

/// What an owner's phone is given, in the order it is issued: every permission
/// its owner holds.
pub const OWNER_PHONE: [&str; 52] = [
    "sessions.history",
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
    "workflows.change",
    "workflows.read",
    "agents.read",
    "artifacts.read",
    "docs.read",
    "machines.read",
    "plugins.read",
    "records.read",
    "voice.read",
    "account.manage",
    "agents.manage",
    "cloud.manage",
    "cloudDevices.change",
    "cloudDevices.read",
    "compute.manage",
    "copies.change",
    "copies.read",
    "issues.manage",
    "machines.manage",
    "messages.manage",
    "organization.manage",
    "pages.publish",
    "pages.read",
    "pages.share",
    "plugins.manage",
    "sessions.manage",
    "sharing.manage",
    "simulators.manage",
    "terminals.manage",
    "usage.manage",
    "voice.manage",
    "window.manage",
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

/// `others` and every permission of [`MANAGE`].
pub fn manage_and(others: &[&'static str]) -> Vec<&'static str> {
    others.iter().copied().chain(MANAGE).collect()
}

/// Every permission of [`WORK`], [`READ`] and [`MANAGE`].
pub fn owner() -> Vec<&'static str> {
    person_and(&MANAGE)
}
