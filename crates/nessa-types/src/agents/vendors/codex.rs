use super::named;
use crate::agents::launch::{
    BundledAdapter, LaunchFacts, ShellVariable, ShellVariableRole, TerminalProgram,
};
use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// Codex's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: named("codex"),
    display_name: named("Codex"),
    provider_name: named("codex-acp"),
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default, AccountKind::Folder],
    credential: Credential::Native,
    mock_command: Some(named("mock-codex")),
    native_hooks: true,
    asks_before_every_tool: true,
    asks_before_every_command: false,
    terminal_sign_in: named("codex login"),
    catalog_provider: named("openai"),
    reports_usage_limits: true,
    offered_at_setup: true,
    launch: LaunchFacts {
        inherited_environment: &[named("CODEX_HOME")],
        ambient_credential: &[named("CODEX_API_KEY"), named("OPENAI_API_KEY")],
        bundled: Some(BundledAdapter {
            command: named("node"),
            entry: named("codex-acp/node_modules/@agentclientprotocol/codex-acp/dist/index.js"),
            executable_variable: named("CODEX_PATH"),
            default_model: named("gpt-5.6-terra"),
        }),
        installed_arguments: &[],
        api_key: None,
        remembers_rules: true,
        lease_login_variables: &[named("CODEX_API_KEY"), named("OPENAI_API_KEY")],
        api_key_prefix: None,
        sandbox_egress: Some(named("openai")),
        terminal_program: Some(TerminalProgram {
            app: named("codex"),
            titles: &[named("codex"), named("openai-codex")],
            name: named("codex"),
        }),
        account_home: Some(named("CODEX_HOME")),
        login_variables: &[named("CODEX_API_KEY"), named("OPENAI_API_KEY")],
        terminal_sign_out: Some(named("codex logout")),
        shell_environment: &[
            ShellVariable {
                name: named("OPENAI_BASE_URL"),
                role: ShellVariableRole::Selector,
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
                name: named("OPENAI_API_KEY"),
                role: ShellVariableRole::Credential,
            },
            ShellVariable {
                name: named("CODEX_API_KEY"),
                role: ShellVariableRole::Credential,
            },
        ],
    },
    mark: named("codex"),
    figure: Some(named("codex")),
    sign_in_art: named("codex"),
    key_hint: None,
    terminal_apps: &[named("codex"), named("openai-codex")],
    composer_default_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const CODEX: Self = Self::of(&DESCRIPTOR);
}
