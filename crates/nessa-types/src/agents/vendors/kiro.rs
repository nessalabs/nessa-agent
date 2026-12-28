use super::named;
use crate::agents::launch::{ApiKeyLaunch, LaunchFacts};
use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// Kiro's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: named("kiro"),
    display_name: named("Kiro"),
    provider_name: named("kiro-acp"),
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Kept { environment: &[] },
    mock_command: Some(named("mock-kiro")),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: named("kiro-cli login"),
    catalog_provider: named("kiro"),
    model_maker: named("Kiro"),
    reports_usage_limits: false,
    offered_at_setup: false,
    launch: LaunchFacts {
        inherited_environment: &[
            named("XDG_CONFIG_HOME"),
            named("XDG_DATA_HOME"),
            named("XDG_CACHE_HOME"),
            named("XDG_STATE_HOME"),
        ],
        ambient_credential: &[],
        bundled: None,
        installed_arguments: &[named("acp"), named("--agent-engine"), named("v2")],
        api_key: Some(ApiKeyLaunch {
            default_model: named("kiro_default"),
            variable: named("KIRO_API_KEY"),
            context_tokens: 120_000,
            output_tokens: 8192,
            model_per_conversation: true,
            warm_up_at_start: false,
            own_sign_in: true,
        }),
        remembers_rules: false,
        lease_login_variables: &[named("KIRO_API_KEY")],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: None,
        account_home: None,
        login_variables: &[named("KIRO_API_KEY")],
        terminal_sign_out: None,
        shell_environment: &[],
    },
    mark: named("kiro"),
    figure: None,
    sign_in_art: named("kiro"),
    key_hint: Some(named(
        "Kiro teams and pro accounts can sign in with an API key instead.",
    )),
    terminal_apps: &[],
    composer_default_model: None,
    former_default_models: &[],
    usual_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const KIRO: Self = Self::of(&DESCRIPTOR);
}
