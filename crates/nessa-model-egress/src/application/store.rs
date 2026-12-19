use async_trait::async_trait;
use nessa_agent_launch::protocol::{OriginKind, Payer, TurnAccounts};
use nessa_agent_launch::spec::EgressProvider;
use nessa_deployment_core::StoreIncarnation;

use crate::domain::{
    Admission, BudgetScope, CostMicros, LedgerOutcome, LedgerRow, LimitPeriod, PeriodKey,
    RequestId, RunRef, TokenUsage,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attribution {
    pub organization: String,
    pub owning_group: String,
    pub initiator: String,
    pub origin_kind: OriginKind,
    pub payer: Payer,
    pub provider: EgressProvider,
    pub model: String,
    pub price_version: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Held {
    Holding { until_ms: u64 },
    Busy { until_ms: u64 },
    Lapsed,
}

pub const MAX_PROVIDER_REQUEST_ID_BYTES: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowEnd {
    pub outcome: LedgerOutcome,
    pub usage: Option<TokenUsage>,
    pub cost: CostMicros,
    pub reserved: CostMicros,
    pub provider_request_id: Option<String>,
}

impl Attribution {
    pub fn row(&self, request_id: RequestId, run: &RunRef, end: RowEnd) -> LedgerRow {
        let RowEnd {
            outcome,
            usage,
            cost,
            reserved,
            provider_request_id,
        } = end;
        LedgerRow {
            request_id,
            run: run.clone(),
            provider_request_id: provider_request_id
                .filter(|id| (1..=MAX_PROVIDER_REQUEST_ID_BYTES).contains(&id.len())),
            organization: self.organization.clone(),
            owning_group: self.owning_group.clone(),
            initiator: self.initiator.clone(),
            origin_kind: self.origin_kind,
            payer: self.payer.clone(),
            provider: self.provider,
            model: self.model.clone(),
            usage,
            cost,
            reserved,
            price_version: self.price_version.clone(),
            outcome,
            admitted_at_ms: 0,
            settled_at_ms: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmitRequest {
    pub request: RequestId,
    pub run: RunRef,
    pub accounts: TurnAccounts,
    pub reserve: CostMicros,
    pub attribution: Attribution,
}

impl AdmitRequest {
    pub fn scopes(&self) -> Vec<BudgetScope> {
        let mut scopes = vec![BudgetScope::Organization];
        if let Some(team) = &self.accounts.team {
            scopes.push(BudgetScope::Team(team.clone()));
        }
        scopes.push(BudgetScope::Person(self.accounts.person.clone()));
        scopes
    }
}

#[async_trait]
pub trait UsageRead: Send + Sync + 'static {
    async fn rows(&self, query: &RowQuery) -> Result<RowPage, EgressStoreError>;
    async fn accounts(&self) -> Result<AccountsAt, EgressStoreError>;
    async fn spend(&self) -> Result<AccountsAt, EgressStoreError>;
}

#[async_trait]
pub trait EgressStore: UsageRead {
    async fn admit(&self, request: &AdmitRequest) -> Result<Admission, EgressStoreError>;
    async fn settle(&self, row: &LedgerRow) -> Result<(), EgressStoreError>;
    async fn hold(&self, ttl_ms: u64) -> Result<Held, EgressStoreError>;
    async fn revoked(&self, run: &RunRef) -> Result<bool, EgressStoreError>;
    async fn reconcile(&self) -> Result<u64, EgressStoreError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountSpend {
    pub scope: BudgetScope,
    pub period: PeriodKey,
    pub settled: CostMicros,
    pub reserved: CostMicros,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountsAt {
    pub now_ms: u64,
    pub accounts: Vec<AccountSpend>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowQuery {
    pub from_ms: u64,
    pub to_ms: u64,
    pub conversation: Option<String>,
    pub owning_group: Option<String>,
    pub organization: Option<String>,
    pub cursor: Option<String>,
    pub limit: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowPage {
    pub rows: Vec<LedgerRow>,
    pub next: Option<String>,
}

#[async_trait]
pub trait TurnRevocations: Send + Sync + 'static {
    async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError>;
    async fn refusal(
        &self,
        store: &StoreIncarnation,
        conversation: &str,
        turn: &str,
    ) -> Result<Option<BudgetRefusal>, EgressStoreError>;
}

#[async_trait]
pub trait BudgetRefusalWatch: Send + Sync + 'static {
    async fn refused(&self, conversation: &str, turn: &str, refusal: &BudgetRefusal);
}

pub struct NoRefusalWatch;

#[async_trait]
impl BudgetRefusalWatch for NoRefusalWatch {
    async fn refused(&self, _conversation: &str, _turn: &str, _refusal: &BudgetRefusal) {}
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetRefusal {
    pub scope: BudgetScope,
    pub period: LimitPeriod,
    pub period_end_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EgressStoreError {
    Unavailable(String),
    Corrupt(String),
    NotHolder,
}

impl std::fmt::Display for EgressStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(error) => {
                write!(formatter, "the egress store is unavailable: {error}")
            }
            Self::Corrupt(error) => write!(formatter, "the egress store is corrupt: {error}"),
            Self::NotHolder => formatter.write_str("another egress process holds this ledger"),
        }
    }
}

impl std::error::Error for EgressStoreError {}
