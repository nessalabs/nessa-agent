use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_key::infrastructure::cloud::{CallsWithPass, CloudCalls};
use nessa_account_key::application::Holding;
use nessa_builders::infrastructure::{OneSignIn, WirePages};
use nessa_publish::{
    application::{Account, AccountProblem, Accounts, Session},
    infrastructure::CloudPages,
};

use nessa_cloud_contract::Plan;
use nessa_timer::clock::{now, timeout, Instant};

use crate::nessa_cloud::{
    application::{CloudError, HeldConnections},
    builders::BuildersGate,
    usage::UsageService,
};

const PLAN_STAYS_FRESH: Duration = Duration::from_secs(5 * 60);
const ASKS_FOR_THE_PLAN: Duration = Duration::from_secs(3);

struct KnownPlan {
    sign_in: u64,
    asked: Instant,
    plan: Option<Plan>,
}

pub struct SignedInAccounts {
    connections: HeldConnections,
    calls: CloudCalls,
    records: Arc<dyn UsageService>,
    plan: Mutex<Option<KnownPlan>>,
}

impl SignedInAccounts {
    pub fn new(
        connections: HeldConnections,
        calls: CloudCalls,
        records: Arc<dyn UsageService>,
    ) -> Self {
        Self {
            connections,
            calls,
            records,
            plan: Mutex::default(),
        }
    }

    async fn holds(&self) -> Result<Arc<Holding>, AccountProblem> {
        let held = self.connections.holds().await;
        held.map_err(|problem| match problem {
                CloudError::VaultLocked => AccountProblem::Locked,
                _ => AccountProblem::Unavailable,
            })?
            .ok_or(AccountProblem::NotConnected)
    }

    async fn is_free(&self, holding: &Arc<Holding>) -> bool {
        let sign_in = holding.pass().number();
        let known = {
            let known = self.plan.lock().unwrap_or_else(PoisonError::into_inner);
            let known = known.as_ref().filter(|known| known.sign_in == sign_in);
            known.map(|known| (known.plan, known.asked.elapsed() < PLAN_STAYS_FRESH))
        };
        if let Some((plan, true)) = known {
            return plan.is_none_or(|plan| plan == Plan::Free);
        }
        let asking = self.records.account(holding);
        let read = timeout(ASKS_FOR_THE_PLAN, asking).await;
        let read = read.ok().and_then(Result::ok).map(|account| account.plan);
        let plan = read.or(known.and_then(|(plan, _)| plan));
        *self.plan.lock().unwrap_or_else(PoisonError::into_inner) = Some(KnownPlan {
            sign_in,
            asked: now(),
            plan,
        });
        plan.is_none_or(|plan| plan == Plan::Free)
    }

    pub(in crate::nessa_cloud) async fn calls(&self) -> Result<CallsWithPass, AccountProblem> {
        let holding = self.holds().await?;
        Ok(self.calls.with(holding.pass().clone()))
    }
}

pub struct PublishingAccounts {
    accounts: Arc<SignedInAccounts>,
    builders: Arc<BuildersGate>,
}

impl PublishingAccounts {
    pub fn new(accounts: Arc<SignedInAccounts>, builders: Arc<BuildersGate>) -> Self {
        Self { accounts, builders }
    }
}

#[async_trait]
impl Accounts for PublishingAccounts {
    async fn session(&self) -> Result<Session, AccountProblem> {
        let holding = self.accounts.holds().await?;
        let calls = self.accounts.calls.with(holding.pass().clone());
        let account = Account {
            id: calls.pass().session().account.clone(),
            username: None,
            badge: self.accounts.is_free(&holding).await,
        };
        let sign_in = OneSignIn {
            account: account.id.clone(),
            calls: Arc::new(calls.clone()),
        };
        Ok(Session {
            builders: self.builders.asking(Arc::new(WirePages::of(sign_in))),
            pages: Arc::new(CloudPages::new(calls)),
            account,
        })
    }
}
