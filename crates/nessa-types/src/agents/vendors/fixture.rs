use super::named;
use crate::agents::launch::{BundledAdapter, LaunchFacts, TerminalProgram};
use crate::agents::{AccountKind, AgentCredentialKind, AgentDescriptor, Credential};

/// The fixture agent's facts: every name, variable and command differs from
/// every real agent's, and no real agent has its combination of capability
/// values (design/features/agents/agent-descriptors.md, AGENT-002). Its
/// program is the scripted ACP agent.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: named("quokka"),
    display_name: named("Quokka"),
    provider_name: named("quokka-acp"),
    needs_sign_in: true,
    account_kinds: &[
        AccountKind::Default,
        AccountKind::Folder,
        AccountKind::ApiKey,
    ],
    credential: Credential::Kept {
        environment: &[
            (named("QUOKKA_TOKEN"), AgentCredentialKind::OAuthToken),
            (named("QUOKKA_API_KEY"), AgentCredentialKind::ApiKey),
        ],
    },
    mock_command: Some(named("mock-quokka")),
    native_hooks: false,
    asks_before_every_tool: true,
    asks_before_every_command: true,
    terminal_sign_in: named("quokka sign-in"),
    catalog_provider: named("quokka-models"),
    model_maker: named("Quokka"),
    reports_usage_limits: false,
    offered_at_setup: true,
    launch: LaunchFacts {
        inherited_environment: &[named("QUOKKA_HOME")],
        ambient_credential: &[named("QUOKKA_KEY")],
        bundled: Some(BundledAdapter {
            command: named("node"),
            entry: named("quokka-acp/scripted-agent.mjs"),
            executable_variable: named("QUOKKA_EXECUTABLE"),
            default_model: named("quokka-one"),
        }),
        installed_arguments: &[named("serve-acp")],
        api_key: None,
        remembers_rules: false,
        lease_login_variables: &[named("QUOKKA_TOKEN")],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: Some(TerminalProgram {
            app: named("quokka"),
            titles: &[named("quokka"), named("quokka cli")],
            name: named("quokka cli"),
        }),
        account_home: Some(named("QUOKKA_HOME")),
        login_variables: &[
            named("QUOKKA_TOKEN"),
            named("QUOKKA_API_KEY"),
            named("QUOKKA_KEY"),
        ],
        terminal_sign_out: Some(named("quokka sign-out")),
        shell_environment: &[],
    },
    mark: named("quokka"),
    figure: None,
    sign_in_art: named("quokka"),
    key_hint: None,
    terminal_apps: &[named("quokka")],
    composer_default_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const FIXTURE: Self = Self::of(&DESCRIPTOR);
}
