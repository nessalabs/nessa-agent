use std::collections::BTreeMap;

use nessa_types::agents::AgentId;

use super::SessionSettings;
use crate::spec::{
    literal, placeholder, plain, proxy_environment, value, AgentLaunchSpec, EgressProvider,
    LaunchAgent, LaunchPart, NativeHome, Placeholder, HELPER_TTL_MS, TOKEN_HELPER_VARIABLE,
};

pub const FORWARDED_SETTINGS: [&str; 5] = [
    "modelOverrides",
    "awsAuthRefresh",
    "awsCredentialExport",
    "gcpAuthRefresh",
    "apiKeyHelper",
];

static ADAPTER: std::sync::LazyLock<super::ShippedAdapter> = std::sync::LazyLock::new(|| {
    super::ShippedAdapter::from_harness(include_str!(
        "../../../nessa-sdk/harnesses/claude-acp/package.json"
    ))
});

pub fn adapter() -> &'static super::ShippedAdapter {
    &ADAPTER
}

pub fn version() -> &'static str {
    &ADAPTER.version
}

pub(crate) fn spec() -> AgentLaunchSpec {
    let native_home = NativeHome {
        variable: "CLAUDE_CONFIG_DIR".to_owned(),
        path: "/var/lib/nessa/agents/claude".to_owned(),
    };
    let mut runtime_environment = proxy_environment();
    runtime_environment.extend([
        (
            "CLAUDE_CODE_API_KEY_HELPER_TTL_MS".to_owned(),
            plain(&HELPER_TTL_MS.to_string()),
        ),
        ("DISABLE_TELEMETRY".to_owned(), plain("1")),
        ("DISABLE_ERROR_REPORTING".to_owned(), plain("1")),
        (
            TOKEN_HELPER_VARIABLE.to_owned(),
            placeholder(Placeholder::TokenHelper),
        ),
    ]);
    AgentLaunchSpec {
        agent: LaunchAgent::listed(&KIND),
        version: version().to_owned(),
        executable: "/opt/nessa/agents/claude/claude-agent-acp".to_owned(),
        arguments: Vec::new(),
        provider: EgressProvider::Anthropic,
        identity_environment: BTreeMap::from([
            (
                "ANTHROPIC_BASE_URL".to_owned(),
                value(vec![
                    LaunchPart::Placeholder(Placeholder::ModelBaseUrl),
                    literal("/anthropic"),
                ]),
            ),
            (native_home.variable.clone(), plain(&native_home.path)),
        ]),
        runtime_environment,
        removed_credentials: [
            "ANTHROPIC_API_KEY",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "ANTHROPIC_AUTH_TOKEN",
        ]
        .map(str::to_owned)
        .to_vec(),
        session: SessionSettings::Claude {
            api_key_helper: plain(&format!("\"${TOKEN_HELPER_VARIABLE}\" anthropic")),
        },
        native_home,
        copy_out: vec!["projects/**/*.jsonl".to_owned()],
        fingerprint: String::new(),
    }
}

pub(crate) const KIND: super::SandboxKind = super::SandboxKind {
    agent: AgentId::CLAUDE,
    provider: EgressProvider::Anthropic,
    spec,
};
