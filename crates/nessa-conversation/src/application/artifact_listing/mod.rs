mod storage;

pub use storage::ListingStorage;

use crate::application::{ConversationError, ConversationFuture};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    published_files, ArtifactRecord, ArtifactSource,
};
use nessa_types::app_identity::ExtensionAppId;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tokio::sync::{Mutex as AsyncMutex, Notify, OwnedMutexGuard};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OwedToken(pub i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListedActor {
    Agent,
    Person,
}

impl ListedActor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Person => "person",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Agent, Self::Person]
            .into_iter()
            .find(|actor| actor.as_str() == value)
    }
}

pub fn fold_name(name: &str) -> String {
    name.to_lowercase().replace('ς', "σ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedArtifact {
    pub artifact: String,
    pub name: String,
    pub name_folded: String,
    pub media_type: String,
    pub size: u64,
    pub version: u32,
    pub digest: String,
    pub recorded_at_ms: u64,
    pub actor: ListedActor,
    pub app: Option<ExtensionAppId>,
    pub turn: Option<String>,
}

impl ListedArtifact {
    pub fn heads(records: &[ArtifactRecord]) -> Vec<Self> {
        published_files(records)
            .into_iter()
            .map(|record| Self {
                artifact: record.id.to_string(),
                name: record.name.as_str().to_owned(),
                name_folded: fold_name(record.name.as_str()),
                media_type: record.file.media_type().as_str().to_owned(),
                size: record.file.size(),
                version: record.version,
                digest: record.file.digest().to_string(),
                recorded_at_ms: record.recorded_at_ms,
                actor: match record.source {
                    ArtifactSource::Lease { .. } => ListedActor::Agent,
                    ArtifactSource::Person | ArtifactSource::App { .. } => ListedActor::Person,
                },
                app: record.source.app().cloned(),
                turn: record.turn().map(|turn| turn.as_str().to_owned()),
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalkedRow {
    pub conversation: String,
    pub seq: i64,
    pub artifact: ListedArtifact,
    pub at: u64,
    pub opened_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFacet {
    pub media_type: String,
    pub app: Option<ExtensionAppId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatFacets {
    pub conversation: String,
    pub facets: Vec<FileFacet>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindsBound {
    pub chats: usize,
    pub artifacts: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListingPlace {
    pub at: u64,
    pub seq: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkOrder {
    Newest { below: Option<i64> },
    Recent { below: Option<ListingPlace> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    pub person: String,
    pub order: WalkOrder,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedMark {
    pub person: String,
    pub conversation: String,
    pub artifact: String,
    pub at_ms: u64,
    pub forward_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    Written,
    Kept,
    NotListed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    Cleared,
    StillOwed,
}

pub trait ArtifactListingStore: Send + Sync {
    fn owe(&self, conversation: &str) -> ConversationFuture<'_, OwedToken>;
    fn owed_token(&self, conversation: &str) -> ConversationFuture<'_, Option<OwedToken>>;
    fn owed(&self) -> ConversationFuture<'_, Vec<String>>;
    fn owed_first(&self, limit: usize) -> ConversationFuture<'_, Vec<String>>;
    fn replace(
        &self,
        conversation: &str,
        heads: Vec<ListedArtifact>,
        token: OwedToken,
    ) -> ConversationFuture<'_, Replaced>;
    fn seed(&self, conversations: Vec<String>) -> ConversationFuture<'_, bool>;
    fn owe_listed(&self, conversations: Vec<String>) -> ConversationFuture<'_, usize>;
    fn incarnation(&self) -> ConversationFuture<'_, String>;
    fn walk(&self, walk: Walk) -> ConversationFuture<'_, Vec<WalkedRow>>;
    fn chat_facets(
        &self,
        name_holds: Option<String>,
        bound: KindsBound,
    ) -> ConversationFuture<'_, Option<Vec<ChatFacets>>>;
    fn mark_opened(&self, mark: OpenedMark) -> ConversationFuture<'_, Marked>;
    fn locate(&self, artifact: &str) -> ConversationFuture<'_, Option<Located>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub conversation: String,
    pub name: String,
}

pub struct ArtifactListingIndex {
    store: Arc<dyn ArtifactListingStore>,
    locks: Mutex<HashMap<String, Weak<AsyncMutex<()>>>>,
    wake: Notify,
    held: Box<dyn Fn() -> bool + Send + Sync>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwedFailure {
    Refused,
    Ended,
}

impl ArtifactListingIndex {
    pub fn new(
        store: Arc<dyn ArtifactListingStore>,
        held: Box<dyn Fn() -> bool + Send + Sync>,
    ) -> Arc<Self> {
        Arc::new(Self {
            store,
            locks: Mutex::new(HashMap::new()),
            wake: Notify::new(),
            held,
        })
    }

    pub(crate) fn store(&self) -> &Arc<dyn ArtifactListingStore> {
        &self.store
    }

    pub(crate) async fn lock(&self, conversation: &str) -> OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
            match locks.get(conversation).and_then(Weak::upgrade) {
                Some(lock) => lock,
                None => {
                    locks.retain(|_, lock| lock.strong_count() > 0);
                    let lock = Arc::new(AsyncMutex::new(()));
                    locks.insert(conversation.to_owned(), Arc::downgrade(&lock));
                    lock
                }
            }
        };
        lock.lock_owned().await
    }

    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(crate) fn woken(&self) -> tokio::sync::futures::Notified<'_> {
        self.wake.notified()
    }

    pub(crate) fn held(&self) -> bool {
        (self.held)()
    }

    pub(crate) async fn owed_write<T, F>(
        self: &Arc<Self>,
        conversation: String,
        write: F,
    ) -> Result<T, OwedFailure>
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        let index = Arc::clone(self);
        let task = tokio::spawn(async move {
            let guard = index.lock(&conversation).await;
            if let Err(error) = index.store().owe(&conversation).await {
                tracing::warn!(
                    %error,
                    conversation,
                    "the Library listing could not mark a chat owed, so its write is refused"
                );
                return Err(OwedFailure::Refused);
            }
            let written = write.await;
            drop(guard);
            index.wake();
            Ok(written)
        });
        task.await.map_err(|_| OwedFailure::Ended)?
    }

    pub async fn owe_deleted(&self, deleted: Vec<ConversationId>) -> Result<(), ConversationError> {
        let marked = self
            .store
            .owe_listed(deleted.iter().map(ToString::to_string).collect())
            .await?;
        if marked > 0 {
            self.wake();
        }
        Ok(())
    }

    pub async fn seed(&self, conversations: Vec<ConversationId>) -> Result<(), ConversationError> {
        let seeded = self
            .store
            .seed(conversations.iter().map(ToString::to_string).collect())
            .await?;
        if seeded {
            self.wake();
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/artifact_listing.rs"]
mod tests;
