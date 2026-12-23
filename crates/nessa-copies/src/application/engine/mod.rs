mod opening;
mod packing;
mod session;
mod shelf;
mod source;
mod store;
mod words;

use super::{CopyClock, CopyKey, CopyPorts, MOST_READ_BYTES};
use crate::application::SignedIn;
use crate::domain::{ByPerson, KeyProblem};
use nessa_cloud_contract::{CopyPart, KeyRef};
use nessa_sync::clock::Clock;
use nessa_sync::publishing::application::{
    Host, Ports, ReadSettings, Requests, Settings, ShelfReader,
};
use nessa_sync::publishing::domain::Id;
pub(super) use opening::same_span;
use packing::{ArtifactPacking, Contents, Piece};
pub(super) use session::Session;
pub(super) use shelf::{engine_place, place_of};
use std::sync::Arc;
use std::time::Duration;
pub use store::{asked_what, KeptCopies};
pub use words::cause_text;
use words::why_text;
pub(super) use words::{artifacts_failed, asked_text, storage_failed};

type EnginePorts = Ports<CopyHost>;

pub(super) type Reader = ShelfReader<CopyHost, ArtifactPacking>;

pub type Publisher = nessa_sync::publishing::application::Publisher<CopyHost>;

pub(super) const SETTINGS: Settings = Settings {
    look_again: Duration::from_secs(10 * 60),
    compare_again: Duration::from_secs(6 * 60 * 60),
    request_remembered: Duration::from_secs(6 * 24 * 60 * 60),
    leaving: Duration::from_secs(10),
    leaving_try: Duration::from_millis(2_500),
    leaving_tries: 3,
    leaving_pause: Duration::from_millis(500),
};

const READ_SETTINGS: ReadSettings = ReadSettings {
    most_bytes: MOST_READ_BYTES,
    entry_lasts: Duration::from_secs(10),
    most_keys: 256,
};

pub struct CopyHost;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedPart {
    pub part: CopyPart,
    pub key_version: u32,
}

pub struct Entry {
    pub key: KeyRef,
    pub details: String,
    pub parts: Vec<CopyPart>,
    pub account_key_version: u32,
    pub signature: String,
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub key: KeyRef,
    pub account_key_version: u32,
    pub sealed: Option<SealedDetails>,
}

#[derive(Clone, Debug)]
pub struct SealedDetails {
    pub details: String,
    pub contents: String,
    pub signature: String,
    pub saved_at_ms: u64,
}

impl Host for CopyHost {
    type Session = Session;
    type Owner = String;
    type By = ByPerson;
    type Held = String;
    type Key = CopyKey;
    type Contents = Contents;
    type Piece = Piece;
    type Part = SealedPart;
    type Entry = Entry;
    type Summary = Summary;
    type Accounts = session::SignedInNow;
    type Source = source::WantedArtifacts;
    type Shelf = shelf::CloudShelf;
    type Packing = packing::ArtifactPacking;
    type Store = KeptCopies;
    type Requests = RandomIds;
    type Clock = EngineClock;
}

pub struct RandomIds(Arc<dyn nessa_cloud_sealing::Entropy>);

impl Requests for RandomIds {
    fn new_id(&self) -> Option<Id> {
        let id = nessa_cloud_sealing::random_id(&*self.0, "request_").ok()?;
        Id::new(id).ok()
    }
}

pub struct EngineClock(Arc<dyn CopyClock>);

impl Clock for EngineClock {
    fn now_ms(&self) -> u64 {
        self.0.now_ms()
    }

    async fn sleep(&self, wait: Duration) {
        nessa_timer::clock::sleep(wait).await;
    }
}

impl CopyPorts {
    pub(super) async fn signed_in(&self) -> Result<Option<SignedIn>, KeyProblem> {
        match self.sign_ins.current().await {
            Err(KeyProblem::NotSignedIn) => Ok(None),
            answer => answer,
        }
    }

    fn packing(&self) -> Arc<ArtifactPacking> {
        Arc::new(ArtifactPacking {
            source: self.source.clone(),
            keys: self.keys.clone(),
            entropy: self.entropy.clone(),
        })
    }

    fn for_the_engine(&self, packing: Arc<ArtifactPacking>, lists_details: bool) -> EnginePorts {
        EnginePorts {
            accounts: Arc::new(session::SignedInNow(self.sign_ins.clone())),
            source: Arc::new(source::WantedArtifacts {
                source: self.source.clone(),
                store: self.store.clone(),
            }),
            shelf: Arc::new(shelf::CloudShelf {
                service: self.service.clone(),
                lists_details,
            }),
            packing,
            store: Arc::new(KeptCopies(self.store.clone())),
            requests: Arc::new(RandomIds(self.entropy.clone())),
            clock: Arc::new(EngineClock(self.clock.clone())),
        }
    }
}

pub(super) fn publisher(ports: &CopyPorts) -> Publisher {
    Publisher::new(ports.for_the_engine(ports.packing(), false), SETTINGS)
}

pub(super) fn reader(ports: &CopyPorts) -> Reader {
    let opening = ports.packing();
    let ports = ports.for_the_engine(opening.clone(), true);
    Reader::new(ports, opening, READ_SETTINGS)
}
