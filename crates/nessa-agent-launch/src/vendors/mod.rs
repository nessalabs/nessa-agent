use nessa_types::agents::AgentId;

use serde::{Deserialize, Serialize};

use crate::spec::{
    fixed_text, resolve, toml_string, AgentLaunchSpec, EgressProvider, LaunchValue, Placeholder,
};

pub mod claude;
pub mod codex;

pub(crate) struct SandboxKind {
    pub(crate) agent: AgentId,
    pub(crate) provider: EgressProvider,
    pub(crate) spec: fn() -> AgentLaunchSpec,
}

pub(crate) const SANDBOX_KINDS: &[SandboxKind] = &[claude::KIND, codex::KIND];

pub(crate) fn sandbox_kind(agent: AgentId) -> Option<&'static SandboxKind> {
    SANDBOX_KINDS.iter().find(|kind| kind.agent == agent)
}

pub fn adapter_versions() -> [(AgentId, &'static str); 2] {
    [
        (claude::KIND.agent, claude::version()),
        (codex::KIND.agent, codex::version()),
    ]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CodexDelivery {
    ConfigFile,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "agent", rename_all = "camelCase")]
pub enum SessionSettings {
    #[serde(rename_all = "camelCase")]
    Claude { api_key_helper: LaunchValue },
    #[serde(rename_all = "camelCase")]
    Codex {
        codex_delivery: CodexDelivery,
        base_url: LaunchValue,
        auth_command: LaunchValue,
        auth_args: Vec<String>,
        refresh_interval_ms: u64,
    },
}

impl SessionSettings {
    pub fn credential_helper(&self) -> Option<String> {
        match self {
            Self::Claude { api_key_helper } => fixed_text(api_key_helper),
            Self::Codex { .. } => None,
        }
    }
}

pub const CODEX_DELIVERY: CodexDelivery = CodexDelivery::ConfigFile;
const CODEX_CONFIG_FILE: &str = "config.toml";
const PROVIDER_ID: &str = "nessa";

pub fn config_file(
    spec: &AgentLaunchSpec,
    at: &dyn Fn(Placeholder) -> String,
) -> Option<(&'static str, String)> {
    let SessionSettings::Codex {
        codex_delivery: CodexDelivery::ConfigFile,
        base_url,
        auth_command,
        auth_args,
        refresh_interval_ms,
    } = &spec.session
    else {
        return None;
    };
    let args: Vec<String> = auth_args.iter().map(|arg| toml_string(arg)).collect();
    Some((CODEX_CONFIG_FILE, format!(
        "model_provider = {provider}\nweb_search = \"disabled\"\n\n[model_providers.{PROVIDER_ID}]\nname = {provider}\nbase_url = {base_url}\nwire_api = \"responses\"\nrequires_openai_auth = false\n\n[model_providers.{PROVIDER_ID}.auth]\ncommand = {command}\nargs = [{args}]\nrefresh_interval_ms = {refresh_interval_ms}\n",
        provider = toml_string(PROVIDER_ID),
        base_url = toml_string(&resolve(base_url, at)),
        command = toml_string(&resolve(auth_command, at)),
        args = args.join(", "),
    )))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShippedAdapter {
    pub package: String,
    pub version: String,
}

impl ShippedAdapter {
    pub(crate) fn from_harness(package: &str) -> Self {
        let package: serde_json::Value =
            serde_json::from_str(package).expect("a harness package is JSON");
        let dependencies = package["dependencies"]
            .as_object()
            .expect("a harness package names its adapter");
        let [(name, version)] = dependencies.iter().collect::<Vec<_>>()[..] else {
            panic!("a harness package pins exactly one adapter");
        };
        let version = version
            .as_str()
            .filter(|version| {
                let parts: Vec<&str> = version.split('.').collect();
                parts.len() == 3
                    && parts
                        .iter()
                        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            })
            .expect("a harness package pins an exact version");
        Self {
            package: name.clone(),
            version: version.to_owned(),
        }
    }
}
