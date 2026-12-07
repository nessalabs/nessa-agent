use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// Codex's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "codex",
    display_name: "Codex",
    provider_name: "codex-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default, AccountKind::Folder],
    credential: Credential::Native,
    mock_command: Some("mock-codex"),
    native_hooks: true,
    asks_before_every_tool: true,
    asks_before_every_command: false,
    terminal_sign_in: "codex login",
    catalog_provider: "openai",
    reports_usage_limits: true,
    offered_at_setup: true,
};
