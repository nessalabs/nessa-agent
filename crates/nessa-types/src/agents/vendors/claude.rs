use super::named;
use crate::agents::launch::{BundledAdapter, LaunchFacts, TerminalProgram};
use crate::agents::{AccountKind, AgentCredentialKind, AgentDescriptor, Credential};

/// Claude's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: named("claude"),
    display_name: named("Claude"),
    provider_name: named("claude-acp"),
    needs_sign_in: true,
    account_kinds: &[
        AccountKind::Default,
        AccountKind::Folder,
        AccountKind::ApiKey,
    ],
    credential: Credential::Kept {
        environment: &[
            (named("ANTHROPIC_API_KEY"), AgentCredentialKind::ApiKey),
            (
                named("CLAUDE_CODE_OAUTH_TOKEN"),
                AgentCredentialKind::OAuthToken,
            ),
        ],
    },
    mock_command: Some(named("mock-claude")),
    native_hooks: true,
    asks_before_every_tool: true,
    asks_before_every_command: true,
    terminal_sign_in: named("claude auth login"),
    catalog_provider: named("anthropic"),
    reports_usage_limits: true,
    offered_at_setup: true,
    launch: LaunchFacts {
        inherited_environment: &[named("CLAUDE_CONFIG_DIR")],
        ambient_credential: &[],
        bundled: Some(BundledAdapter {
            command: named("node"),
            entry: named(
                "claude-acp/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js",
            ),
            executable_variable: named("CLAUDE_CODE_EXECUTABLE"),
            default_model: named("claude-sonnet-5"),
        }),
        installed_arguments: &[],
        api_key: None,
        remembers_rules: true,
        lease_login_variables: &[named("CLAUDE_CODE_OAUTH_TOKEN"), named("ANTHROPIC_API_KEY")],
        api_key_prefix: Some(named("sk-ant-api")),
        sandbox_egress: Some(named("anthropic")),
        terminal_program: Some(TerminalProgram {
            app: named("claude-code"),
            titles: &[named("claude"), named("claude code"), named("claude-code")],
            name: named("claude code"),
        }),
        account_home: Some(named("CLAUDE_CONFIG_DIR")),
        login_variables: &[
            named("ANTHROPIC_API_KEY"),
            named("ANTHROPIC_AUTH_TOKEN"),
            named("CLAUDE_CODE_OAUTH_TOKEN"),
        ],
        terminal_sign_out: Some(named("claude auth logout")),
    },
    mark: named("claude"),
    figure: Some(named("clawd")),
    sign_in_art: named("claude"),
    key_hint: None,
    terminal_apps: &[named("claude"), named("claude-code")],
    composer_default_model: Some(named("claude-opus-5")),
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const CLAUDE: Self = Self::of(&DESCRIPTOR);
}
