use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_key::application::Holding;
use nessa_account_key::infrastructure::cloud::{CallsWithPass, CloudCalls};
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

const STAYS_FRESH: Duration = Duration::from_secs(5 * 60);
const ASKS_AGAIN_AFTER: Duration = Duration::from_secs(20);
const WAITS_FOR_THE_ANSWER: Duration = Duration::from_secs(3);

#[derive(Clone)]
struct Record {
    is_free: bool,
    username: Option<String>,
    needs_username: bool,
}

impl Record {
    fn unread() -> Self {
        Self {
            is_free: true,
            username: None,
            needs_username: false,
        }
    }
}

#[derive(Clone)]
struct Known {
    sign_in: u64,
    asked: Instant,
    record: Option<Record>,
}

impl Known {
    fn is_fresh(&self) -> bool {
        let is_whole = self.record.as_ref().is_some_and(|it| it.username.is_some());
        let stays = if is_whole {
            STAYS_FRESH
        } else {
            ASKS_AGAIN_AFTER
        };
        let needs_username = self.record.as_ref().is_some_and(|it| it.needs_username);
        !needs_username && self.asked.elapsed() < stays
    }
}

pub struct SignedInAccounts {
    connections: HeldConnections,
    calls: CloudCalls,
    records: Arc<dyn UsageService>,
    known: Mutex<Option<Known>>,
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
            known: Mutex::default(),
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

    async fn record(&self, holding: &Arc<Holding>) -> Record {
        let sign_in = holding.pass().number();
        let known = {
            let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
            known.clone().filter(|known| known.sign_in == sign_in)
        };
        if let Some(known) = known.as_ref().filter(|known| known.is_fresh()) {
            return known.record.clone().unwrap_or_else(Record::unread);
        }
        let asking = self.records.account(holding);
        let read = timeout(WAITS_FOR_THE_ANSWER, asking).await;
        let read = read.ok().and_then(Result::ok).map(|account| Record {
            is_free: account.plan == Plan::Free,
            username: account.username,
            needs_username: account.needs_username,
        });
        let record = read.or(known.and_then(|known| known.record));
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) = Some(Known {
            sign_in,
            asked: now(),
            record: record.clone(),
        });
        record.unwrap_or_else(Record::unread)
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
        let record = self.accounts.record(&holding).await;
        let account = Account {
            id: calls.pass().session().account.clone(),
            username: record.username,
            needs_username: record.needs_username,
            badge: record.is_free,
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
