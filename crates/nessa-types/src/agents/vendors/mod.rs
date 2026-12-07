use super::AgentDescriptor;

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
