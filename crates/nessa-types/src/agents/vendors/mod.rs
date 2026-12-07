use super::{AgentDescriptor, AgentId};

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

pub(super) const LIST: &[&AgentDescriptor] = &[
    &claude::DESCRIPTOR,
    &codex::DESCRIPTOR,
    &opencode::DESCRIPTOR,
    &kiro::DESCRIPTOR,
    #[cfg(feature = "fixture-agent")]
    &fixture::DESCRIPTOR,
];

/// How many agents there are; the wire's agent lists are at most this long.
#[cfg(not(feature = "fixture-agent"))]
pub const AGENT_COUNT: usize = 4;
/// How many agents there are; the wire's agent lists are at most this long.
#[cfg(feature = "fixture-agent")]
pub const AGENT_COUNT: usize = 5;

pub(super) const IDS: &[AgentId; AGENT_COUNT] = &[
    AgentId::CLAUDE,
    AgentId::CODEX,
    AgentId::OPENCODE,
    AgentId::KIRO,
    #[cfg(feature = "fixture-agent")]
    AgentId::FIXTURE,
];
