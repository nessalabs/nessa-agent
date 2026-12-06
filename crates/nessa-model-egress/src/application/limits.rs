use async_trait::async_trait;

use super::store::EgressStoreError;
use crate::domain::{BudgetScope, CostLimit, LimitPeriod, LimitsAt};

#[async_trait]
pub trait CostLimitStore: Send + Sync + 'static {
    async fn list(&self) -> Result<LimitsAt, EgressStoreError>;
    async fn put(
        &self,
        request: &str,
        expected: u64,
        limit: &CostLimit,
    ) -> Result<LimitApplied, EgressStoreError>;
    async fn remove(
        &self,
        request: &str,
        expected: u64,
        scope: &BudgetScope,
        period: LimitPeriod,
        by: &str,
    ) -> Result<LimitApplied, EgressStoreError>;
    async fn replayed(
        &self,
        request: &str,
        fingerprint: &str,
    ) -> Result<Option<LimitApplied>, EgressStoreError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LimitApplied {
    Applied { revision: u64 },
    Stale { revision: u64 },
    Full,
    Reused,
}
