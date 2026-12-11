use super::catalog_agents::{AgentsFile, CatalogLayer, Known};
use super::parse_runtime_rules;
use crate::application::{Catalog, CatalogInputs, CatalogMembers, CatalogSources};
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
use nessa_types::agents::StandardAcpFacts;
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
const AGENTS: &str = include_str!("../../../../catalog/agents.json");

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
    Agents(String),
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
            Self::Agents(error) => write!(formatter, "catalog agents.json is invalid: {error}"),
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
    runtimes: serde_json::Map<String, Value>,
    standard: Vec<super::catalog_agents::AgentEntry>,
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
        parse_runtime_rules(&runtimes, &agents).map_err(BaselineError::Runtimes)?;
        let runtimes = match serde_json::from_slice::<Value>(&runtimes) {
            Ok(Value::Object(mut file)) => match file.remove("agents") {
                Some(Value::Object(rules)) => rules,
                _ => return Err(BaselineError::Members("runtimes.json has no agents".into())),
            },
            _ => {
                return Err(BaselineError::Members(
                    "runtimes.json is not an object".into(),
                ))
            }
        };
        let standard = serde_json::from_str::<AgentsFile>(AGENTS)
            .map_err(|error| BaselineError::Agents(error.to_string()))?
            .agents;
        let baseline = Self {
            agents,
            revision,
            models,
            price_version: prices.version,
            price_rows: prices.models,
            runtimes,
            standard,
        };
        baseline.members(None).map_err(BaselineError::Members)?;
        Ok(baseline)
    }

    fn standard(&self, sources: &CatalogSources) -> Result<Listing, String> {
        let layer = sources
            .layer
            .as_deref()
            .map(CatalogLayer::parse)
            .transpose()?
            .unwrap_or(CatalogLayer {
                agents: Vec::new(),
                models: Vec::new(),
                runtimes: serde_json::Map::new(),
            });
        let mut runtimes = self.runtimes.clone();
        for (name, rules) in layer.runtimes {
            if runtimes.contains_key(&name) {
                return Err(format!(
                    "the catalog agent layer gives runtime rules for {name}, which the catalog already has"
                ));
            }
            runtimes.insert(name, rules);
        }
        let mut models = self.models.clone();
        models.models.extend(layer.models);
        let mut facts = Vec::new();
        {
            let known = Known {
                models: &models.models,
                runtimes: &runtimes,
            };
            for entry in self.standard.iter().chain(&layer.agents) {
                let entry = entry.validate(&known)?;
                let enabled = sources.enablements.get(&entry.name).cloned();
                facts.push(StandardAcpFacts::new(entry, enabled).ok_or_else(|| {
                    "this gateway has held too many distinct catalog agent entries; restart it"
                        .to_owned()
                })?);
            }
        }
        let registry = Arc::new(
            self.agents
                .with_standard(facts)
                .map_err(|error| error.to_string())?,
        );
        let offered = |name: &str| registry.offered().any(|entry| entry.id().name() == name);
        models.models.retain(|model| !offered(&model.provider));
        runtimes.retain(|name, _| !offered(name));
        let bytes = serde_json::to_vec(&json!({ "agents": runtimes }))
            .map_err(|error| error.to_string())?;
        let runtimes = parse_runtime_rules(&bytes, &registry).map_err(|error| error.to_string())?;
        Ok(Listing {
            registry,
            models,
            runtimes,
        })
    }

    fn merged(
        &self,
        listing: Listing,
        document: OverrideDocument,
        sha256: &str,
    ) -> Result<CatalogMembers, String> {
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
            if listing
                .registry
                .of_catalog_provider(&model.provider)
                .is_none()
            {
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
            let agent = listing
                .registry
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
        self.build(
            listing,
            document.models,
            document.prices,
            version,
            &tightenings,
        )
    }

    fn build(
        &self,
        listing: Listing,
        added_models: Vec<ModelMetadataDto>,
        added_prices: Vec<Value>,
        price_version: String,
        tightenings: &BTreeMap<AgentId, RuntimeTightening>,
    ) -> Result<CatalogMembers, String> {
        let added = added_models
            .iter()
            .map(|model| (model.provider.clone(), model.model_id.clone()))
            .collect();
        let Listing {
            registry,
            mut models,
            runtimes,
        } = listing;
        models.models.extend(added_models);
        let models = models
            .catalog(registry)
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
        let runtimes = runtimes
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

struct Listing {
    registry: Arc<AgentRegistry>,
    models: CatalogDocument,
    runtimes: RuntimeRules,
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

    fn members_with(
        &self,
        override_bytes: Option<&[u8]>,
        sources: &CatalogSources,
    ) -> Result<CatalogMembers, String> {
        let listing = self.standard(sources)?;
        let Some(bytes) = override_bytes else {
            return self.build(
                listing,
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
        self.merged(listing, document, &override_sha256(bytes))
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
