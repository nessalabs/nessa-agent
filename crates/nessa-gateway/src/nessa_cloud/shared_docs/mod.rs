mod builder_keys;
#[cfg(test)]
mod builder_keys_tests;
mod ledger_pages;
mod pages_content;
#[cfg(test)]
mod pages_tests;

pub use builder_keys::BuilderKeys;
pub use ledger_pages::LedgerPages;
pub use pages_content::PagesContent;
use std::path::PathBuf;
use std::sync::Arc;

use nessa_account_key::application::{AccountKeys, SignedIn};
use nessa_account_key::infrastructure::http::ServiceAccesses;
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::{DocMerge, LiveDocs};
use nessa_shared_docs::application::{
    Follower, KeyKeeper, LocalNames, PageKeys, ServiceProblem, SharedDocPorts, SharedDocs,
    SharedPages,
};
pub use nessa_shared_docs::infrastructure::{move_app_content, MOVING_COMMAND};
use nessa_shared_docs::infrastructure::{
    AccountPageKeys, HttpLive, MovingLimits, PageKeyReaders, ProcessAppMoving,
};
use tokio::task::JoinHandle;

pub struct SharedDocParts {
    pub access: Arc<dyn ServiceAccesses>,
    pub account_keys: Arc<AccountKeys>,
    pub signed_in: Arc<SignedIn>,
    pub docs: Arc<LiveDocs>,
    pub merge: Arc<dyn DocMerge>,
    pub pages: Arc<dyn SharedPages>,
    pub names: Arc<dyn LocalNames>,
    pub entropy: Arc<dyn Entropy>,
    pub program: PathBuf,
}

pub struct SharedDocuments {
    pub docs: Arc<SharedDocs>,
    pub keeper: Arc<KeyKeeper>,
    pub follower: Arc<Follower>,
    pub key_readers: Arc<PageKeyReaders>,
    following: JoinHandle<()>,
    looking: JoinHandle<()>,
}

impl Drop for SharedDocuments {
    fn drop(&mut self) {
        self.following.abort();
        self.looking.abort();
    }
}

impl SharedDocuments {
    pub fn start(parts: SharedDocParts) -> Result<Self, ServiceProblem> {
        let mut signed_in = parts.signed_in.known_again();
        let mut keys_replaced = parts.account_keys.keys_replaced();
        let live = Arc::new(HttpLive::new(parts.signed_in, parts.access)?);
        let keys: Arc<dyn PageKeys> = Arc::new(AccountPageKeys::new(parts.account_keys));
        let docs = Arc::new(SharedDocs::new(SharedDocPorts {
            live: live.clone(),
            keys: keys.clone(),
            docs: parts.docs,
            merge: parts.merge,
            names: parts.names,
            moving: Arc::new(ProcessAppMoving::new(
                parts.program,
                MovingLimits::default(),
            )),
            entropy: parts.entropy,
        }));
        let keeper = Arc::new(KeyKeeper::new(live.clone(), keys, live));
        let follower = Arc::new(Follower::new(
            parts.pages.clone(),
            docs.clone(),
            keeper.clone(),
        ));
        let running = follower.clone();
        let looking = (docs.clone(), follower.clone());
        Ok(Self {
            key_readers: Arc::new(PageKeyReaders::new(parts.pages, keeper.clone())),
            docs,
            keeper,
            follower,
            following: tokio::spawn(async move { running.run().await }),
            looking: tokio::spawn(async move {
                loop {
                    tokio::select! {
                        Ok(()) = signed_in.changed() => looking.0.look_again(None),
                        Ok(()) = keys_replaced.changed() => looking.0.keys_replaced(),
                        else => return,
                    }
                    looking.1.people_changed();
                }
            }),
        })
    }
}
