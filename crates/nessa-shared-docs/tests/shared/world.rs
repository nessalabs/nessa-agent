use async_trait::async_trait;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId};
use nessa_cloud_contract::{KeyRef, Mode};
use nessa_docs::application::{
    AccessAsk, DocMerge, DocPorts, JoinedDoc, LiveDocs, LiveEvent, MergedDoc, Piece,
};
use nessa_docs::domain::{Author, AuthorKind, Caller, DocId, PersonId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_docs_core::edits::Splice;
use nessa_shared_docs::application::{
    Carried, LiveService, LocalNames, PageKeys, SettleProblem, SharedDoc, SharedDocPorts,
    SharedDocs,
};
use nessa_shared_docs::domain::{key_for_link, PageLock};
use nessa_shared_docs::infrastructure::{MovingLimits, ProcessAppMoving};
use nessa_shared_docs::stand_ins::{StandInEntropy, StandInKeys, StandInLive};
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;

pub const PAGE: &str = "page_1";
pub const OWNER: &str = "account_owner";
const TICK: Duration = Duration::from_millis(50);
const TICKS: usize = 200_000;

pub fn ana() -> Caller {
    Caller {
        author: Author {
            kind: AuthorKind::Person,
            person: PersonId::new("ana"),
            surface: "desktop".into(),
        },
        organization: OrganizationId::new("org").unwrap(),
        app: AppNamespace::DEFAULT,
    }
}

struct Names;

#[async_trait]
impl LocalNames for Names {
    async fn name_of(&self, _: &OrganizationId, author: &Author) -> Option<String> {
        Some(author.person.to_string())
    }
}

pub fn names() -> Arc<dyn LocalNames> {
    Arc::new(Names)
}

pub struct World {
    pub live: StandInLive,
    pub keys: StandInKeys,
    pub docs: Arc<LiveDocs>,
    pub access: MemoryAccess,
    pub shared: SharedDoc,
    pub carrying: Arc<SharedDocs>,
    pub room: String,
    pub entropy: Arc<StandInEntropy>,
    pub log: MemoryDocLog,
    doc_ports: DocPorts,
}

pub fn lock_of(mode: Mode) -> PageLock {
    match mode {
        Mode::Public => PageLock::Open,
        Mode::Private => PageLock::RoomKey,
    }
}

impl World {
    pub fn new(mode: Mode, text: &str) -> Self {
        let doc = DocId::new("doc-1");
        let log = MemoryDocLog::default();
        let versions = MemoryVersions::new(64);
        versions.publish(&doc, text);
        let access = MemoryAccess::default();
        access.allow(&doc, &PersonId::new("ana"), Some(AccessAsk::Write));
        let doc_ports = DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(log.clone()),
            versions: Arc::new(versions),
            access: Arc::new(access.clone()),
            clock: Arc::new(ManualClock::default()),
            document_bytes: 1 << 20,
        };
        let live = StandInLive::new(OWNER);
        let room = live.publish(PAGE, mode);
        let keys = StandInKeys::default();
        let docs = Arc::new(LiveDocs::new(doc_ports.clone()));
        let shared = SharedDoc {
            page: PAGE.into(),
            doc,
            owner: ana(),
            lock: lock_of(mode),
            was_public: mode == Mode::Public,
        };
        let entropy = Arc::default();
        let carrying = Arc::new(SharedDocs::new(ports(&live, &keys, &docs, &entropy)));
        Self {
            live,
            keys,
            docs,
            access,
            shared,
            carrying,
            room,
            entropy,
            log,
            doc_ports,
        }
    }

    pub async fn shared(mode: Mode, text: &str) -> Self {
        let world = Self::new(mode, text);
        world.carrying.follow(world.shared.clone(), 0);
        world.in_step().await;
        world
    }

    pub fn merge(&self) -> &dyn DocMerge {
        &*self.doc_ports.merge
    }

    pub async fn stop(&mut self) {
        self.docs = Arc::new(LiveDocs::new(self.doc_ports.clone()));
        self.carrying = Arc::new(SharedDocs::new(ports(
            &self.live,
            &self.keys,
            &self.docs,
            &self.entropy,
        )));
        self.docs.recover().await.unwrap();
    }

    pub async fn restart(&mut self) {
        self.stop().await;
        self.carrying.follow(self.shared.clone(), 0);
    }

    pub fn switch(&mut self, mode: Mode) {
        self.room = self.live.change_mode(PAGE, mode);
        self.shared.lock = lock_of(mode);
        self.shared.was_public |= mode == Mode::Public;
    }

    pub async fn open_by_link(&mut self) -> KeyRef {
        let key = KeyRef {
            key: key_for_link(PAGE, 7),
            version: 1,
        };
        self.keys.key_for(&key.key).await.unwrap();
        self.room = self.live.open_by_link(PAGE, key.clone());
        self.shared.lock = PageLock::LinkKey;
        key
    }

    pub async fn settle(&self) -> Result<(), SettleProblem> {
        self.carrying.settle(self.shared.clone()).await
    }

    pub fn status(&self) -> Carried {
        *self.carrying.status(PAGE).unwrap().borrow()
    }

    pub async fn becomes(&self, wanted: Carried) {
        for _ in 0..TICKS {
            if self.status() == wanted {
                return;
            }
            clock::sleep(TICK).await;
        }
        panic!("still {:?}, not {wanted:?}", self.status());
    }

    pub async fn in_step(&self) {
        clock::sleep(TICK).await;
        self.becomes(Carried::InStep).await;
    }

    pub async fn text(&self) -> String {
        self.docs.text(&self.shared.doc).await.unwrap()
    }

    pub async fn window(&self) -> Window {
        let joined = self.docs.join(&self.shared.doc, ana(), None).await.unwrap();
        let mut copy = self.merge().open(joined.live.writer).unwrap();
        copy.merge(&joined.change).unwrap();
        Window { copy, joined }
    }
}

fn ports(
    live: &StandInLive,
    keys: &StandInKeys,
    docs: &Arc<LiveDocs>,
    entropy: &Arc<StandInEntropy>,
) -> SharedDocPorts {
    ports_over(
        Arc::new(live.clone()),
        Arc::new(keys.clone()),
        docs,
        entropy,
    )
}

pub fn ports_over(
    live: Arc<dyn LiveService>,
    keys: Arc<dyn PageKeys>,
    docs: &Arc<LiveDocs>,
    entropy: &Arc<StandInEntropy>,
) -> SharedDocPorts {
    SharedDocPorts {
        live,
        keys,
        docs: docs.clone(),
        names: names(),
        moving: Arc::new(ProcessAppMoving::new(
            env!("CARGO_BIN_EXE_nessa-move-app-content").into(),
            MovingLimits::default(),
        )),
        entropy: entropy.clone(),
    }
}

pub struct Window {
    pub copy: Box<dyn MergedDoc>,
    pub joined: JoinedDoc,
}

impl Window {
    pub async fn splice(&mut self, docs: &LiveDocs, at: usize, delete: usize, insert: &str) {
        let splice = Splice {
            at,
            delete,
            insert: insert.into(),
        };
        if let Some(change) = self.copy.splice(&[splice]).unwrap() {
            let piece = Piece {
                at: 0,
                data: &change,
                more: false,
            };
            docs.change(&self.joined.live, piece).await.unwrap();
        }
    }

    pub async fn adds(&mut self, world: &World, text: &str) {
        self.adds_to(&world.docs, text).await;
    }

    pub async fn adds_to(&mut self, docs: &LiveDocs, text: &str) {
        self.hears().await;
        let end = self.copy.text().len();
        self.splice(docs, end, 0, text).await;
    }

    pub async fn hears(&mut self) -> Vec<LiveEvent> {
        let mut heard = Vec::new();
        loop {
            let event = tokio::select! {
                biased;
                event = self.joined.events.next() => event,
                () = tokio::task::yield_now() => None,
            };
            let Some(event) = event else {
                return heard;
            };
            if let LiveEvent::Changed { change, .. } = &event {
                self.copy.merge(change).unwrap();
            }
            heard.push(event);
        }
    }
}

pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from((self.0 >> 33) % below as u64).unwrap()
    }

    pub fn splice(&mut self, text: &str) -> (usize, usize) {
        let at = self.roll(text.len() + 1);
        (at, self.roll((text.len() - at).min(3) + 1))
    }
}
