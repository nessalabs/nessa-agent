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

fn launch_text(value: &str) -> bool {
    value.bytes().all(|byte| (b' '..=b'~').contains(&byte))
}

fn text(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_TEXT_BYTES
        && !value.chars().any(|character| {
            character.is_control()
                || matches!(
                    character,
                    '\u{00ad}'
                        | '\u{061c}'
                        | '\u{180e}'
                        | '\u{200b}'..='\u{200f}'
                        | '\u{2028}'..='\u{202e}'
                        | '\u{2060}'..='\u{206f}'
                        | '\u{fe00}'..='\u{fe0f}'
                        | '\u{feff}'
                        | '\u{e0000}'..='\u{e0fff}'
                )
        })
}

fn basename(value: &str) -> bool {
    text(value)
        && launch_text(value)
        && !value.contains('/')
        && !value.contains('\\')
        && value != "."
        && value != ".."
}

fn argument(value: &str) -> bool {
    value.len() <= MAX_ARGUMENT_BYTES && launch_text(value)
}

fn canonical(value: &Value, into: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            into.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    into.push(',');
                }
                into.push_str(&Value::String(key.clone()).to_string());
                into.push(':');
                canonical(&map[key], into);
            }
            into.push('}');
        }
        Value::Array(items) => {
            into.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    into.push(',');
                }
                canonical(item, into);
            }
            into.push(']');
        }
        other => into.push_str(&other.to_string()),
    }
}

fn launch_digest(program: &str, arguments: &[String], rules: &Value) -> String {
    let mut form = String::new();
    canonical(
        &json!({ "program": program, "arguments": arguments, "runtime": rules }),
        &mut form,
    );
    Sha256::digest(form.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn direct_band(rules: &Value, program: &str) -> bool {
    let names = rules
        .pointer("/detection/names")
        .and_then(Value::as_array)
        .is_some_and(|names| names.len() == 1 && names[0].as_str() == Some(program));
    let probe = rules
        .pointer("/detection/versionArguments")
        .and_then(Value::as_array)
        .is_some_and(|arguments| {
            arguments
                .iter()
                .all(|each| each.as_str().is_some_and(argument))
        });
    let no_fallbacks = rules
        .pointer("/detection/fallbackPaths")
        .and_then(Value::as_object)
        .is_some_and(|paths| {
            paths
                .values()
                .all(|each| each.as_array().is_some_and(Vec::is_empty))
        });
    let direct = rules
        .get("bands")
        .and_then(Value::as_array)
        .is_some_and(|bands| {
            !bands.is_empty()
                && bands
                    .iter()
                    .all(|band| band.get("adapter").and_then(Value::as_str) == Some("direct"))
        });
    names && probe && no_fallbacks && direct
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
                "catalog agent {}: runtimes must find {} by that name alone (no other names, no fallback paths), probe it with plain arguments, and use only direct bands",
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
