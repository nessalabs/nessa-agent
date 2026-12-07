use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// OpenCode's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "opencode",
    display_name: "OpenCode",
    provider_name: "opencode-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Kept { environment: &[] },
    mock_command: Some("mock-opencode"),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: "opencode auth login",
    catalog_provider: "opencode",
    reports_usage_limits: false,
    offered_at_setup: false,
};
