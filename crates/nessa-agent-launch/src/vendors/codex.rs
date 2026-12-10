use std::collections::BTreeMap;

use nessa_types::agents::AgentId;

use super::{SessionSettings, CODEX_DELIVERY};
use crate::spec::{
    literal, placeholder, plain, proxy_environment, value, AgentLaunchSpec, EgressProvider,
    LaunchAgent, LaunchPart, NativeHome, Placeholder, HELPER_TTL_MS,
};

pub static VERSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    super::harness_version(include_str!(
        "../../../nessa-sdk/harnesses/codex-acp/package.json"
    ))
});

pub(crate) fn spec() -> AgentLaunchSpec {
    let native_home = NativeHome {
        variable: "CODEX_HOME".to_owned(),
        path: "/var/lib/nessa/agents/codex".to_owned(),
    };
    let base_url = value(vec![
        LaunchPart::Placeholder(Placeholder::ModelBaseUrl),
        literal("/openai/v1"),
    ]);
    let auth_command = placeholder(Placeholder::TokenHelper);
    AgentLaunchSpec {
        agent: LaunchAgent::listed(&KIND),
        version: VERSION.to_owned(),
        executable: "/opt/nessa/agents/codex/codex-acp".to_owned(),
        arguments: Vec::new(),
        provider: EgressProvider::Openai,
        identity_environment: BTreeMap::from([(
            native_home.variable.clone(),
            plain(&native_home.path),
        )]),
        runtime_environment: proxy_environment(),
        removed_credentials: ["OPENAI_API_KEY", "CODEX_API_KEY"]
            .map(str::to_owned)
            .to_vec(),
        session: SessionSettings::Codex {
            codex_delivery: CODEX_DELIVERY,
            base_url,
            auth_command,
            auth_args: vec!["openai".to_owned()],
            refresh_interval_ms: HELPER_TTL_MS,
        },
        native_home,
        copy_out: vec!["sessions/**/*.jsonl".to_owned()],
        fingerprint: String::new(),
    }
}

pub(crate) const KIND: super::SandboxKind = super::SandboxKind {
    agent: AgentId::CODEX,
    provider: EgressProvider::Openai,
    spec,
};
