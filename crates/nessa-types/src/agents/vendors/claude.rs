use crate::agents::launch::{BundledAdapter, LaunchFacts, TerminalProgram};
use crate::agents::{AccountKind, AgentCredentialKind, AgentDescriptor, Credential};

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
    credential: Credential::Kept {
        environment: &[
            ("ANTHROPIC_API_KEY", AgentCredentialKind::ApiKey),
            ("CLAUDE_CODE_OAUTH_TOKEN", AgentCredentialKind::OAuthToken),
        ],
    },
    mock_command: Some("mock-claude"),
    native_hooks: true,
    asks_before_every_tool: true,
    asks_before_every_command: true,
    terminal_sign_in: "claude auth login",
    catalog_provider: "anthropic",
    reports_usage_limits: true,
    offered_at_setup: true,
    launch: LaunchFacts {
        inherited_environment: &["CLAUDE_CONFIG_DIR"],
        ambient_credential: &[],
        bundled: Some(BundledAdapter {
            command: "node",
            entry: "claude-acp/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js",
            executable_variable: "CLAUDE_CODE_EXECUTABLE",
            default_model: "claude-sonnet-5",
        }),
        installed_arguments: &[],
        api_key: None,
        remembers_rules: true,
        lease_login_variables: &["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"],
        api_key_prefix: Some("sk-ant-api"),
        sandbox_egress: Some("anthropic"),
        terminal_program: Some(TerminalProgram {
            app: "claude-code",
            titles: &["claude", "claude code", "claude-code"],
            name: "claude code",
        }),
    },
    mark: "claude",
    figure: Some("clawd"),
    sign_in_art: "claude",
    key_hint: None,
    terminal_apps: &["claude", "claude-code"],
    composer_default_model: Some("claude-opus-5"),
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const CLAUDE: Self = Self::of(&DESCRIPTOR);
}
