use nessa_sdk::application::dto::ModelMetadataDto;
use nessa_types::agents::standard::{
    ENABLED_CONTEXT_TOKENS, ENABLED_OUTPUT_TOKENS, MAX_ARGUMENTS, MAX_ARGUMENT_BYTES,
    MAX_TEXT_BYTES,
};
use nessa_types::agents::{AgentId, StandardAcpEntry};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

pub const MAX_LAYER_BYTES: usize = 256 * 1024;
const STANDARD_ACP: &str = "standard-acp";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AgentsFile {
    pub(super) agents: Vec<AgentEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CatalogLayer {
    #[serde(default)]
    pub(super) agents: Vec<AgentEntry>,
    #[serde(default)]
    pub(super) models: Vec<ModelMetadataDto>,
    #[serde(default, deserialize_with = "unique_keys")]
    pub(super) runtimes: Map<String, Value>,
}

fn unique_keys<'de, D>(deserializer: D) -> Result<Map<String, Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct UniqueKeys;

    impl<'de> serde::de::Visitor<'de> for UniqueKeys {
        type Value = Map<String, Value>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object with each key once")
        }

        fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut map = Map::new();
            while let Some((key, value)) = access.next_entry::<String, Value>()? {
                if map.contains_key(&key) {
                    return Err(serde::de::Error::custom(format!("{key} is given twice")));
                }
                map.insert(key, value);
            }
            Ok(map)
        }
    }

    deserializer.deserialize_map(UniqueKeys)
}

impl CatalogLayer {
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_LAYER_BYTES {
            return Err(format!(
                "the catalog agent layer is larger than {MAX_LAYER_BYTES} bytes"
            ));
        }
        let layer: Self = serde_json::from_slice(bytes)
            .map_err(|error| format!("the catalog agent layer does not parse: {error}"))?;
        for model in &layer.models {
            if !layer
                .agents
                .iter()
                .any(|agent| agent.catalog_provider == model.provider)
            {
                return Err(format!(
                    "the catalog agent layer adds model {}/{} for no agent it lists",
                    model.provider, model.model_id
                ));
            }
        }
        for name in layer.runtimes.keys() {
            if !layer.agents.iter().any(|agent| &agent.name == name) {
                return Err(format!(
                    "the catalog agent layer gives runtime rules for {name}, which it does not list"
                ));
            }
        }
        Ok(layer)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SignIn {
    terminal: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AgentEntry {
    name: String,
    kind: String,
    display_name: String,
    program: String,
    arguments: Vec<String>,
    harness: String,
    catalog_provider: String,
    default_model: String,
    sign_in: SignIn,
    offered_at_setup: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    mark: Option<String>,
}

pub(super) struct Known<'a> {
    pub(super) models: &'a [ModelMetadataDto],
    pub(super) runtimes: &'a Map<String, Value>,
}

fn text(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_TEXT_BYTES
        && !value.chars().any(char::is_control)
}

fn basename(value: &str) -> bool {
    text(value) && !value.contains('/') && !value.contains('\\') && value != "." && value != ".."
}

fn argument(value: &str) -> bool {
    value.len() <= MAX_ARGUMENT_BYTES && !value.contains('\0')
}

fn launch_digest(program: &str, arguments: &[String], rules: &Value) -> String {
    let canonical =
        json!({ "program": program, "arguments": arguments, "runtime": rules }).to_string();
    Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn direct_band(rules: &Value, program: &str) -> bool {
    let names = rules
        .pointer("/detection/names")
        .and_then(Value::as_array)
        .is_some_and(|names| names.iter().any(|name| name.as_str() == Some(program)));
    let direct = rules
        .get("bands")
        .and_then(Value::as_array)
        .is_some_and(|bands| {
            bands
                .iter()
                .any(|band| band.get("adapter").and_then(Value::as_str) == Some("direct"))
        });
    names && direct
}

impl AgentEntry {
    pub(super) fn validate(&self, known: &Known<'_>) -> Result<StandardAcpEntry, String> {
        let refused = |field: &str| format!("catalog agent {}: invalid {field}", self.name);
        if self.kind != STANDARD_ACP {
            return Err(refused("kind"));
        }
        let name = AgentId::parse(&self.name).ok_or_else(|| refused("name"))?;
        if !text(&self.display_name) {
            return Err(refused("displayName"));
        }
        if !basename(&self.program) {
            return Err(refused("program"));
        }
        if self.arguments.len() > MAX_ARGUMENTS || !self.arguments.iter().all(|each| argument(each))
        {
            return Err(refused("arguments"));
        }
        if !text(&self.harness) {
            return Err(refused("harness"));
        }
        if self.catalog_provider != self.name {
            return Err(refused("catalogProvider"));
        }
        if !text(&self.sign_in.terminal) {
            return Err(refused("signIn.terminal"));
        }
        if self.mark.as_deref().is_some_and(|mark| !text(mark)) {
            return Err(refused("mark"));
        }
        let models: Vec<&ModelMetadataDto> = known
            .models
            .iter()
            .filter(|model| model.provider == self.catalog_provider)
            .collect();
        if models.is_empty() {
            return Err(format!(
                "catalog agent {}: the catalog lists no models for it",
                self.name
            ));
        }
        let Some(default) = models
            .iter()
            .find(|model| model.model_id == self.default_model)
        else {
            return Err(refused("defaultModel"));
        };
        let Some(rules) = known
            .runtimes
            .get(&self.name)
            .filter(|rules| direct_band(rules, &self.program))
        else {
            return Err(format!(
                "catalog agent {}: runtimes has no direct band that detects {}",
                self.name, self.program
            ));
        };
        Ok(StandardAcpEntry {
            name,
            display_name: self.display_name.clone(),
            program: self.program.clone(),
            arguments: self.arguments.clone(),
            harness: self.harness.clone(),
            default_model: self.default_model.clone(),
            context_tokens: default
                .max_context_window_tokens
                .min(ENABLED_CONTEXT_TOKENS),
            output_tokens: default.max_output_tokens.min(ENABLED_OUTPUT_TOKENS),
            terminal_sign_in: self.sign_in.terminal.clone(),
            offered_at_setup: self.offered_at_setup,
            mark: self.mark.clone(),
            launch_digest: launch_digest(&self.program, &self.arguments, rules),
        })
    }
}
