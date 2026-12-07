use super::{AgentDescriptor, AgentId};

/// Claude, through `claude-agent-acp`.
pub mod claude;
/// Codex, through `codex-acp`.
pub mod codex;
/// Kiro, through `kiro-cli acp`.
pub mod kiro;
/// OpenCode, through `opencode acp`.
pub mod opencode;

pub(super) const LIST: &[&AgentDescriptor] = &[
    &claude::DESCRIPTOR,
    &codex::DESCRIPTOR,
    &opencode::DESCRIPTOR,
    &kiro::DESCRIPTOR,
];

/// How many agents there are; the wire's agent lists are at most this long.
pub const AGENT_COUNT: usize = 4;

pub(super) const IDS: &[AgentId; AGENT_COUNT] = &[
    AgentId::CLAUDE,
    AgentId::CODEX,
    AgentId::OPENCODE,
    AgentId::KIRO,
];
