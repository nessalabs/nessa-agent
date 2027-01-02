use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::application::SignedIn;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::ArtifactStore;
use nessa_cloud_contract::{PageKind, PageRole};
use nessa_publish::{
    application::{By, Caller, KeptUp, Ledger, LedgerUnavailable, Newest, Pages},
    domain::PageRecord,
};
use nessa_publish_core::pace;
use nessa_telemetry::Run;
use nessa_timer::again::contained;
use nessa_timer::clock::{self, Instant};
use tokio::sync::watch;

const SETTLES: Duration = Duration::from_secs(2);
const LOOKS_AGAIN: Duration = Duration::from_secs(60);
const LONGEST_REST: Duration = Duration::from_secs(2 * 60 * 60);
const MOST_DOUBLINGS: u32 = 7;
const NOT_SHOWN_RESTS: Duration = Duration::from_secs(10 * 60);
const LONGEST_PACE_LOOK: Duration = Duration::from_secs(10 * 60);
const FOLLOWS: &str = "page-follows-document";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub organization: String,
    pub newest: Newest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaysPublishes {
    pub used: u64,
    pub most: u64,
}

#[async_trait]
pub trait PublishesToday: Send + Sync {
    async fn today(&self) -> Option<DaysPublishes>;
}

#[async_trait]
pub trait WrittenDocs: Send + Sync {
    async fn written(&self, artifact: &str) -> Result<Option<Written>, LedgerUnavailable>;

    fn changes(&self) -> watch::Receiver<u64>;
}

#[async_trait]
impl WrittenDocs for ArtifactStore {
    async fn written(&self, artifact: &str) -> Result<Option<Written>, LedgerUnavailable> {
        let Some(id) = ArtifactId::read(artifact) else {
            return Ok(None);
        };
        let artifact = self.artifact(id).await.map_err(|_| LedgerUnavailable)?;
        Ok(artifact.map(|artifact| Written {
            organization: artifact.owner.owner.organization().as_str().to_owned(),
            newest: Newest {
                version: artifact.newest.number,
                saved_at_ms: artifact.newest.recorded_at_ms,
            },
        }))
    }

    fn changes(&self) -> watch::Receiver<u64> {
        ArtifactStore::changes(self)
    }
}

pub struct PagesFollow {
    pub pages: Arc<Pages>,
    pub ledger: Arc<dyn Ledger>,
    pub docs: Arc<dyn WrittenDocs>,
    pub signed_in: Arc<SignedIn>,
    pub publishes: Arc<dyn PublishesToday>,
}

#[derive(Default)]
struct Kept {
    account: Option<String>,
    settled: HashMap<String, u32>,
    rests: HashMap<String, Rest>,
    tried: HashMap<String, Instant>,
    last_sent: Option<Instant>,
    paced_until: Option<Instant>,
}

struct Rest {
    failures: u32,
    until: Instant,
}

impl Kept {
    fn of(&mut self, account: &str) {
        if self.account.as_deref() != Some(account) {
            *self = Self {
                account: Some(account.to_owned()),
                ..Self::default()
            };
        }
    }

    fn rests(&self, page: &str) -> bool {
        self.rests
            .get(page)
            .is_some_and(|rest| clock::now() < rest.until)
    }

    fn is_paced(&self) -> bool {
        self.paced_until.is_some_and(|until| clock::now() < until)
    }

    fn may_send(&mut self, today: Option<DaysPublishes>) -> bool {
        let since = self.last_sent.map_or(u64::MAX, |last| {
            u64::try_from((clock::now() - last).as_millis()).unwrap_or(u64::MAX)
        });
        let wait = today.map_or(LOOKS_AGAIN, |today| {
            Duration::from_millis(pace::wait_ms(today.used, today.most, since))
        });
        if wait.is_zero() {
            return true;
        }
        self.paced_until = Some(clock::now() + wait.min(LONGEST_PACE_LOOK));
        false
    }

    fn settle(&mut self, page: &str, version: u32) {
        self.rests.remove(page);
        self.settled.insert(page.to_owned(), version);
    }

    fn rest(&mut self, page: &str, failures: u32, rest: Duration) {
        let until = clock::now() + rest;
        self.rests.insert(page.to_owned(), Rest { failures, until });
    }

    fn fail(&mut self, page: &str) {
        let failures = self.rests.get(page).map_or(0, |rest| rest.failures);
        let rest = LOOKS_AGAIN * 2_u32.pow(failures.min(MOST_DOUBLINGS));
        self.rest(page, failures + 1, rest.min(LONGEST_REST));
    }
}

impl PagesFollow {
    pub async fn run(&self) {
        let mut written = self.docs.changes();
        let mut recorded = self.ledger.changes();
        let mut signed_in = self.signed_in.known_again();
        let mut kept = Kept::default();
        loop {
            written.borrow_and_update();
            recorded.borrow_and_update();
            let looked = Run::of_work("pages_follow").carry(self.look(&mut kept));
            let is_done = looked.await.unwrap_or(false);
            let go_on = tokio::select! {
                () = clock::sleep(LOOKS_AGAIN), if !is_done => true,
                changed = written.changed() => changed.is_ok(),
                changed = recorded.changed() => changed.is_ok(),
                changed = signed_in.changed() => changed.is_ok(),
            };
            if !go_on {
                return;
            }
            clock::sleep(SETTLES).await;
        }
    }

    async fn look(&self, kept: &mut Kept) -> Result<bool, LedgerUnavailable> {
        let pass = self.signed_in.pass().await.map_err(|_| LedgerUnavailable)?;
        let Some(pass) = pass else {
            return Ok(true);
        };
        let account = pass.session().account.clone();
        kept.of(&account);
        let mut records = self.ledger.pages(&account).await?;
        records.retain(|record| record.role == PageRole::Owner && record.kind == PageKind::Doc);
        records.sort_by_key(|record| kept.tried.get(&record.page).copied());
        let mut is_done = true;
        for record in &records {
            let kept_up = contained(self.keep_up(kept, record)).await;
            is_done &= kept_up.unwrap_or_else(|crash| {
                let page = record.page.as_str();
                tracing::error!(%crash, page, "keeping a page up with its document crashed");
                kept.fail(page);
                false
            });
        }
        Ok(is_done)
    }

    async fn keep_up(&self, kept: &mut Kept, record: &PageRecord) -> bool {
        let page = record.page.as_str();
        let written = match self.docs.written(&record.artifact).await {
            Ok(Some(written)) => written,
            Ok(None) => return true,
            Err(_) => {
                tracing::warn!(page, "a page's document could not be read");
                return false;
            }
        };
        let newest = written.newest;
        if kept
            .settled
            .get(page)
            .is_some_and(|last| *last >= newest.version)
        {
            return true;
        }
        if kept.is_paced() || kept.rests(page) || !self.pages.is_carried(page) {
            return false;
        }
        if !kept.may_send(self.publishes.today().await) {
            return false;
        }
        let caller = Caller {
            organization: written.organization,
            principal: record.owner.clone(),
            credential: FOLLOWS.to_owned(),
            by: By::Gateway,
        };
        kept.tried.insert(page.to_owned(), clock::now());
        match self.pages.keep_up(&caller, record, newest).await {
            Ok(KeptUp::Published) => {
                kept.last_sent = Some(clock::now());
                kept.settle(page, newest.version);
                true
            }
            Ok(KeptUp::Already) => {
                kept.settle(page, newest.version);
                true
            }
            Ok(KeptUp::NotFollowing) => {
                kept.rest(page, 0, NOT_SHOWN_RESTS);
                false
            }
            Err(problem) => {
                tracing::warn!(
                    page,
                    version = newest.version,
                    cause = problem.cause(),
                    "a page was not brought up to its document"
                );
                kept.last_sent = Some(clock::now());
                kept.fail(page);
                false
            }
        }
    }
}
