use crate::agents::launch::{ApiKeyLaunch, LaunchFacts};
use crate::agents::{AccountKind, AgentDescriptor, Credential};

/// OpenCode's facts.
pub const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    name: "opencode",
    display_name: "OpenCode",
    provider_name: "opencode-acp",
    needs_sign_in: true,
    account_kinds: &[AccountKind::Default],
    credential: Credential::Kept { environment: &[] },
    mock_command: Some("mock-opencode"),
    native_hooks: false,
    asks_before_every_tool: false,
    asks_before_every_command: false,
    terminal_sign_in: "opencode auth login",
    catalog_provider: "opencode",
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
        installed_arguments: &["acp"],
        api_key: Some(ApiKeyLaunch {
            default_model: "opencode/minimax-m3",
            variable: "OPENCODE_API_KEY",
            context_tokens: 100_000,
            output_tokens: 4096,
            model_per_conversation: false,
            warm_up_at_start: true,
        }),
        remembers_rules: false,
        lease_login_variables: &["OPENCODE_API_KEY"],
        api_key_prefix: None,
        sandbox_egress: None,
        terminal_program: None,
    },
    mark: "opencode",
    figure: None,
    sign_in_art: "opencode",
    key_hint: Some(
        "OpenCode connects through Zen using your API key. Depending on the configured model, messages may be metered.",
    ),
    terminal_apps: &[],
    composer_default_model: None,
};

impl crate::agents::AgentId {
    /// This agent's handle.
    pub const OPENCODE: Self = Self::of(&DESCRIPTOR);
}
