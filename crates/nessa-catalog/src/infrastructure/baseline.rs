use super::parse_runtime_rules;
use crate::application::{Catalog, CatalogInputs, CatalogMembers};
use crate::domain::{
    override_sha256, CatalogSource, CliVersion, OverrideState, PriceBook, RuntimeRules,
    RuntimeRulesError, RuntimeTightening,
};
use nessa_agent_launch::spec::EgressProvider;
use nessa_model_egress::infrastructure::price_book;
use nessa_sdk::application::dto::ModelMetadataDto;
use nessa_sdk::infrastructure::model_metadata_json::CatalogDocument;
use nessa_types::agents::runtimes::CatalogRevision;
use nessa_types::agents::vendors::named_back;
use nessa_types::agents::{AgentId, AgentRegistry, RegistryEntry};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

const MODELS: &str = include_str!("../../../../catalog/models.json");
const PRICES: &str = include_str!("../../../../catalog/model-prices.json");
const RUNTIMES: &str = include_str!("../../../../catalog/runtimes.json");
const REVISION: &str = include_str!("../../../../catalog/revision.json");
const FIXTURE_AGENT: &str = include_str!("../../../../catalog/fixture-agent.json");

pub const MAX_OVERRIDE_BYTES: usize = 256 * 1024;
const MAX_OVERRIDE_MODELS: usize = 64;
const MAX_OVERRIDE_PRICES: usize = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionFile {
    revision: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PriceDocument {
    version: String,
    models: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverrideDocument {
    #[serde(default)]
    models: Vec<ModelMetadataDto>,
    #[serde(default)]
    prices: Vec<Value>,
    #[serde(default)]
    runtimes: BTreeMap<String, TighteningEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TighteningEntry {
    #[serde(default)]
    min_cli_version: Option<String>,
    #[serde(default)]
    blocked_cli_versions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuiltAgents {
    models: Vec<Value>,
    runtimes: serde_json::Map<String, Value>,
}

fn with_built_agents(
    models: &str,
    runtimes: &str,
    agents: &AgentRegistry,
) -> Result<(Vec<u8>, Vec<u8>), BaselineError> {
    let shape = |error: serde_json::Error| BaselineError::Members(error.to_string());
    let mut models: Value = serde_json::from_str(models).map_err(shape)?;
    let mut runtimes: Value = serde_json::from_str(runtimes).map_err(shape)?;
    let fixture: BuiltAgents = serde_json::from_str(FIXTURE_AGENT).map_err(shape)?;
    for (name, rules) in fixture.runtimes {
        let Some(agent) = agents.of_catalog_name(&name) else {
            continue;
        };
        let provider = named_back(agent.descriptor().catalog_provider);
        if let Some(list) = models["models"].as_array_mut() {
            list.extend(
                fixture
                    .models
                    .iter()
                    .filter(|model| model["provider"].as_str() == Some(provider.as_str()))
                    .cloned(),
            );
        }
        if let Some(agents) = runtimes["agents"].as_object_mut() {
            agents.insert(name, rules);
        }
    }
    let compiled = AgentRegistry::compiled();
    let unlisted_name = |name: &str| {
        compiled.of_catalog_name(name).is_some() && agents.of_catalog_name(name).is_none()
    };
    let unlisted_provider = |provider: &str| {
        compiled.of_catalog_provider(provider).is_some()
            && agents.of_catalog_provider(provider).is_none()
    };
    if let Some(listed) = runtimes["agents"].as_object_mut() {
        listed.retain(|name, _| !unlisted_name(name));
    }
    if let Some(list) = models["models"].as_array_mut() {
        list.retain(|model| !model["provider"].as_str().is_some_and(unlisted_provider));
    }
    Ok((
        serde_json::to_vec(&models).map_err(shape)?,
        serde_json::to_vec(&runtimes).map_err(shape)?,
    ))
}

#[derive(Debug)]
pub enum BaselineError {
    Revision,
    Models(String),
    Prices(String),
    Runtimes(RuntimeRulesError),
    Members(String),
}

impl fmt::Display for BaselineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Revision => formatter.write_str("catalog revision.json is invalid"),
            Self::Models(error) => write!(formatter, "catalog models.json is invalid: {error}"),
            Self::Prices(error) => {
                write!(formatter, "catalog model-prices.json is invalid: {error}")
            }
            Self::Runtimes(error) => error.fmt(formatter),
            Self::Members(error) => write!(formatter, "the compiled catalog is invalid: {error}"),
        }
    }
}

impl std::error::Error for BaselineError {}

#[derive(Clone, Debug)]
pub struct CompiledBaseline {
    agents: Arc<AgentRegistry>,
    revision: CatalogRevision,
    models: CatalogDocument,
    price_version: String,
    price_rows: Vec<Value>,
    runtimes: RuntimeRules,
}

impl CompiledBaseline {
    pub fn load() -> Result<Self, BaselineError> {
        Self::listing(AgentRegistry::compiled())
    }

    pub fn listing(agents: AgentRegistry) -> Result<Self, BaselineError> {
        let agents = Arc::new(agents);
        let revision = serde_json::from_str::<RevisionFile>(REVISION)
            .ok()
            .and_then(|file| CatalogRevision::new(file.revision))
            .ok_or(BaselineError::Revision)?;
        let (models, runtimes) = with_built_agents(MODELS, RUNTIMES, &agents)?;
        let models = CatalogDocument::parse(&models)
            .map_err(|error| BaselineError::Models(error.to_string()))?;
        let prices: PriceDocument = serde_json::from_str(PRICES)
            .map_err(|error| BaselineError::Prices(error.to_string()))?;
        let runtimes = parse_runtime_rules(&runtimes, &agents).map_err(BaselineError::Runtimes)?;
        let baseline = Self {
            agents,
            revision,
            models,
            price_version: prices.version,
            price_rows: prices.models,
            runtimes,
        };
        baseline.members(None).map_err(BaselineError::Members)?;
        Ok(baseline)
    }

    fn merged(&self, document: OverrideDocument, sha256: &str) -> Result<CatalogMembers, String> {
        if document.models.len() > MAX_OVERRIDE_MODELS {
            return Err(format!(
                "override.json adds more than {MAX_OVERRIDE_MODELS} models"
            ));
        }
        if document.prices.len() > MAX_OVERRIDE_PRICES {
            return Err(format!(
                "override.json has more than {MAX_OVERRIDE_PRICES} price rows"
            ));
        }
        let mut added = Vec::with_capacity(document.models.len());
        for model in &document.models {
            if self.agents.of_catalog_provider(&model.provider).is_none() {
                return Err(format!(
                    "model {} names provider {}, which no agent uses",
                    model.model_id, model.provider
                ));
            }
            added.push((model.provider.as_str(), model.model_id.as_str()));
        }
        for row in &document.prices {
            let key = row_key(row).ok_or("a price row has no provider or model")?;
            if !added.contains(&key) {
                return Err(format!(
                    "the price row for {}/{} names a model override.json does not add",
                    key.0, key.1
                ));
            }
        }
        for (provider, model_id) in &added {
            if egress_priced(provider)
                && !document
                    .prices
                    .iter()
                    .any(|row| row_key(row) == Some((provider, model_id)))
            {
                return Err(format!("model {provider}/{model_id} has no price row"));
            }
        }
        let mut tightenings = BTreeMap::new();
        for (name, entry) in document.runtimes {
            let agent = self
                .agents
                .of_catalog_name(&name)
                .map(RegistryEntry::id)
                .ok_or_else(|| format!("runtimes names unknown agent {name}"))?;
            let version = |text: &str| {
                CliVersion::parse(text)
                    .ok_or_else(|| format!("runtimes.{name}: {text} is not a SemVer version"))
            };
            tightenings.insert(
                agent,
                RuntimeTightening {
                    min_cli_version: entry.min_cli_version.as_deref().map(version).transpose()?,
                    blocked_cli_versions: entry
                        .blocked_cli_versions
                        .iter()
                        .map(|text| version(text))
                        .collect::<Result<_, _>>()?,
                },
            );
        }
        let version = if document.prices.is_empty() {
            self.price_version.clone()
        } else {
            format!("{}+override-{}", self.price_version, &sha256[..12])
        };
        self.build(document.models, document.prices, version, &tightenings)
    }

    fn build(
        &self,
        added_models: Vec<ModelMetadataDto>,
        added_prices: Vec<Value>,
        price_version: String,
        tightenings: &BTreeMap<AgentId, RuntimeTightening>,
    ) -> Result<CatalogMembers, String> {
        let added = added_models
            .iter()
            .map(|model| (model.provider.clone(), model.model_id.clone()))
            .collect();
        let mut models = self.models.clone();
        models.models.extend(added_models);
        let models = models
            .catalog(self.agents.clone())
            .map_err(|error| error.to_string())?;
        let mut rows = self.price_rows.clone();
        rows.extend(added_prices);
        let bytes = serde_json::to_vec(&json!({ "version": price_version, "models": rows }))
            .map_err(|error| error.to_string())?;
        let text = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
        let table = price_book::load(text).map_err(|error| error.to_string())?;
        for row in &rows {
            let Some((provider, model_id)) = row_key(row) else {
                continue;
            };
            let Ok(model) = models.select(provider, model_id) else {
                continue;
            };
            let limit = |field: &str| row.get(field).and_then(Value::as_u64);
            if limit("maxOutputTokens") != Some(u64::from(model.max_output_tokens))
                || limit("maxInputTokens") != Some(u64::from(model.max_context_window_tokens))
            {
                return Err(format!(
                    "the price row for {provider}/{model_id} gives limits other than the model's"
                ));
            }
        }
        let runtimes = self
            .runtimes
            .tightened(tightenings)
            .map_err(|error| error.to_string())?;
        Ok(CatalogMembers::new(
            models,
            added,
            PriceBook::new(bytes, table),
            runtimes,
        ))
    }
}

fn row_key(row: &Value) -> Option<(&str, &str)> {
    Some((row.get("provider")?.as_str()?, row.get("model")?.as_str()?))
}

fn egress_priced(provider: &str) -> bool {
    serde_json::from_value::<EgressProvider>(Value::String(provider.to_owned())).is_ok()
}

impl CatalogInputs for CompiledBaseline {
    fn revision(&self) -> CatalogRevision {
        self.revision
    }

    fn source(&self) -> CatalogSource {
        CatalogSource::Baseline
    }

    fn members(&self, override_bytes: Option<&[u8]>) -> Result<CatalogMembers, String> {
        let Some(bytes) = override_bytes else {
            return self.build(
                Vec::new(),
                Vec::new(),
                self.price_version.clone(),
                &BTreeMap::new(),
            );
        };
        if bytes.len() > MAX_OVERRIDE_BYTES {
            return Err(format!(
                "override.json is larger than {MAX_OVERRIDE_BYTES} bytes"
            ));
        }
        let document: OverrideDocument = serde_json::from_slice(bytes)
            .map_err(|error| format!("override.json does not parse: {error}"))?;
        self.merged(document, &override_sha256(bytes))
    }
}

pub fn baseline() -> Result<Catalog, BaselineError> {
    baseline_listing(AgentRegistry::compiled())
}

pub fn baseline_listing(agents: AgentRegistry) -> Result<Catalog, BaselineError> {
    let inputs = CompiledBaseline::listing(agents)?;
    let members = inputs.members(None).map_err(BaselineError::Members)?;
    Ok(Catalog::start(
        inputs.revision,
        CatalogSource::Baseline,
        members,
        OverrideState::None,
    ))
}
