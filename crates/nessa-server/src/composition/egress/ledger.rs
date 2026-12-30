use std::sync::Arc;

use nessa_model_egress::application::{
    AccountsAt, BudgetRefusal, CostLimitStore, DayRecorded, EgressStoreError, LimitApplied,
    PayerDays, ProviderDays, RowPage, RowQuery, TurnRevocations, UsageGrouping, UsageQuery,
    UsageRead, UsageTotals, UsageWindow,
};
use nessa_model_egress::domain::{
    BudgetScope, CostLimitChange, CostMicros, LimitActor, LimitPeriod, LimitsAt, RunRef, UtcDay,
};
use nessa_model_egress::infrastructure::usage_reports::FileReportAccounts;
use nessa_model_egress::infrastructure::Ledger;

use super::Place;

pub(super) struct LedgerOnUse {
    pub(super) place: Place,
    pub(super) opened: tokio::sync::Mutex<Option<Arc<Ledger>>>,
}

impl LedgerOnUse {
    async fn ledger(&self) -> Result<Arc<Ledger>, EgressStoreError> {
        let mut opened = self.opened.lock().await;
        if let Some(ledger) = opened.as_ref() {
            return Ok(Arc::clone(ledger));
        }
        let ledger = Arc::new(
            self.place
                .ledger()
                .await
                .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?,
        );
        *opened = Some(Arc::clone(&ledger));
        Ok(ledger)
    }
}

#[async_trait::async_trait]
impl CostLimitStore for LedgerOnUse {
    async fn list(&self) -> Result<LimitsAt, EgressStoreError> {
        self.ledger().await?.list().await
    }

    async fn changes(&self) -> Result<Vec<CostLimitChange>, EgressStoreError> {
        self.ledger().await?.changes().await
    }

    async fn put(
        &self,
        request: &str,
        expected: u64,
        scope: &BudgetScope,
        period: LimitPeriod,
        limit: CostMicros,
        actor: &LimitActor,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.ledger()
            .await?
            .put(request, expected, scope, period, limit, actor)
            .await
    }

    async fn remove(
        &self,
        request: &str,
        expected: u64,
        scope: &BudgetScope,
        period: LimitPeriod,
        actor: &LimitActor,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.ledger()
            .await?
            .remove(request, expected, scope, period, actor)
            .await
    }

    async fn replayed(
        &self,
        request: &str,
        fingerprint: &str,
    ) -> Result<Option<LimitApplied>, EgressStoreError> {
        self.ledger().await?.replayed(request, fingerprint).await
    }
}

#[async_trait::async_trait]
impl TurnRevocations for LedgerOnUse {
    async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError> {
        self.ledger().await?.revoke(run).await
    }

    async fn refusal(
        &self,
        store: &nessa_deployment::StoreIncarnation,
        conversation: &str,
        turn: &str,
    ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
        self.ledger()
            .await?
            .refusal(store, conversation, turn)
            .await
    }
}

#[async_trait::async_trait]
impl ProviderDays for LedgerOnUse {
    async fn last_day(&self, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError> {
        self.ledger().await?.last_day(days).await
    }

    async fn first_day(
        &self,
        days: &PayerDays,
        proposed: UtcDay,
    ) -> Result<UtcDay, EgressStoreError> {
        self.ledger().await?.first_day(days, proposed).await
    }

    async fn record(
        &self,
        days: &PayerDays,
        day: UtcDay,
        provider: CostMicros,
    ) -> Result<DayRecorded, EgressStoreError> {
        self.ledger().await?.record(days, day, provider).await
    }
}

#[async_trait::async_trait]
impl UsageQuery for LedgerOnUse {
    async fn summary(
        &self,
        window: &UsageWindow,
        by: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError> {
        let reports = FileReportAccounts::new(self.place.report_accounts());
        let payers = match reports.read().await {
            Ok(file) => file.map_or_else(Vec::new, |file| file.accounts),
            Err(error) => {
                tracing::warn!(%error, "the report accounts file could not be read");
                Vec::new()
            }
        };
        let window = UsageWindow {
            payers: payers
                .into_iter()
                .map(|account| PayerDays {
                    organization: window.organization.clone(),
                    payer_kind: account.payer_kind,
                    payer_group: account.payer_group,
                    provider: account.access.provider,
                })
                .collect(),
            ..window.clone()
        };
        self.ledger().await?.summary(&window, by).await
    }
}

#[async_trait::async_trait]
impl UsageRead for LedgerOnUse {
    async fn rows(&self, query: &RowQuery) -> Result<RowPage, EgressStoreError> {
        self.ledger().await?.rows(query).await
    }

    async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
        self.ledger().await?.accounts().await
    }

    async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
        self.ledger().await?.spend().await
    }
}
