use std::sync::Arc;

use nessa_account_key::application::{AccountKeys, Caller, Sessions};
use nessa_account_key::infrastructure::http::ServiceAccesses;
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::{DocMerge, LiveDocs};
use nessa_shared_docs::application::{
    Follower, KeyKeeper, LocalNames, PageKeys, PagePeople, ServiceProblem, SharedDocPorts,
    SharedDocs, SharedPages,
};
use nessa_shared_docs::infrastructure::{AccountPageKeys, HttpLive, PageKeyReaders};
use tokio::sync::watch;
use tokio::task::JoinHandle;

pub struct SharedDocParts {
    pub access: Arc<dyn ServiceAccesses>,
    pub account_keys: Arc<AccountKeys>,
    pub sessions: Arc<dyn Sessions>,
    pub caller: Caller,
    pub docs: Arc<LiveDocs>,
    pub merge: Arc<dyn DocMerge>,
    pub pages: Arc<dyn SharedPages>,
    pub people: Arc<dyn PagePeople>,
    pub names: Arc<dyn LocalNames>,
    pub entropy: Arc<dyn Entropy>,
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
    pub fn start(
        parts: SharedDocParts,
        mut access_changed: watch::Receiver<u64>,
    ) -> Result<Self, ServiceProblem> {
        let live = Arc::new(HttpLive::new(parts.access)?);
        let keys: Arc<dyn PageKeys> = Arc::new(AccountPageKeys::new(
            parts.account_keys,
            parts.sessions,
            parts.caller,
        ));
        let docs = Arc::new(SharedDocs::new(SharedDocPorts {
            live: live.clone(),
            keys: keys.clone(),
            docs: parts.docs,
            merge: parts.merge,
            names: parts.names,
            entropy: parts.entropy,
        }));
        let keeper = Arc::new(KeyKeeper::new(live, keys, parts.people));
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
                while access_changed.changed().await.is_ok() {
                    looking.0.look_again(None);
                    looking.1.people_changed();
                }
            }),
        })
    }
}
