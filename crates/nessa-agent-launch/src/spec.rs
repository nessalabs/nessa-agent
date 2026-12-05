use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchAgent {
    Claude,
    Codex,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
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
    Environment,
    Arguments,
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
