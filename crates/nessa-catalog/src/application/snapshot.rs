use crate::domain::{CatalogSource, OverrideState, PriceBook, RuntimeRules};
use nessa_sdk::application::model_catalog::{ModelCatalog, ModelChoices};
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use nessa_types::agents::{AgentId, AgentRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct CatalogMembers {
    models: Arc<ModelCatalog>,
    added: Arc<BTreeSet<(String, String)>>,
    discovered: Arc<BTreeSet<(String, String)>>,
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
        Self {
            models: Arc::new(models),
            added: Arc::new(added),
            discovered: Arc::default(),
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
        let mut discovered = BTreeSet::new();
        for group in choices.values() {
            let Some(entry) = self.agents().get(group.agent()) else {
                continue;
            };
            let provider = entry.descriptor().catalog_provider;
            let mut remaining =
                256usize.saturating_sub(models.iter().filter(|m| m.provider == provider).count());
            for row in group.models() {
                if row.provider != provider {
                    continue;
                }
                if let Some(known) = models
                    .iter_mut()
                    .find(|m| m.provider == provider && m.model_id == row.model_id)
                {
                    if group.refuses_images(&row.model_id) {
                        known.input.image = false;
                        known.image_input = None;
                    }
                    continue;
                }
                if remaining == 0 {
                    continue;
                }
                discovered.insert((row.provider.clone(), row.model_id.clone()));
                models.push(row.clone());
                remaining -= 1;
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
            discovered: Arc::new(discovered),
            ..self
        })
    }

    pub fn discovered(&self, provider: &str, id: &str) -> bool {
        self.discovered.contains(&(provider.into(), id.into()))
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
        self.discovered == other.discovered
            && self.added == other.added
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
