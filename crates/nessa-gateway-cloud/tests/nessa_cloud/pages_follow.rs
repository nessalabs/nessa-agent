use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::{
    application::SignedIn,
    infrastructure::stand_in::{sign_in_of, StandInSignIns},
};
use nessa_cloud_contract::{LivePage, PageOptions};
use nessa_publish::{
    application::{
        Account, AccountProblem, Accounts, ArtifactProblem, ArtifactVersion, ArtifactVersions,
        AuditRecord, AuditUnavailable, By, Caller, Follows, Ledger, LedgerUnavailable, Newest,
        PageView, Pages, PagesAudit, Publish, PublishFirst, Session, SharedContent, Want, World,
    },
    domain::{Access, Page, PageProblem, PageRecord},
    infrastructure::{
        stand_in::{Fault, JustMe, Operation, PagesStandIn},
        SqliteLedger,
    },
};
use nessa_timer::clock;
use tokio::{sync::watch, task::JoinHandle};

use crate::nessa_cloud::publish::{
    DaysPublishes, PagesFollow, PublishesToday, Written, WrittenDocs,
};

const ACCOUNT: &str = "user_1";
const HOUR: Duration = Duration::from_secs(60 * 60);

struct Doc {
    newest: watch::Sender<u64>,
}

#[async_trait]
impl WrittenDocs for Doc {
    async fn written(&self, _artifact: &str) -> Result<Option<Written>, LedgerUnavailable> {
        Ok(Some(Written {
            organization: "org_1".into(),
            newest: Newest {
                version: u32::try_from(*self.newest.borrow()).unwrap(),
                saved_at_ms: 0,
            },
        }))
    }

    fn changes(&self) -> watch::Receiver<u64> {
        self.newest.subscribe()
    }
}

#[async_trait]
impl ArtifactVersions for Doc {
    async fn version(
        &self,
        _caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<ArtifactVersion, ArtifactProblem> {
        Ok(ArtifactVersion {
            title: "Encryption test".into(),
            media_type: "text/markdown".into(),
            bytes: format!("{artifact} {version}").into_bytes(),
        })
    }

    async fn title(
        &self,
        _caller: &Caller,
        _artifact: &str,
    ) -> Result<Option<String>, ArtifactProblem> {
        Ok(Some("Encryption test".into()))
    }
}

struct Carried(Mutex<Follows>);

#[async_trait]
impl SharedContent for Carried {
    fn stays(&self, _page: &Page, _live: &LivePage) -> bool {
        false
    }

    fn follows(&self, _page: &str) -> Option<Follows> {
        Some(*self.0.lock().unwrap())
    }

    async fn ready(&self, _record: &PageRecord) -> Result<(), PageProblem> {
        Ok(())
    }

    async fn settle(&self, _session: &Session, _record: &PageRecord) -> Result<(), PageProblem> {
        Ok(())
    }

    fn live_changed(&self, _page: &str) {}
}

struct SignedAs(Session);

#[async_trait]
impl Accounts for SignedAs {
    async fn session(&self) -> Result<Session, AccountProblem> {
        Ok(self.0.clone())
    }
}

#[derive(Default)]
struct Told(Mutex<Vec<AuditRecord>>);

#[async_trait]
impl PagesAudit for Told {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

struct OfCloud(Arc<PagesStandIn>);

#[async_trait]
impl PublishesToday for OfCloud {
    async fn today(&self) -> Option<DaysPublishes> {
        Some(DaysPublishes {
            used: self.0.switches().len() as u64,
            most: 20,
        })
    }
}

struct Followed {
    doc: Arc<Doc>,
    carried: Arc<Carried>,
    cloud: Arc<PagesStandIn>,
    told: Arc<Told>,
    pages: Arc<Pages>,
    page: String,
    runs: JoinHandle<()>,
    _folder: tempfile::TempDir,
}

fn owner() -> Caller {
    Caller {
        organization: "org_1".into(),
        principal: "owner".into(),
        credential: "window".into(),
        by: By::Person,
    }
}

impl Followed {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let private = folder.path().join("pages");
        nessa_local_storage::create_directory(&private).unwrap();
        let ledger: Arc<dyn Ledger> =
            Arc::new(SqliteLedger::open(&private.join("pages.sqlite3")).unwrap());
        let cloud = Arc::new(PagesStandIn::new(ACCOUNT, Some("saurav")));
        let doc = Arc::new(Doc {
            newest: watch::Sender::new(1),
        });
        let carried = Arc::new(Carried(Mutex::new(Follows::Following)));
        let told = Arc::new(Told::default());
        let pages = Arc::new(Pages::new(World {
            accounts: Arc::new(SignedAs(Session {
                account: Account {
                    id: ACCOUNT.into(),
                    username: Some("saurav".into()),
                    needs_username: false,
                    badge: true,
                },
                pages: cloud.clone(),
                builders: Arc::new(JustMe::new(ACCOUNT)),
            })),
            artifacts: doc.clone(),
            shared: carried.clone(),
            ledger: ledger.clone(),
            audit: told.clone(),
        }));
        let first = Publish {
            request: "request_first".into(),
            artifact: "plan".into(),
            version: 1,
            note: None,
            want: Want::First(PublishFirst {
                access: Access::Private,
                options: PageOptions {
                    copies: false,
                    searchable: false,
                },
                together: true,
                anyone: None,
            }),
            shown: None,
        };
        let page = pages.publish(&owner(), &first).await.unwrap().page.page;
        let sign_ins = StandInSignIns::of(Some(sign_in_of(ACCOUNT, "device_1")));
        let follow = PagesFollow {
            pages: pages.clone(),
            ledger,
            docs: doc.clone(),
            publishes: Arc::new(OfCloud(cloud.clone())),
            signed_in: Arc::new(SignedIn::new(Arc::new(sign_ins))),
        };
        Self {
            doc,
            carried,
            cloud,
            told,
            pages,
            page,
            runs: tokio::spawn(async move { follow.run().await }),
            _folder: folder,
        }
    }

    fn typed(&self) -> u32 {
        self.doc.newest.send_modify(|newest| *newest += 1);
        u32::try_from(*self.doc.newest.borrow()).unwrap()
    }

    async fn shown(&self) -> PageView {
        self.pages.page(&owner(), &self.page).await.unwrap()
    }

    async fn shows(&self, version: u32, within: Duration) {
        let started = clock::now();
        while self.shown().await.artifact_version != Some(version) {
            assert!(started.elapsed() < within, "version {version} is not live");
            clock::sleep(Duration::from_secs(1)).await;
        }
    }
}

impl Drop for Followed {
    fn drop(&mut self) {
        self.runs.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn spec_pagepub_025_a_page_is_brought_up_to_its_document_without_a_press() {
    let followed = Followed::new().await;
    let before = followed.shown().await;
    let version = followed.typed();
    followed.shows(version, Duration::from_secs(30)).await;
    let after = followed.shown().await;
    assert_eq!(after.page.reach, before.page.reach);
    assert_eq!(after.page.address, before.page.address);
    let told = followed.told.0.lock().unwrap();
    let last = told.last().unwrap();
    assert_eq!(last.caller.principal, "owner");
    assert_eq!(last.caller.by, By::Gateway);
}

#[tokio::test(start_paused = true)]
async fn spec_pagepub_025_a_page_that_began_to_follow_again_catches_up() {
    let followed = Followed::new().await;
    *followed.carried.0.lock().unwrap() = Follows::Stopped;
    let version = followed.typed();
    clock::sleep(HOUR).await;
    assert_eq!(followed.shown().await.artifact_version, Some(1));
    *followed.carried.0.lock().unwrap() = Follows::Following;
    followed.shows(version, Duration::from_secs(120)).await;
}

#[tokio::test(start_paused = true)]
async fn spec_pagepub_025_a_failed_version_is_tried_again_and_rests_in_between() {
    let followed = Followed::new().await;
    for _ in 0..12 {
        followed.cloud.next(Operation::Switch, Fault::NeverSent);
    }
    let version = followed.typed();
    clock::sleep(Duration::from_secs(20)).await;
    assert_eq!(followed.shown().await.artifact_version, Some(1));
    followed.shows(version, 2 * HOUR).await;
}

#[tokio::test(start_paused = true)]
async fn spec_pagepub_025_newer_versions_do_not_end_the_rest_after_a_failure() {
    let followed = Followed::new().await;
    for _ in 0..1000 {
        followed.cloud.next(Operation::Switch, Fault::NeverSent);
    }
    let before = followed.told.0.lock().unwrap().len();
    for _ in 0..24 {
        followed.typed();
        clock::sleep(Duration::from_secs(5 * 60)).await;
    }
    let told = followed.told.0.lock().unwrap().len() - before;
    assert!((2..=14).contains(&told), "{told}");
}

#[tokio::test(start_paused = true)]
async fn spec_pagepub_025_typing_all_day_leaves_presses_in_the_days_limit() {
    let followed = Followed::new().await;
    for _ in 0..12 * 24 {
        followed.typed();
        clock::sleep(Duration::from_secs(5 * 60)).await;
    }
    let switched = followed.cloud.switches().len();
    assert!((12..=16).contains(&switched), "{switched}");
}
