use super::{AgentDescriptor, AgentId};

/// Antigravity, through `agy acp`.
pub mod antigravity;
/// Claude, through `claude-agent-acp`.
pub mod claude;
/// Codex, through `codex-acp`.
pub mod codex;
/// A test-only agent, through the scripted ACP agent.
#[cfg(feature = "fixture-agent")]
pub mod fixture;
/// Kiro, through `kiro-cli acp`.
pub mod kiro;
/// OpenCode, through `opencode acp`.
pub mod opencode;
/// The rename build's map.
pub mod renames;

pub(super) const LIST: &[&AgentDescriptor] = &[
    &claude::DESCRIPTOR,
    &codex::DESCRIPTOR,
    &opencode::DESCRIPTOR,
    &kiro::DESCRIPTOR,
    &antigravity::DESCRIPTOR,
    #[cfg(feature = "fixture-agent")]
    &fixture::DESCRIPTOR,
];

/// The facts of the driver this build compiles for `agent`, whether or not a
/// catalog snapshot lists it.
pub fn compiled(agent: AgentId) -> Option<&'static AgentDescriptor> {
    LIST.iter()
        .copied()
        .find(|descriptor| descriptor.name == agent.name())
}

/// Every driver this build compiles, in listing order.
pub fn descriptors() -> impl Iterator<Item = &'static AgentDescriptor> {
    LIST.iter().copied()
}

/// Every agent this build compiles a driver for, in listing order.
pub fn ids() -> impl Iterator<Item = AgentId> {
    LIST.iter().map(|descriptor| AgentId::of(descriptor))
}

/// The compiled agent whose driver records its sessions under `provider`.
pub fn of_session_provider(provider: &str) -> Option<AgentId> {
    LIST.iter()
        .find(|descriptor| descriptor.provider_name == provider)
        .map(|descriptor| AgentId::of(descriptor))
}

const fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut at = 0;
    while at < left.len() {
        if left[at] != right[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// A descriptor string as this build names it: itself, or under
/// `agent-rename-check` its entry in [`renames::RENAMES`]. A string missing
/// from the map does not compile there.
pub const fn named(text: &'static str) -> &'static str {
    if !RENAMED {
        return text;
    }
    let mut at = 0;
    while at < renames::RENAMES.len() {
        if same(renames::RENAMES[at].0, text) {
            return renames::RENAMES[at].1;
        }
        at += 1;
    }
    panic!("a descriptor string is missing from the rename map")
}

/// Whether this is the rename build (AGENT-007).
pub const RENAMED: bool = cfg!(feature = "agent-rename-check");

/// `text` with every renamed descriptor string given back its own name, so a
/// capture from the rename build compares with today's. Unchanged otherwise.
pub fn named_back(text: &str) -> String {
    if !RENAMED {
        return text.to_owned();
    }
    let mut pairs: Vec<&(&str, &str)> = renames::RENAMES.iter().collect();
    pairs.sort_by_key(|(_, renamed)| std::cmp::Reverse(renamed.len()));
    let mut out = text.to_owned();
    for (original, renamed) in pairs {
        out = out.replace(renamed, original);
    }
    out
}
