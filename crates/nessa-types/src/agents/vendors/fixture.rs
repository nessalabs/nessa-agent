use crate::agents::launch::{BundledAdapter, LaunchFacts, TerminalProgram};
use crate::agents::{AccountKind, AgentCredentialKind, AgentDescriptor, Credential};

/// The fixture agent's facts: every name, variable and command differs from
/// every real agent's, and no real agent has its combination of capability
/// values (design/features/agents/agent-descriptors.md, AGENT-002). Its
/// program is the scripted ACP agent.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "quokka",
    display_name: "Quokka",
    provider_name: "quokka-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default, AccountKind::Folder],
    credential: Credential::Kept {
        environment: &[("QUOKKA_TOKEN", AgentCredentialKind::OAuthToken)],
    },
    mock_command: Some("mock-quokka"),
    native_hooks: false,
    asks_before_every_tool: true,
    asks_before_every_command: true,
    terminal_sign_in: "quokka sign-in",
    catalog_provider: "quokka-models",
    reports_usage_limits: false,
    offered_at_setup: true,
    launch: LaunchFacts {
        inherited_environment: &["QUOKKA_HOME"],
        ambient_credential: &["QUOKKA_KEY"],
        bundled: Some(BundledAdapter {
            command: "node",
            entry: "quokka-acp/scripted-agent.mjs",
            executable_variable: "QUOKKA_EXECUTABLE",
            default_model: "quokka-one",
        }),
        installed_arguments: &["serve-acp"],
        api_key: None,
        remembers_rules: false,
        lease_login_variables: &["QUOKKA_TOKEN"],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: Some(TerminalProgram {
            app: "quokka",
            titles: &["quokka", "quokka cli"],
            name: "quokka cli",
        }),
    },
    mark: "quokka",
    figure: None,
    sign_in_art: "quokka",
    key_hint: None,
    terminal_apps: &["quokka"],
    composer_default_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const FIXTURE: Self = Self::of(&DESCRIPTOR);
}
