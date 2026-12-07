use std::collections::BTreeMap;

use nessa_types::agents::AgentId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy)]
pub struct LaunchAgent(&'static crate::vendors::SandboxKind);

impl LaunchAgent {
    pub fn of(agent: AgentId) -> Option<Self> {
        crate::vendors::sandbox_kind(agent).map(Self)
    }

    pub fn named(name: &str) -> Option<Self> {
        AgentId::parse(name).and_then(Self::of)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        crate::vendors::SANDBOX_KINDS.iter().map(Self)
    }

    pub(crate) const fn listed(kind: &'static crate::vendors::SandboxKind) -> Self {
        Self(kind)
    }

    pub fn agent(self) -> AgentId {
        self.0.agent
    }

    pub fn provider(self) -> EgressProvider {
        self.0.provider
    }
}

impl PartialEq for LaunchAgent {
    fn eq(&self, other: &Self) -> bool {
        self.agent() == other.agent()
    }
}

impl Eq for LaunchAgent {}

impl std::hash::Hash for LaunchAgent {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.agent().hash(state);
    }
}

impl std::fmt::Debug for LaunchAgent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.agent().name())
    }
}

impl Serialize for LaunchAgent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.agent().name())
    }
}

impl<'de> Deserialize<'de> for LaunchAgent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::named(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("no sandbox launch for agent {name}")))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EgressProvider {
    Anthropic,
    Openai,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Placeholder {
    ModelBaseUrl,
    TokenHelper,
    Workspace,
    TurnHome,
    EgressProxy,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchPart {
    Literal(String),
    Placeholder(Placeholder),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LaunchValue(pub Vec<LaunchPart>);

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
    /// The fixed command a session hands the agent to fetch its model
    /// credential, for a launch kind whose session settings name one.
    pub fn credential_helper(&self) -> Option<String> {
        match self {
            Self::Claude { api_key_helper } => fixed_text(api_key_helper),
            Self::Codex { .. } => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct NativeHome {
    pub variable: String,
    pub path: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentLaunchSpec {
    pub agent: LaunchAgent,
    pub version: String,
    pub executable: String,
    pub arguments: Vec<LaunchValue>,
    pub provider: EgressProvider,
    pub identity_environment: BTreeMap<String, LaunchValue>,
    pub runtime_environment: BTreeMap<String, LaunchValue>,
    pub removed_credentials: Vec<String>,
    pub session: SessionSettings,
    pub native_home: NativeHome,
    pub copy_out: Vec<String>,
    pub fingerprint: String,
}

pub const CODEX_DELIVERY: CodexDelivery = CodexDelivery::ConfigFile;
pub const CODEX_CONFIG_FILE: &str = "config.toml";
pub const HELPER_TTL_MS: u64 = 5_000;
pub const TOKEN_HELPER_VARIABLE: &str = "NESSA_TOKEN_HELPER";
pub const CLAUDE_ACP_VERSION: &str = "0.76.0";
pub const CODEX_ACP_VERSION: &str = "1.12.0";

const PROVIDER_ID: &str = "nessa";

pub(crate) fn literal(text: &str) -> LaunchPart {
    LaunchPart::Literal(text.to_owned())
}

pub(crate) fn value(parts: Vec<LaunchPart>) -> LaunchValue {
    LaunchValue(parts)
}

pub(crate) fn plain(text: &str) -> LaunchValue {
    value(vec![literal(text)])
}

pub(crate) fn placeholder(slot: Placeholder) -> LaunchValue {
    value(vec![LaunchPart::Placeholder(slot)])
}

pub fn proxy_environment() -> BTreeMap<String, LaunchValue> {
    let mut environment = BTreeMap::from([
        ("GIT_CONFIG_COUNT".to_owned(), plain("1")),
        ("GIT_CONFIG_KEY_0".to_owned(), plain("http.proxy")),
        (
            "GIT_CONFIG_VALUE_0".to_owned(),
            placeholder(Placeholder::EgressProxy),
        ),
    ]);
    for name in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        environment.insert(name.to_owned(), placeholder(Placeholder::EgressProxy));
    }
    for name in ["NO_PROXY", "no_proxy"] {
        environment.insert(name.to_owned(), plain(crate::protocol::RUNNER_NO_PROXY));
    }
    environment
}

pub fn launch_spec(agent: LaunchAgent) -> AgentLaunchSpec {
    with_fingerprint((agent.0.spec)())
}

fn with_fingerprint(mut spec: AgentLaunchSpec) -> AgentLaunchSpec {
    spec.fingerprint = fingerprint(&spec);
    spec
}

pub fn fingerprint(spec: &AgentLaunchSpec) -> String {
    use sha2::{Digest, Sha256};
    let unsigned = AgentLaunchSpec {
        fingerprint: String::new(),
        ..spec.clone()
    };
    let canonical = serde_json::to_vec(&unsigned).unwrap_or_default();
    Sha256::digest(canonical)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn codex_config_file(
    spec: &AgentLaunchSpec,
    at: &dyn Fn(Placeholder) -> String,
) -> Option<String> {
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
    Some(format!(
        "model_provider = {provider}\nweb_search = \"disabled\"\n\n[model_providers.{PROVIDER_ID}]\nname = {provider}\nbase_url = {base_url}\nwire_api = \"responses\"\nrequires_openai_auth = false\n\n[model_providers.{PROVIDER_ID}.auth]\ncommand = {command}\nargs = [{args}]\nrefresh_interval_ms = {refresh_interval_ms}\n",
        provider = toml_string(PROVIDER_ID),
        base_url = toml_string(&resolve(base_url, at)),
        command = toml_string(&resolve(auth_command, at)),
        args = args.join(", "),
    ))
}

fn toml_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            character if character.is_control() => {
                quoted.push_str(&format!("\\u{:04X}", u32::from(character)))
            }
            character => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

pub fn fixed_text(value: &LaunchValue) -> Option<String> {
    value
        .0
        .iter()
        .map(|part| match part {
            LaunchPart::Literal(text) => Some(text.as_str()),
            LaunchPart::Placeholder(_) => None,
        })
        .collect()
}

pub fn resolve(value: &LaunchValue, at: &dyn Fn(Placeholder) -> String) -> String {
    value
        .0
        .iter()
        .map(|part| match part {
            LaunchPart::Literal(text) => text.clone(),
            LaunchPart::Placeholder(slot) => at(*slot),
        })
        .collect()
}

pub fn process_environment(
    spec: &AgentLaunchSpec,
    inherited: impl IntoIterator<Item = (String, String)>,
    native_home: &str,
    at: &dyn Fn(Placeholder) -> String,
) -> BTreeMap<String, String> {
    let mut whole: BTreeMap<String, String> = inherited
        .into_iter()
        .filter(|(name, _)| !spec.removed_credentials.contains(name))
        .collect();
    whole.extend(environment(&spec.identity_environment, at));
    whole.extend(environment(&spec.runtime_environment, at));
    whole.insert(spec.native_home.variable.clone(), native_home.to_owned());
    whole
}

pub fn environment(
    values: &BTreeMap<String, LaunchValue>,
    at: &dyn Fn(Placeholder) -> String,
) -> BTreeMap<String, String> {
    let mut resolved: BTreeMap<String, String> = values
        .iter()
        .map(|(name, value)| (name.clone(), resolve(value, at)))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    let kept: Vec<(String, String)> = (0..)
        .map_while(|index| {
            let key = resolved.remove(&format!("GIT_CONFIG_KEY_{index}"))?;
            Some((key, resolved.remove(&format!("GIT_CONFIG_VALUE_{index}"))))
        })
        .filter_map(|(key, value)| Some((key, value?)))
        .collect();
    resolved.remove("GIT_CONFIG_COUNT");
    if !kept.is_empty() {
        resolved.insert("GIT_CONFIG_COUNT".to_owned(), kept.len().to_string());
        for (index, (key, value)) in kept.into_iter().enumerate() {
            resolved.insert(format!("GIT_CONFIG_KEY_{index}"), key);
            resolved.insert(format!("GIT_CONFIG_VALUE_{index}"), value);
        }
    }
    resolved
}
