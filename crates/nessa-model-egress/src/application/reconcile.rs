use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_launch::protocol::PayerKind;
use nessa_agent_launch::spec::EgressProvider;

use super::keys::ProviderKey;
use super::store::EgressStoreError;
use crate::domain::{CostMicros, UtcDay};

pub const DAYS_A_RUN: usize = 31;
pub const FINAL_AFTER_MS: u64 = 48 * 60 * 60 * 1000;
pub const DRIFT_ALERT_FLOOR_MICROS: i64 = 1_000_000;

#[derive(Debug)]
pub struct ReportAccess {
    pub provider: EgressProvider,
    pub key: ProviderKey,
    pub scope: String,
}

#[derive(Debug)]
pub struct ReportAccount {
    pub payer_kind: PayerKind,
    pub payer_group: String,
    pub access: ReportAccess,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProviderDay {
    pub cost: CostMicros,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReportError {
    Unavailable(String),
    Refused(u16),
    Malformed(String),
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(error) => {
                write!(formatter, "the cost report is unavailable: {error}")
            }
            Self::Refused(status) => write!(
                formatter,
                "the provider refused the cost report with {status}"
            ),
            Self::Malformed(what) => write!(formatter, "the cost report is malformed: {what}"),
        }
    }
}

#[async_trait]
pub trait ProviderUsageReport: Send + Sync + 'static {
    async fn day(
        &self,
        access: &ReportAccess,
        day: UtcDay,
    ) -> Result<Option<ProviderDay>, ReportError>;
}

#[async_trait]
pub trait ReportAccounts: Send + Sync + 'static {
    async fn accounts(&self) -> Result<Vec<ReportAccount>, EgressStoreError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayerDays {
    pub organization: String,
    pub payer_kind: PayerKind,
    pub payer_group: String,
    pub provider: EgressProvider,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DayRecord {
    pub provider: CostMicros,
    pub ledger: CostMicros,
    pub unattributed: CostMicros,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DayRecorded {
    Written(DayRecord),
    Already,
    Open,
    Ahead,
}

#[async_trait]
pub trait ProviderDays: Send + Sync + 'static {
    async fn last_day(&self, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError>;
    async fn first_day(
        &self,
        days: &PayerDays,
        proposed: UtcDay,
    ) -> Result<UtcDay, EgressStoreError>;
    async fn record(
        &self,
        days: &PayerDays,
        day: UtcDay,
        provider: CostMicros,
    ) -> Result<DayRecorded, EgressStoreError>;
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Reconciled {
    pub written: u32,
    pub waiting: u32,
    pub failed: u32,
}

pub fn drift_alerts(record: &DayRecord) -> bool {
    let drift = (record.provider.get() - record.ledger.get()).abs();
    drift > (record.provider.get() / 100).max(DRIFT_ALERT_FLOOR_MICROS)
}

pub fn first_open(now_ms: u64, final_after_ms: u64) -> UtcDay {
    UtcDay::containing(now_ms.saturating_sub(final_after_ms))
}

pub fn days_due(next: UtcDay, now_ms: u64, final_after_ms: u64) -> Vec<UtcDay> {
    let first_open = first_open(now_ms, final_after_ms);
    let mut day = next;
    let mut due = Vec::new();
    while day < first_open && due.len() < DAYS_A_RUN {
        due.push(day);
        day = day.next();
    }
    due
}

pub struct Reconciler {
    pub organization: String,
    pub accounts: Arc<dyn ReportAccounts>,
    pub reports: Arc<dyn ProviderUsageReport>,
    pub days: Arc<dyn ProviderDays>,
    pub final_after_ms: u64,
}

impl Reconciler {
    pub async fn run(&self, now_ms: u64) -> Reconciled {
        let mut done = Reconciled::default();
        let accounts = match self.accounts.accounts().await {
            Ok(accounts) => accounts,
            Err(error) => {
                tracing::warn!(%error, "the report accounts could not be read");
                done.failed += 1;
                return done;
            }
        };
        for account in accounts {
            self.account(&account, now_ms, &mut done).await;
        }
        done
    }

    async fn account(&self, account: &ReportAccount, now_ms: u64, done: &mut Reconciled) {
        let days = PayerDays {
            organization: self.organization.clone(),
            payer_kind: account.payer_kind,
            payer_group: account.payer_group.clone(),
            provider: account.access.provider,
        };
        let next = match self.days.last_day(&days).await {
            Ok(Some(last)) => Ok(last.next()),
            Ok(None) => {
                let newest = first_open(now_ms, self.final_after_ms).earlier(1);
                self.days.first_day(&days, newest).await
            }
            Err(error) => Err(error),
        };
        let next = match next {
            Ok(next) => next,
            Err(error) => {
                tracing::warn!(%error, "the reconciled days could not be read");
                done.failed += 1;
                return;
            }
        };
        for day in days_due(next, now_ms, self.final_after_ms) {
            let reported = match self.reports.day(&account.access, day).await {
                Ok(Some(reported)) => reported,
                Ok(None) => {
                    done.waiting += 1;
                    return;
                }
                Err(error) => {
                    tracing::warn!(%error, %day, provider = ?days.provider, "a provider's cost report could not be read");
                    done.failed += 1;
                    return;
                }
            };
            match self.days.record(&days, day, reported.cost).await {
                Ok(DayRecorded::Written(record)) => {
                    done.written += 1;
                    let drift = record.provider.get() - record.ledger.get();
                    if drift_alerts(&record) {
                        tracing::warn!(metric = "nessa.egress.reconcile_drift_micros", drift, alert = true, %day, provider = ?days.provider, payer = %days.payer_group, unattributed = record.unattributed.get(), "a provider's cost for a day is far from the ledger's");
                    } else {
                        tracing::info!(metric = "nessa.egress.reconcile_drift_micros", drift, alert = false, %day, provider = ?days.provider, payer = %days.payer_group, unattributed = record.unattributed.get(), "a provider's day was reconciled");
                    }
                }
                Ok(DayRecorded::Already) => {}
                Ok(DayRecorded::Open | DayRecorded::Ahead) => {
                    done.waiting += 1;
                    return;
                }
                Err(error) => {
                    tracing::warn!(%error, %day, "a reconciled day could not be written");
                    done.failed += 1;
                    return;
                }
            }
        }
    }
}
