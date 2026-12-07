use crate::agents::launch::{BundledAdapter, LaunchFacts, TerminalProgram};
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
    launch: LaunchFacts {
        inherited_environment: &["CODEX_HOME"],
        ambient_credential: &["CODEX_API_KEY", "OPENAI_API_KEY"],
        bundled: Some(BundledAdapter {
            command: "node",
            entry: "codex-acp/node_modules/@agentclientprotocol/codex-acp/dist/index.js",
            executable_variable: "CODEX_PATH",
            default_model: "gpt-5.6-terra",
        }),
        installed_arguments: &[],
        api_key: None,
        remembers_rules: true,
        lease_login_variables: &["CODEX_API_KEY", "OPENAI_API_KEY"],
        api_key_prefix: None,
        sandbox_egress: Some("openai"),
        terminal_program: Some(TerminalProgram {
            app: "codex",
            titles: &["codex", "openai-codex"],
            name: "codex",
        }),
    },
    mark: "codex",
    figure: Some("codex"),
    sign_in_art: "codex",
    key_hint: None,
    terminal_apps: &["codex", "openai-codex"],
    composer_default_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const CODEX: Self = Self::of(&DESCRIPTOR);
}
