use nessa_cloud_client::{CallError, CloudRequest, SignedCalls};
use nessa_copies::application::{
    ArtifactCopyState, Copies, CopiesStore, CopyPorts, CopyReader, Turn,
};
use nessa_copies::application::{SignedIn, Span};
use nessa_copies::domain::{ByPerson, CopyEvent, Id, Item};
use nessa_copies::infrastructure::{SqlCopies, SCHEMA};
use nessa_copies::stand_ins::{
    Faults, FaultyStore, ManualClock, MemorySource, SeededEntropy, StandInCloud, StandInSignIns,
};
use nessa_data::{Epoch, SqlStore};
use nessa_sync::publishing::application::Changed;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;

pub const ME: &str = "account_me";
pub const DESK: &str = "device_desk";
pub const LAPTOP: &str = "device_laptop";
pub const PERSON: &str = "person";

pub struct NoCalls;

#[async_trait::async_trait]
impl SignedCalls for NoCalls {
    async fn send(&self, _: &CloudRequest) -> Result<Vec<u8>, CallError> {
        panic!("the stand-in's cloud is asked without a request")
    }
}

pub fn signed_in(account: &str, gateway: &str) -> SignedIn {
    SignedIn {
        account: account.into(),
        gateway: gateway.into(),
        calls: Arc::new(NoCalls),
        span: Span::default(),
    }
}

pub fn by() -> ByPerson {
    ByPerson {
        organization: "org".into(),
        principal: PERSON.into(),
        credential: "credential".into(),
        account: None,
    }
}

pub fn sqlite() -> (tempfile::TempDir, SqlCopies) {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("copies.db");
    let store = SqlStore::sqlite(&path, SCHEMA, Epoch::new(1).unwrap()).unwrap();
    (dir, SqlCopies::new(store))
}

pub struct World {
    pub cloud: Arc<StandInCloud>,
    pub source: Arc<MemorySource>,
    pub store: Arc<FaultyStore<SqlCopies>>,
    pub sign_ins: Arc<StandInSignIns>,
    pub clock: Arc<ManualClock>,
    pub ports: CopyPorts,
    _dir: tempfile::TempDir,
}

impl World {
    pub fn new() -> Self {
        Self::beside(Arc::new(StandInCloud::new(ME)), DESK)
    }

    pub fn beside(cloud: Arc<StandInCloud>, gateway: &str) -> Self {
        Self::keeping(sqlite(), cloud, gateway)
    }

    pub fn keeping(
        (dir, sql): (tempfile::TempDir, SqlCopies),
        cloud: Arc<StandInCloud>,
        gateway: &str,
    ) -> Self {
        let source = Arc::new(MemorySource::default());
        let store = Arc::new(FaultyStore {
            faults: Faults::default(),
            store: sql,
            largest_page: AtomicUsize::default(),
        });
        let sign_ins = Arc::new(StandInSignIns::new(Some(signed_in(ME, gateway))));
        let clock = Arc::new(ManualClock::at(1_000));
        let ports = CopyPorts {
            sign_ins: sign_ins.clone(),
            service: cloud.clone(),
            source: source.clone(),
            store: store.clone(),
            clock: clock.clone(),
            entropy: Arc::new(SeededEntropy::seeded(gateway.len() as u32)),
        };
        Self {
            cloud,
            source,
            store,
            sign_ins,
            clock,
            ports,
            _dir: dir,
        }
    }

    pub fn copies(&self) -> Copies {
        Copies::new(self.ports.clone())
    }

    pub async fn signs_out(&self, copies: &Copies) {
        copies.departing(&signed_in(ME, DESK), by()).await;
        self.signs_in(copies, None);
    }

    pub fn signs_in(&self, copies: &Copies, as_who: Option<SignedIn>) {
        self.sign_ins.set(Ok(as_who));
        copies.sign_in_changed();
    }

    pub fn reader(&self) -> CopyReader {
        CopyReader::new(self.ports.clone())
    }

    pub fn says(&self, gateway: &str, artifact: &str) -> Option<u64> {
        self.cloud
            .copy_at(gateway, artifact)
            .map(|copy| copy.revision)
    }

    pub async fn state(&self, copies: &Copies, artifact: &str) -> Option<ArtifactCopyState> {
        let found = copies.find(PERSON, &[artifact.into()]).await.unwrap();
        found.first().map(|one| one.1)
    }

    pub async fn events(&self) -> Vec<CopyEvent> {
        self.store
            .store
            .events_page(ME, 0, 500, true)
            .await
            .unwrap()
    }

    pub async fn causes(&self) -> Vec<String> {
        self.events()
            .await
            .into_iter()
            .map(|event| {
                let what = event.artifact.unwrap_or_else(|| "copies".into());
                format!(
                    "{what}: {} -> {} ({})",
                    event.before, event.after, event.cause
                )
            })
            .collect()
    }
}

pub async fn settle(copies: &Copies) {
    for _ in 0..40 {
        if matches!(copies.work().await, Turn::Rest(rest) if rest > Duration::ZERO) {
            return;
        }
    }
    panic!("the copies did not settle");
}

pub async fn turn_on(world: &World) -> Copies {
    let copies = world.copies();
    copies.set(by(), "request-on", true).await.unwrap();
    settle(&copies).await;
    copies
}

pub async fn content(reader: &CopyReader, computer: &str, artifact: &str, version: u32) -> Vec<u8> {
    let mut all = Vec::new();
    loop {
        let offset = all.len() as u64;
        let piece = reader.read(computer, artifact, version, offset).await;
        let piece = piece.unwrap();
        if piece.is_empty() {
            return all;
        }
        all.extend(piece);
    }
}

pub fn id(text: &str) -> Id {
    Id::new(text).unwrap()
}

pub async fn may_be_there(world: &World, artifact: &str) {
    let mut item = Item::unknown(id(artifact));
    item.fact = item.fact.before_sending();
    let change = Changed {
        before: 0,
        to: item,
        record: None,
        at_ms: 1,
    };
    let written = world.store.write_item(&id(ME), 1, change).await;
    written.unwrap();
}
