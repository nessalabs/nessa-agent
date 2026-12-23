use super::named;
use crate::agents::launch::{
    BundledAdapter, LaunchFacts, ShellVariable, ShellVariableRole, TerminalProgram,
};
use crate::agents::{AccountKind, AgentCredentialKind, AgentDescriptor, Credential};

/// The settings of a person's own Claude settings file that a launch passes
/// on: the provider's model mapping and credential helpers. Every other key
/// stays behind.
pub const FORWARDED_SETTINGS: [&str; 5] = [
    "modelOverrides",
    "awsAuthRefresh",
    "awsCredentialExport",
    "gcpAuthRefresh",
    "apiKeyHelper",
];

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
    model_maker: named("Anthropic"),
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
        shell_environment: &[
            ShellVariable {
                name: named("CLAUDE_CODE_USE_BEDROCK"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("CLAUDE_CODE_USE_VERTEX"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("AWS_PROFILE"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("AWS_REGION"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("ANTHROPIC_BASE_URL"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("ANTHROPIC_BEDROCK_BASE_URL"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("ANTHROPIC_VERTEX_BASE_URL"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("ANTHROPIC_VERTEX_PROJECT_ID"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("CLOUD_ML_REGION"),
                role: ShellVariableRole::Selector,
            },
            ShellVariable {
                name: named("AWS_CONFIG_FILE"),
                role: ShellVariableRole::ProviderFile,
            },
            ShellVariable {
                name: named("AWS_SHARED_CREDENTIALS_FILE"),
                role: ShellVariableRole::ProviderFile,
            },
            ShellVariable {
                name: named("HTTPS_PROXY"),
                role: ShellVariableRole::Plumbing,
            },
            ShellVariable {
                name: named("NO_PROXY"),
                role: ShellVariableRole::Plumbing,
            },
            ShellVariable {
                name: named("NODE_EXTRA_CA_CERTS"),
                role: ShellVariableRole::Plumbing,
            },
            ShellVariable {
                name: named("AWS_ACCESS_KEY_ID"),
                role: ShellVariableRole::Credential,
            },
            ShellVariable {
                name: named("AWS_SECRET_ACCESS_KEY"),
                role: ShellVariableRole::Credential,
            },
            ShellVariable {
                name: named("AWS_SESSION_TOKEN"),
                role: ShellVariableRole::Credential,
            },
            ShellVariable {
                name: named("AWS_BEARER_TOKEN_BEDROCK"),
                role: ShellVariableRole::Credential,
            },
        ],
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
