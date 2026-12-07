use crate::agents::{AccountKind, AgentDescriptor};

/// Claude's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "claude",
    display_name: "Claude",
    provider_name: "claude-acp",
    needs_sign_in: true,
    account_kinds: &[
        AccountKind::Default,
        AccountKind::Folder,
        AccountKind::ApiKey,
    ],
    mock_command: Some("mock-claude"),
};
