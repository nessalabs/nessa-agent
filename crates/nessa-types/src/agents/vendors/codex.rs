use crate::agents::{AccountKind, AgentDescriptor};

/// Codex's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "codex",
    display_name: "Codex",
    provider_name: "codex-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default, AccountKind::Folder],
    mock_command: Some("mock-codex"),
};
