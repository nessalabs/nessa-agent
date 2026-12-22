mod packing;
mod session;
mod shelf;
mod source;
mod store;
mod words;

use super::{CopyClock, CopyKey, CopyPorts};
use crate::domain::ByPerson;
use nessa_cloud_contract::{CopyPart, KeyRef};
use nessa_sync::clock::Clock;
use nessa_sync::publishing::application::{Host, Ports, Requests, Settings};
use nessa_sync::publishing::domain::Id;
use packing::{Contents, Piece};
pub(super) use session::Session;
pub(super) use shelf::{engine_place, place_of};
use std::sync::Arc;
use std::time::Duration;
pub use store::{asked_what, KeptCopies};
pub use words::cause_text;
pub(super) use words::{artifacts_failed, storage_failed};
use words::{asked_text, why_text};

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
        let id = super::sealing::new_id(&*self.0, "request_").ok()?;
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

pub(super) fn publisher(ports: &CopyPorts) -> Publisher {
    let entropy = &ports.entropy;
    let ports = Ports {
        accounts: Arc::new(session::SignedInNow(ports.sign_ins.clone())),
        source: Arc::new(source::WantedArtifacts {
            source: ports.source.clone(),
            store: ports.store.clone(),
        }),
        shelf: Arc::new(shelf::CloudShelf(ports.service.clone())),
        packing: Arc::new(packing::ArtifactPacking {
            source: ports.source.clone(),
            keys: ports.keys.clone(),
            entropy: entropy.clone(),
        }),
        store: Arc::new(KeptCopies(ports.store.clone())),
        requests: Arc::new(RandomIds(entropy.clone())),
        clock: Arc::new(EngineClock(ports.clock.clone())),
    };
    Publisher::new(ports, SETTINGS)
}
