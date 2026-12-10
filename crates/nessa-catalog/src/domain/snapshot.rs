use super::{CatalogMembers, OverrideState, PriceBook, RuntimeRules};
use nessa_sdk::application::model_catalog::ModelCatalog;
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogSource {
    Baseline,
    Remote,
}

impl CatalogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Remote => "remote",
        }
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

    pub fn override_state(&self) -> &OverrideState {
        &self.override_state
    }
}
