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

/// How many agents there are; the wire's agent lists are at most this long.
#[cfg(not(feature = "fixture-agent"))]
pub const AGENT_COUNT: usize = 5;
/// How many agents there are; the wire's agent lists are at most this long.
#[cfg(feature = "fixture-agent")]
pub const AGENT_COUNT: usize = 6;

pub(super) const IDS: &[AgentId; AGENT_COUNT] = &[
    AgentId::CLAUDE,
    AgentId::CODEX,
    AgentId::OPENCODE,
    AgentId::KIRO,
    AgentId::ANTIGRAVITY,
    #[cfg(feature = "fixture-agent")]
    AgentId::FIXTURE,
];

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
