use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// Kiro's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "kiro",
    display_name: "Kiro",
    provider_name: "kiro-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Kept { environment: &[] },
    mock_command: Some("mock-kiro"),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: "kiro-cli login",
    catalog_provider: "kiro",
    reports_usage_limits: false,
    offered_at_setup: false,
};
