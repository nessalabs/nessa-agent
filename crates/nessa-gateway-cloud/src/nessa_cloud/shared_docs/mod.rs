mod ledger_pages;
mod pages_content;
#[cfg(test)]
mod pages_tests;

pub use ledger_pages::LedgerPages;
pub use pages_content::PagesContent;
use std::path::PathBuf;
use std::sync::Arc;

use nessa_account_sign_in::application::SignedIn;
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::LiveDocs;
use nessa_shared_docs::application::{
    Follower, LocalNames, SharedDocPorts, SharedDocs, SharedPages,
};
pub use nessa_shared_docs::infrastructure::{move_app_content, MOVING_COMMAND};
use nessa_shared_docs::infrastructure::{CloudLive, MovingLimits, ProcessAppMoving};
use tokio::task::JoinHandle;

pub struct SharedDocParts {
    pub calls: CloudCalls,
    pub signed_in: Arc<SignedIn>,
    pub docs: Arc<LiveDocs>,
    pub pages: Arc<dyn SharedPages>,
    pub names: Arc<dyn LocalNames>,
    pub entropy: Arc<dyn Entropy>,
    pub program: PathBuf,
}

pub struct SharedDocuments {
    pub docs: Arc<SharedDocs>,
    pub follower: Arc<Follower>,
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
    pub fn start(parts: SharedDocParts) -> Self {
        let mut signed_in = parts.signed_in.known_again();
        let live = Arc::new(CloudLive::new(parts.calls, parts.signed_in));
        let docs = Arc::new(SharedDocs::new(SharedDocPorts {
            live,
            docs: parts.docs,
            names: parts.names,
            moving: Arc::new(ProcessAppMoving::new(
                parts.program,
                MovingLimits::default(),
            )),
            entropy: parts.entropy,
        }));
        let follower = Arc::new(Follower::new(parts.pages, docs.clone()));
        let running = follower.clone();
        let looking = (docs.clone(), follower.clone());
        Self {
            docs,
            follower,
            following: tokio::spawn(async move { running.run().await }),
            looking: tokio::spawn(async move {
                while signed_in.changed().await.is_ok() {
                    looking.0.look_again(None);
                    looking.1.look_now();
                }
            }),
        }
    }
}
