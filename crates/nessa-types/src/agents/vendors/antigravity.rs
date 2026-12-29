use super::named;
use crate::agents::launch::LaunchFacts;
use crate::agents::{AccountKind, AgentDescriptor, Credential, UsualModel};

/// Antigravity's facts: Google's coding agent, driven through `agy acp`. It
/// signs in with the person's Google login, which `agy` keeps itself
/// (design/features/agents/antigravity.md, AGENT-020).
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: named("antigravity"),
    display_name: named("Antigravity"),
    provider_name: named("antigravity-acp"),
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Native,
    mock_command: Some(named("mock-agy")),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: named("agy acp --login"),
    catalog_provider: named("gemini"),
    model_maker: named("Antigravity"),
    reports_usage_limits: true,
    offered_at_setup: true,
    launch: LaunchFacts {
        inherited_environment: &[],
        ambient_credential: &[],
        bundled: None,
        installed_arguments: &[named("acp")],
        api_key: None,
        remembers_rules: false,
        lease_login_variables: &[],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: None,
        account_home: None,
        login_variables: &[],
        terminal_sign_out: None,
        shell_environment: &[],
    },
    mark: named("antigravity"),
    figure: None,
    sign_in_art: named("antigravity"),
    key_hint: None,
    terminal_apps: &[named("agy")],
    composer_default_model: None,
    former_default_models: &[],
    usual_model: Some(UsualModel {
        model: named("gemini-4-neon"),
        plans: true,
    }),
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const ANTIGRAVITY: Self = Self::of(&DESCRIPTOR);
}
