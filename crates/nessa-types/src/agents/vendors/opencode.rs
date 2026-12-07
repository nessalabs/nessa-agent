use crate::agents::{AccountKind, AgentDescriptor};

/// OpenCode's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "opencode",
    display_name: "OpenCode",
    provider_name: "opencode-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    mock_command: Some("mock-opencode"),
};
