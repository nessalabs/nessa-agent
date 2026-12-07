use crate::agents::launch::{ApiKeyLaunch, LaunchFacts};
use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// Kiro's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "kiro",
    display_name: "Kiro",
    provider_name: "kiro-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Kept { environment: &[] },
    mock_command: Some("mock-kiro"),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: "kiro-cli login",
    catalog_provider: "kiro",
    reports_usage_limits: false,
    offered_at_setup: false,
    launch: LaunchFacts {
        inherited_environment: &[
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
        ],
        ambient_credential: &[],
        bundled: None,
        installed_arguments: &["acp", "--agent-engine", "v2"],
        api_key: Some(ApiKeyLaunch {
            default_model: "kiro_default",
            variable: "KIRO_API_KEY",
            context_tokens: 120_000,
            output_tokens: 8192,
            model_per_conversation: true,
            warm_up_at_start: false,
        }),
        remembers_rules: false,
        lease_login_variables: &["KIRO_API_KEY"],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: None,
    },
    mark: "kiro",
    figure: None,
    sign_in_art: "kiro",
    key_hint: Some("Kiro signs in with an API key from your Kiro account."),
    terminal_apps: &[],
    composer_default_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const KIRO: Self = Self::of(&DESCRIPTOR);
}
