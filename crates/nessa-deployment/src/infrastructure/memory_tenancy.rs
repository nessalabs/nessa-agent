use crate::application::{
    decide, OrgTenancy, Revision, TenancyApplied, TenancyError, TenancyStore,
};
use crate::DeploymentId;
use async_trait::async_trait;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
};

#[derive(Clone, Default)]
pub struct MemoryTenancy {
    rows: Arc<Mutex<BTreeMap<DeploymentId, OrgTenancy>>>,
}

impl MemoryTenancy {
    pub fn new() -> Self {
        Self::default()
    }

    fn rows(&self) -> MutexGuard<'_, BTreeMap<DeploymentId, OrgTenancy>> {
        self.rows
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[async_trait]
impl TenancyStore for MemoryTenancy {
    async fn read(&self, deployment: &DeploymentId) -> Result<Option<OrgTenancy>, TenancyError> {
        Ok(self.rows().get(deployment).cloned())
    }

    async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError> {
        Ok(self.rows().values().cloned().collect())
    }

    async fn put(
        &self,
        expected: Option<Revision>,
        next: OrgTenancy,
    ) -> Result<TenancyApplied, TenancyError> {
        let mut rows = self.rows();
        let applied = decide(rows.get(&next.deployment), expected, &next);
        if let TenancyApplied::Committed(revision) = applied {
            rows.insert(next.deployment.clone(), OrgTenancy { revision, ..next });
        }
        Ok(applied)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::contract_tests::{tenancy_contract, tenancy_replay};

    #[tokio::test]
    async fn the_memory_tenancy_keeps_the_contract() {
        let store = MemoryTenancy::new();
        tenancy_contract(&store, &store.clone()).await;
    }

    #[tokio::test]
    async fn the_memory_tenancy_agrees_with_the_rule_on_random_puts() {
        for seed in 1..=64 {
            let store = MemoryTenancy::new();
            tenancy_replay(&store, &store.clone(), seed, 200).await;
        }
    }
}
