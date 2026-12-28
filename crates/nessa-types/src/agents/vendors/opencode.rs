use super::named;
use crate::agents::launch::{ApiKeyLaunch, LaunchFacts};
use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// OpenCode's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: named("opencode"),
    display_name: named("OpenCode"),
    provider_name: named("opencode-acp"),
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Kept { environment: &[] },
    mock_command: Some(named("mock-opencode")),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: named("opencode auth login"),
    catalog_provider: named("opencode"),
    model_maker: named("OpenCode"),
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
        installed_arguments: &[named("acp")],
        api_key: Some(ApiKeyLaunch {
            default_model: named("opencode/minimax-m3"),
            variable: named("OPENCODE_API_KEY"),
            context_tokens: 100_000,
            output_tokens: 4096,
            model_per_conversation: false,
            warm_up_at_start: true,
            own_sign_in: false,
        }),
        remembers_rules: false,
        lease_login_variables: &[named("OPENCODE_API_KEY")],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: None,
        account_home: None,
        login_variables: &[named("OPENCODE_API_KEY")],
        terminal_sign_out: None,
        shell_environment: &[],
    },
    mark: named("opencode"),
    figure: None,
    sign_in_art: named("opencode"),
    key_hint: Some(
        named("OpenCode connects through Zen using your API key. Depending on the configured model, messages may be metered."),
    ),
    terminal_apps: &[],
    composer_default_model: None,
    former_default_models: &[],
    usual_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const OPENCODE: Self = Self::of(&DESCRIPTOR);
}
