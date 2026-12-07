use crate::agents::{AccountKind, AgentDescriptor};

/// Kiro's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "kiro",
    display_name: "Kiro",
    provider_name: "kiro-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    mock_command: Some("mock-kiro"),
};
