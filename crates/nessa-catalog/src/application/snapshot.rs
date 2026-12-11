use crate::domain::{CatalogSource, OverrideState, PriceBook, RuntimeRules};
use nessa_sdk::application::model_catalog::ModelCatalog;
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use nessa_types::agents::AgentRegistry;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct CatalogMembers {
    models: Arc<ModelCatalog>,
    added: Arc<BTreeSet<(String, String)>>,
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
            prices,
            runtimes: Arc::new(runtimes),
        }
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
        self.prices.digest() == other.prices.digest()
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
