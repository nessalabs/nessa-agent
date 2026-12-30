use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::application::Holding;
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_builders::{
    application::Pages as BuildersPages,
    domain::PagesProblem,
    infrastructure::{OneSignIn, WirePages},
};
use nessa_publish::{
    application::{Account, AccountProblem, Accounts, Session},
    infrastructure::CloudPages,
};

use nessa_cloud_contract::Plan;
use nessa_timer::clock::{now, timeout, Instant};

use super::following::{DaysPublishes, PublishesToday};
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
        !needs_username && now() - self.asked < stays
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

    async fn account(&self, holding: &Arc<Holding>) -> Account {
        let record = self.record(holding).await;
        Account {
            id: holding.pass().session().account.clone(),
            username: record.username,
            needs_username: record.needs_username,
            badge: record.is_free,
        }
    }
}

#[async_trait]
impl PublishesToday for SignedInAccounts {
    async fn today(&self) -> Option<DaysPublishes> {
        let holding = self.holds().await.ok()?;
        let asking = self.records.account(&holding);
        let account = timeout(WAITS_FOR_THE_ANSWER, asking).await.ok()?.ok()?;
        Some(DaysPublishes {
            used: account.used.publishes_today,
            most: account.guards.publishes_per_day,
        })
    }
}

pub struct PublishingAccounts {
    accounts: Arc<SignedInAccounts>,
    builders: Arc<BuildersGate>,
}

pub struct Opened {
    pub pages: Arc<dyn BuildersPages>,
    pub session: Result<Session, AccountProblem>,
}

impl PublishingAccounts {
    pub fn new(accounts: Arc<SignedInAccounts>, builders: Arc<BuildersGate>) -> Self {
        Self { accounts, builders }
    }

    pub async fn open(&self) -> Opened {
        let holding = self.accounts.holds().await;
        let calls = holding
            .as_ref()
            .map(|holding| self.accounts.calls.with(holding.pass().clone()));
        let one_sign_in = calls.as_ref().map(|calls| OneSignIn {
            account: calls.pass().session().account.clone(),
            calls: Arc::new(calls.clone()),
        });
        let pages: Arc<dyn BuildersPages> = Arc::new(WirePages::of(one_sign_in.map_err(
            |problem| match problem {
                AccountProblem::Locked => PagesProblem::Locked,
                AccountProblem::NotConnected => PagesProblem::NotConnected,
                AccountProblem::Unavailable => PagesProblem::Unavailable,
            },
        )));
        let session = match (holding.as_ref(), calls) {
            (Ok(holding), Ok(calls)) => Ok(Session {
                account: self.accounts.account(holding).await,
                builders: self.builders.asking(pages.clone()),
                pages: Arc::new(CloudPages::new(calls)),
            }),
            (Err(problem), _) | (_, Err(problem)) => Err(*problem),
        };
        Opened { pages, session }
    }
}

#[async_trait]
impl Accounts for PublishingAccounts {
    async fn session(&self) -> Result<Session, AccountProblem> {
        self.open().await.session
    }
}
