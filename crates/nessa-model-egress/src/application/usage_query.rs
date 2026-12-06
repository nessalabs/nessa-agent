use async_trait::async_trait;

use crate::application::{EgressStoreError, PayerDays};
use crate::domain::{CostMicros, UtcDay};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageWindow {
    pub organization: String,
    pub from_ms: u64,
    pub to_ms: u64,
    pub payers: Vec<PayerDays>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UsageGrouping {
    Organization,
    Team,
    Person { team: Option<String> },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UsageTotal {
    pub key: String,
    pub cost: CostMicros,
    pub requests: u64,
    pub turns: u64,
    pub conversations: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageTotals {
    pub rows: Vec<UsageTotal>,
    pub total: UsageTotal,
    pub as_of_ms: u64,
    pub reconciled_through: Option<UtcDay>,
    pub unattributed: CostMicros,
}

#[async_trait]
pub trait UsageQuery: Send + Sync + 'static {
    async fn summary(
        &self,
        window: &UsageWindow,
        by: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError>;
}
