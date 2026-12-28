use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_account_key::application::{SignIn, SignIns, SignedIn, StoreProblem};
use nessa_account_key::infrastructure::stand_in::sign_in_of;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName, ArtifactSource};
use nessa_artifacts::application::{
    ArtifactOwner, ArtifactStore, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
};
use nessa_artifacts::infrastructure::{
    Faults, FaultyRecords, MemoryBytes, MemoryRecords, RecordsFault,
};
use nessa_auth_ports::{
    domain::AppNamespace, domain::GroupId, domain::OrganizationId, domain::Owner, domain::OwnerRef,
    domain::PrincipalId,
};
use nessa_cloud_client::DeviceToken;
use nessa_cloud_contract::{Mode, PageKind, PageReach, PageRole};
use nessa_docs::application::{AccessAsk, DocPorts, LiveDocs};
use nessa_docs::domain::{Author, DocId, PersonId};
use nessa_docs::infrastructure::{ArtifactVersions, YrsMerge};
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog};
use nessa_publish::application::Ledger;
use nessa_publish::domain::{PageProblem, PageRecord};
use nessa_publish::infrastructure::SqliteLedger;
use nessa_shared_docs::application::{
    AppChange, AppMoving, Bytes, Carried, Follower, KeyKeeper, LiveService, LocalNames,
    MovingProblem, NotKnown, Shared, SharedDocPorts, SharedDocs, SharedNow, SharedPages,
};
use nessa_shared_docs::domain::PageLock;
use nessa_shared_docs::stand_ins::{StandInEntropy, StandInKeys, StandInLive, StandInPeople};

use super::pages_content::{ready, settle};
use super::LedgerPages;

const PAGE: &str = "page_1";
const DOC: [u8; 16] = *b"a-shared-documen";

struct Vault(Mutex<Result<Option<&'static str>, StoreProblem>>);

#[async_trait::async_trait]
impl SignIns for Vault {
    fn generation(&self) -> Option<u64> {
        self.0.lock().unwrap().is_ok().then_some(1)
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        let account = (*self.0.lock().unwrap())?;
        Ok(account.map(|account| (1, sign_in_of(account, "device"))))
    }

    async fn keeps(&self, _: u64, _: &DeviceToken) -> Result<(), StoreProblem> {
        Ok(())
    }

    fn refused(&self, _: u64, _: &DeviceToken) {}
}

struct Nobody;

#[async_trait::async_trait]
impl LocalNames for Nobody {
    async fn name_of(&self, _: &OrganizationId, _: &Author) -> Option<String> {
        None
    }
}

struct NoApps;

#[async_trait::async_trait]
impl AppMoving for NoApps {
    fn most_given_bytes(&self) -> usize {
        0
    }

    async fn moved(
        &self,
        _: Option<Bytes>,
        _: Vec<AppChange>,
        _: bool,
    ) -> Result<Bytes, MovingProblem> {
        Err(MovingProblem::NotMoved)
    }
}

struct Gateway {
    vault: Arc<Vault>,
    ledger: Arc<SqliteLedger>,
    artifacts: ArtifactStore,
    faults: Faults<RecordsFault>,
    pages: LedgerPages,
    _folder: tempfile::TempDir,
}

fn gateway() -> Gateway {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("pages");
    nessa_local_storage::create_directory(&private).unwrap();
    let ledger = Arc::new(SqliteLedger::open(&private.join("pages.sqlite3")).unwrap());
    let faults = Faults::default();
    let records = FaultyRecords::new(Arc::<MemoryRecords>::default(), faults.clone());
    let artifacts = ArtifactStore::new(Arc::new(records), Arc::<MemoryBytes>::default());
    let vault = Arc::new(Vault(Mutex::new(Ok(Some("user_ana")))));
    Gateway {
        pages: LedgerPages {
            signed_in: Arc::new(SignedIn::new(vault.clone())),
            ledger: ledger.clone(),
            artifacts: artifacts.clone(),
        },
        vault,
        ledger,
        artifacts,
        faults,
        _folder: folder,
    }
}

impl Gateway {
    async fn written(&self, id: [u8; 16], owner: OwnerRef) -> String {
        let id = ArtifactId::from_bytes(id);
        let write = ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner: ArtifactOwner {
                    owner: Owner::new(OrganizationId::new("org").unwrap(), owner),
                    app: AppNamespace::DEFAULT,
                },
                name: ArtifactName::new("plan.md").unwrap(),
                fresh: id,
                place: nessa_artifacts::domain::Place::Top,
            },
            ask: VersionAsk::Publish,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse("text/markdown").unwrap(),
                source: ArtifactSource::Person,
                author: ActionContext::new("ana", "desktop", "publish").unwrap(),
                contributors: Vec::new(),
                recorded_at_ms: 1,
            },
        };
        self.artifacts.write(b"plan".to_vec(), write).await.unwrap();
        id.to_string()
    }

    fn sign_in_is(&self, now: Result<Option<&'static str>, StoreProblem>) {
        *self.vault.0.lock().unwrap() = now;
        self.pages.signed_in.changes();
    }

    fn documents(&self, artifact: &str, live: &StandInLive, keys: &StandInKeys) -> SharedDocs {
        let access = MemoryAccess::default();
        let doc = DocId::new(artifact);
        access.allow(&doc, &PersonId::new("ana"), Some(AccessAsk::Write));
        SharedDocs::new(SharedDocPorts {
            live: Arc::new(live.clone()),
            keys: Arc::new(keys.clone()),
            docs: Arc::new(LiveDocs::new(DocPorts {
                merge: Arc::new(YrsMerge),
                log: Arc::new(MemoryDocLog::default()),
                versions: Arc::new(ArtifactVersions::new(self.artifacts.clone())),
                access: Arc::new(access),
                clock: Arc::new(ManualClock::default()),
                document_bytes: 1 << 20,
            })),
            names: Arc::new(Nobody),
            moving: Arc::new(NoApps),
            entropy: Arc::new(StandInEntropy::default()),
        })
    }

    async fn recorded(&self, page: &PageRecord) {
        self.ledger.save_page("user_ana", page).await.unwrap();
    }
}

fn ana() -> OwnerRef {
    OwnerRef::Person(PrincipalId::new("ana").unwrap())
}

fn record(page: &str, artifact: &str, kind: PageKind, reach: PageReach) -> PageRecord {
    PageRecord {
        page: page.into(),
        artifact: artifact.into(),
        owner: "ana".into(),
        kind,
        reach,
        name: None,
        was_public: reach == PageReach::Public,
        moving: None,
        chosen_by: "request".into(),
        role: PageRole::Owner,
    }
}

#[tokio::test]
async fn spec_shareddoc_017_the_kept_pages_say_what_is_carried() {
    let gateway = gateway();
    let plan = gateway.written(DOC, ana()).await;
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    let team = gateway.written(*b"the-teams-docume", team).await;
    let gone = ArtifactId::from_bytes(*b"a-deleted-docume").to_string();
    let open = ArtifactId::from_bytes(*b"an-open-one-gone").to_string();
    let other = gateway.written(*b"somebody-elses-d", ana()).await;
    let mut changes = gateway.pages.changes();
    changes.borrow_and_update();
    for page in [
        record("page_app", "planner", PageKind::App, PageReach::Public),
        record("page_doc", &plan, PageKind::Doc, PageReach::Private),
        record("page_gone", &gone, PageKind::Doc, PageReach::Private),
        record("page_open", &open, PageKind::Doc, PageReach::Public),
        record("page_team", &team, PageKind::Doc, PageReach::Private),
        PageRecord {
            role: PageRole::Edit,
            ..record("page_other", &other, PageKind::Doc, PageReach::Private)
        },
    ] {
        gateway.recorded(&page).await;
    }
    assert!(changes.has_changed().unwrap());
    let now = gateway.pages.shared().await.unwrap();
    let mut without = now.private_without_content.clone();
    without.sort();
    assert_eq!(without, ["page_gone"]);
    let mut carried: Vec<&str> = now.carried.iter().map(Shared::page).collect();
    carried.sort_unstable();
    assert_eq!(carried, ["page_app", "page_doc", "page_team"]);
    let doc = now.carried.iter().find_map(|one| match one {
        Shared::Doc(doc) if doc.page == "page_doc" => Some(doc),
        _ => None,
    });
    let doc = doc.unwrap();
    assert_eq!(doc.doc, DocId::new(plan));
    assert_eq!(doc.owner.author.person, PersonId::new("ana"));
    assert_eq!(doc.owner.organization.as_str(), "org");
    assert_eq!((doc.lock, doc.was_public), (PageLock::RoomKey, false));
}

#[tokio::test]
async fn spec_shareddoc_017_not_known_is_never_nothing() {
    let gateway = gateway();
    let plan = gateway.written(DOC, ana()).await;
    let page = record(PAGE, &plan, PageKind::Doc, PageReach::Private);
    gateway.recorded(&page).await;
    gateway.faults.next(RecordsFault::Offline);
    assert_eq!(gateway.pages.shared().await, Err(NotKnown));
    assert_eq!(gateway.pages.shared().await.unwrap().carried.len(), 1);
    gateway.pages.signed_in.ends().await;
    assert_eq!(
        gateway.pages.shared().await,
        Err(NotKnown),
        "while signing out"
    );
    gateway.sign_in_is(Err(StoreProblem::Locked));
    assert_eq!(gateway.pages.shared().await, Err(NotKnown));
    gateway.sign_in_is(Ok(Some("user_kai")));
    assert_eq!(gateway.pages.shared().await, Ok(SharedNow::default()));
}

async fn becomes(docs: &SharedDocs, wanted: impl Fn(Option<Carried>) -> bool) {
    for _ in 0..1_000 {
        if wanted(docs.status(PAGE).map(|status| *status.borrow())) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("still {:?}", docs.status(PAGE));
}

async fn in_step(docs: &SharedDocs) {
    becomes(docs, |status| status == Some(Carried::InStep)).await;
}

#[tokio::test]
async fn spec_shareddoc_017_signing_out_ends_the_sharing() {
    let gateway = gateway();
    let plan = gateway.written(DOC, ana()).await;
    let page = record(PAGE, &plan, PageKind::Doc, PageReach::Public);
    gateway.recorded(&page).await;
    let live = StandInLive::new("user_ana");
    live.publish(PAGE, Mode::Public);
    let keys = StandInKeys::default();
    let docs = Arc::new(gateway.documents(&plan, &live, &keys));
    let people = Arc::new(StandInPeople::default());
    let keeper = KeyKeeper::new(Arc::new(live), Arc::new(keys), people);
    let pages = Arc::new(gateway.pages.clone());
    let follower = Arc::new(Follower::new(pages, docs.clone(), Arc::new(keeper)));
    let running = follower.clone();
    let running = tokio::spawn(async move { running.run().await });
    in_step(&docs).await;

    gateway.sign_in_is(Err(StoreProblem::Locked));
    follower.people_changed();
    tokio::time::sleep(Duration::from_millis(100)).await;
    in_step(&docs).await;

    gateway.sign_in_is(Ok(None));
    follower.people_changed();
    becomes(&docs, |status| status.is_none()).await;

    gateway.sign_in_is(Ok(Some("user_ana")));
    follower.people_changed();
    in_step(&docs).await;
    running.abort();
}

#[tokio::test]
async fn spec_shareddoc_017_a_switch_moves_the_document_of_the_kept_page() {
    let gateway = gateway();
    let plan = gateway.written(DOC, ana()).await;
    let live = StandInLive::new("user_ana");
    live.publish(PAGE, Mode::Public);
    let docs = gateway.documents(&plan, &live, &StandInKeys::default());
    let public = record(PAGE, &plan, PageKind::Doc, PageReach::Public);
    settle(&docs, &gateway.pages, &public).await.unwrap();
    let room = live.change_mode(PAGE, Mode::Private);
    let private = PageRecord {
        reach: PageReach::Private,
        ..public.clone()
    };
    settle(&docs, &gateway.pages, &private).await.unwrap();
    let page = live.page(PAGE).await.unwrap();
    assert_eq!((page.room, page.mode), (room, Mode::Private));
    assert!(page.key.is_some());
    in_step(&docs).await;

    let gone = ArtifactId::from_bytes(*b"a-deleted-docume").to_string();
    let gone = record(PAGE, &gone, PageKind::Doc, PageReach::Private);
    assert_eq!(
        ready(&gateway.pages, &gone).await,
        Err(PageProblem::ArtifactNotFound)
    );
    assert_eq!(ready(&gateway.pages, &private).await, Ok(()));
    assert_eq!(
        settle(&docs, &gateway.pages, &gone).await,
        Err(PageProblem::ArtifactNotFound)
    );
    gateway.faults.next(RecordsFault::Offline);
    assert_eq!(
        settle(&docs, &gateway.pages, &private).await,
        Err(PageProblem::StorageUnavailable)
    );
}
