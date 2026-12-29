use crate::domain::{CatalogSource, OverrideState, PriceBook, RuntimeRules};
use nessa_agent_ports::dto::ModelMetadataDto;
use nessa_agent_ports::model_catalog::{ModelCatalog, ModelChoices};
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use nessa_types::agents::{AgentId, AgentRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct CatalogMembers {
    models: Arc<ModelCatalog>,
    added: Arc<BTreeSet<(String, String)>>,
    unoffered: Arc<BTreeSet<(String, String)>>,
    unlisted: Arc<BTreeSet<(String, String)>>,
    account_defaults: Arc<BTreeMap<AgentId, String>>,
    served: Arc<BTreeMap<(String, String), String>>,
    configured: Arc<ModelCatalog>,
    prices: PriceBook,
    runtimes: Arc<RuntimeRules>,
}

impl CatalogMembers {
    pub fn new(
        models: ModelCatalog,
        added: BTreeSet<(String, String)>,
        prices: PriceBook,
        runtimes: RuntimeRules,
    ) -> Self {
        let models = Arc::new(models);
        Self {
            configured: models.clone(),
            added: Arc::new(added),
            unoffered: Arc::default(),
            unlisted: Arc::default(),
            account_defaults: Arc::default(),
            served: Arc::default(),
            models,
            prices,
            runtimes: Arc::new(runtimes),
        }
    }

    pub(crate) fn with_discovery(
        self,
        choices: &BTreeMap<AgentId, ModelChoices>,
    ) -> Result<Self, String> {
        if choices.is_empty() {
            return Ok(self);
        }
        let mut models = self.models.models();
        let mut unoffered = BTreeSet::new();
        let mut unlisted = BTreeSet::new();
        let mut account_defaults = BTreeMap::new();
        let mut served = BTreeMap::new();
        for group in choices.values() {
            let Some(entry) = self.agents().get(group.agent()) else {
                continue;
            };
            let provider = entry.descriptor().catalog_provider;
            let listed = |id: &str| group.models().iter().any(|row| row.model_id == id);
            let serving: BTreeMap<String, String> = models
                .iter()
                .filter(|m| m.provider == provider)
                .flat_map(|m| {
                    m.provider_ids
                        .iter()
                        .map(|alias| (alias.clone(), m.model_id.clone()))
                })
                .collect();
            for model in models.iter().filter(|m| m.provider == provider) {
                match nessa_catalog_core::enablement::classify_model_offer(
                    listed(&model.model_id),
                    model.provider_ids.iter().find(|alias| listed(alias)),
                    group.is_whole_list(),
                    group.is_lineup(),
                    self.added_by_override(&model.provider, &model.model_id),
                ) {
                    nessa_catalog_core::enablement::ModelOfferStatus::OfferedDirectly
                    | nessa_catalog_core::enablement::ModelOfferStatus::AssumedOffered => {}
                    nessa_catalog_core::enablement::ModelOfferStatus::OfferedByAlias(alias) => {
                        served.insert(
                            (model.provider.clone(), model.model_id.clone()),
                            alias.clone(),
                        );
                    }
                    nessa_catalog_core::enablement::ModelOfferStatus::Unoffered => {
                        unoffered.insert((model.provider.clone(), model.model_id.clone()));
                    }
                    nessa_catalog_core::enablement::ModelOfferStatus::Unlisted => {
                        unlisted.insert((model.provider.clone(), model.model_id.clone()));
                    }
                }
            }
            let current = (group.is_whole_list() || group.is_lineup())
                .then(|| group.current())
                .flatten()
                .map(|current| {
                    serving
                        .get(current)
                        .map_or(current, String::as_str)
                        .to_owned()
                });
            let is_known = |models: &[ModelMetadataDto], id: &str| {
                models
                    .iter()
                    .any(|m| m.provider == provider && m.model_id == id)
            };
            let mut remaining =
                256usize.saturating_sub(models.iter().filter(|m| m.provider == provider).count());
            if current.as_deref().is_some_and(|id| !is_known(&models, id)) {
                remaining = remaining.saturating_sub(1);
            }
            for row in group.models() {
                if row.provider != provider {
                    continue;
                }
                let known = match serving.get(&row.model_id) {
                    Some(model) => Some(model.clone()),
                    None => models
                        .iter()
                        .find(|m| m.provider == provider && m.model_id == row.model_id)
                        .map(|m| m.model_id.clone()),
                };
                if let Some(known) = known {
                    let launched = served
                        .get(&(provider.to_owned(), known.clone()))
                        .map_or(known.as_str(), String::as_str);
                    if launched == row.model_id && group.refuses_images(&row.model_id) {
                        let model = models
                            .iter_mut()
                            .find(|m| m.provider == provider && m.model_id == known)
                            .expect("found above");
                        model.input.image = false;
                        model.image_input = None;
                    }
                    continue;
                }
                if current.as_deref() != Some(row.model_id.as_str()) {
                    if remaining == 0 {
                        continue;
                    }
                    remaining -= 1;
                }
                models.push(row.clone());
            }
            if let Some(current) = current.filter(|id| is_known(&models, id)) {
                account_defaults.insert(group.agent(), current);
            }
        }
        let models = ModelCatalog::from_metadata(
            self.models.verified_on().into(),
            models,
            self.agents().clone(),
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            models: Arc::new(models),
            unoffered: Arc::new(unoffered),
            unlisted: Arc::new(unlisted),
            account_defaults: Arc::new(account_defaults),
            served: Arc::new(served),
            ..self
        })
    }

    pub fn configured_models(&self) -> &ModelCatalog {
        &self.configured
    }

    pub fn agents(&self) -> &Arc<AgentRegistry> {
        self.models.agents()
    }

    pub fn with_runtimes(&self, runtimes: RuntimeRules) -> Self {
        Self {
            runtimes: Arc::new(runtimes),
            ..self.clone()
        }
    }

    pub fn added_by_override(&self, provider: &str, model_id: &str) -> bool {
        self.added
            .contains(&(provider.to_owned(), model_id.to_owned()))
    }

    pub fn offered(&self, provider: &str, model_id: &str) -> bool {
        let is_unoffered = self
            .unoffered
            .contains(&(provider.to_owned(), model_id.to_owned()));
        nessa_catalog_core::enablement::decide_model_offer(true, is_unoffered).is_ok()
    }

    pub fn unlisted(&self, provider: &str, model_id: &str) -> bool {
        self.unlisted
            .contains(&(provider.to_owned(), model_id.to_owned()))
    }

    pub fn account_default(&self, agent: AgentId) -> Option<&str> {
        self.account_defaults.get(&agent).map(String::as_str)
    }

    pub fn served_ids(&self, provider: &str) -> BTreeMap<String, String> {
        self.served
            .iter()
            .filter(|((owner, _), _)| owner == provider)
            .map(|((_, model), alias)| (model.clone(), alias.clone()))
            .collect()
    }

    pub fn models(&self) -> &ModelCatalog {
        &self.models
    }

    pub fn prices(&self) -> &PriceBook {
        &self.prices
    }

    pub fn runtimes(&self) -> &RuntimeRules {
        &self.runtimes
    }

    pub fn same_as(&self, other: &Self) -> bool {
        self.configured.models() == other.configured.models()
            && self.added == other.added
            && self.unoffered == other.unoffered
            && self.unlisted == other.unlisted
            && self.account_defaults == other.account_defaults
            && self.served == other.served
            && self.prices.digest() == other.prices.digest()
            && self.models.models() == other.models.models()
            && self.runtimes.as_ref() == other.runtimes.as_ref()
            && self.agents() == other.agents()
    }
}

#[derive(Clone, Debug)]
pub struct CatalogSnapshot {
    id: SnapshotId,
    revision: CatalogRevision,
    source: CatalogSource,
    members: CatalogMembers,
    override_state: OverrideState,
}

impl CatalogSnapshot {
    pub fn new(
        id: SnapshotId,
        revision: CatalogRevision,
        source: CatalogSource,
        members: CatalogMembers,
        override_state: OverrideState,
    ) -> Self {
        Self {
            id,
            revision,
            source,
            members,
            override_state,
        }
    }

    pub fn id(&self) -> SnapshotId {
        self.id
    }

    pub fn revision(&self) -> CatalogRevision {
        self.revision
    }

    pub fn source(&self) -> CatalogSource {
        self.source
    }

    pub fn members(&self) -> &CatalogMembers {
        &self.members
    }

    pub fn models(&self) -> &ModelCatalog {
        self.members.models()
    }

    pub fn added_by_override(&self, provider: &str, model_id: &str) -> bool {
        self.members.added_by_override(provider, model_id)
    }

    pub fn offered(&self, provider: &str, model_id: &str) -> bool {
        self.members.offered(provider, model_id)
    }

    pub fn unlisted(&self, provider: &str, model_id: &str) -> bool {
        self.members.unlisted(provider, model_id)
    }

    pub fn in_whole_list(
        &self,
        provider: &str,
        model_id: &str,
        lists: impl Fn(&str) -> bool,
    ) -> bool {
        let models = self.members.configured_models().models();
        let knows_one = models
            .iter()
            .any(|each| each.provider == provider && lists(&each.model_id));
        !nessa_catalog_core::enablement::classify_model_offer(
            lists(model_id),
            None::<()>,
            knows_one,
            false,
            self.added_by_override(provider, model_id),
        )
        .is_unoffered()
    }

    pub fn account_default(&self, agent: AgentId) -> Option<&str> {
        self.members.account_default(agent)
    }

    pub fn served_ids(&self, provider: &str) -> BTreeMap<String, String> {
        self.members.served_ids(provider)
    }

    pub fn prices(&self) -> &PriceBook {
        self.members.prices()
    }

    pub fn runtimes(&self) -> &RuntimeRules {
        self.members.runtimes()
    }

    pub fn agents(&self) -> &AgentRegistry {
        self.members.agents()
    }

    pub fn override_state(&self) -> &OverrideState {
        &self.override_state
    }
}
