use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::application::SignedIn;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::ArtifactStore;
use nessa_cloud_contract::{PageKind, PageRole};
use nessa_publish::{
    application::{Caller, KeptUp, Ledger, LedgerUnavailable, Pages},
    domain::PageRecord,
};
use nessa_publish_core::pace;
use nessa_telemetry::Run;
use nessa_timer::clock::{self, Instant};
use tokio::sync::watch;

const SETTLES: Duration = Duration::from_secs(2);
const LOOKS_AGAIN: Duration = Duration::from_secs(60);
const LONGEST_REST: Duration = Duration::from_secs(2 * 60 * 60);
const MOST_DOUBLINGS: u32 = 7;
const DAY: Duration = Duration::from_millis(pace::DAY_MS);
const FOLLOWS: &str = "page-follows-document";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub organization: String,
    pub newest: u32,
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
            newest: artifact.newest.number,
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
}

struct Failed {
    version: u32,
    times: u32,
    until: Instant,
}

#[derive(Default)]
struct Kept {
    account: Option<String>,
    settled: HashMap<String, u32>,
    failed: HashMap<String, Failed>,
    sent: Vec<Instant>,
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

    fn may_send(&mut self) -> bool {
        let now = clock::now();
        self.sent.retain(|at| now - *at < DAY);
        let since = self.sent.last().map_or(u64::MAX, |last| {
            u64::try_from((now - *last).as_millis()).unwrap_or(u64::MAX)
        });
        pace::wait_ms(self.sent.len(), since) == 0
    }

    fn rests(&self, page: &str, version: u32) -> bool {
        self.failed
            .get(page)
            .is_some_and(|failed| failed.version == version && clock::now() < failed.until)
    }

    fn settle(&mut self, page: &str, version: u32) {
        self.failed.remove(page);
        self.settled.insert(page.to_owned(), version);
    }

    fn fail(&mut self, page: &str, version: u32) {
        let before = self.failed.get(page);
        let times = before
            .filter(|failed| failed.version == version)
            .map_or(0, |failed| failed.times + 1);
        let rest = LOOKS_AGAIN * 2_u32.pow(times.min(MOST_DOUBLINGS));
        self.failed.insert(
            page.to_owned(),
            Failed {
                version,
                times,
                until: clock::now() + rest.min(LONGEST_REST),
            },
        );
    }
}

impl PagesFollow {
    pub async fn run(self) {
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
        let mut is_done = true;
        for record in self.ledger.pages(&account).await? {
            if record.role == PageRole::Owner && record.kind == PageKind::Doc {
                is_done &= self.keep_up(kept, &record).await?;
            }
        }
        Ok(is_done)
    }

    async fn keep_up(
        &self,
        kept: &mut Kept,
        record: &PageRecord,
    ) -> Result<bool, LedgerUnavailable> {
        let page = record.page.as_str();
        let Some(Written {
            organization,
            newest,
        }) = self.docs.written(&record.artifact).await?
        else {
            return Ok(true);
        };
        if kept.settled.get(page).is_some_and(|last| *last >= newest) {
            return Ok(true);
        }
        if kept.rests(page, newest) || !kept.may_send() {
            return Ok(false);
        }
        let caller = Caller {
            organization,
            principal: record.owner.clone(),
            credential: FOLLOWS.to_owned(),
            agent: None,
        };
        match self.pages.keep_up(&caller, record, newest).await {
            Ok(KeptUp::Published) => {
                kept.sent.push(clock::now());
                kept.settle(page, newest);
                Ok(true)
            }
            Ok(KeptUp::Already) => {
                kept.settle(page, newest);
                Ok(true)
            }
            Ok(KeptUp::NotFollowing) => Ok(false),
            Err(problem) => {
                tracing::warn!(
                    page,
                    version = newest,
                    cause = problem.cause(),
                    "a page was not brought up to its document"
                );
                kept.fail(page, newest);
                Ok(false)
            }
        }
    }
}
