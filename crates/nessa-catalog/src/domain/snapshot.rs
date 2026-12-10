use super::RuntimeRules;
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use std::sync::Arc;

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
    runtimes: Arc<RuntimeRules>,
}

impl CatalogSnapshot {
    pub fn new(
        id: SnapshotId,
        revision: CatalogRevision,
        source: CatalogSource,
        runtimes: Arc<RuntimeRules>,
    ) -> Self {
        Self {
            id,
            revision,
            source,
            runtimes,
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

    pub fn runtimes(&self) -> &RuntimeRules {
        &self.runtimes
    }
}
