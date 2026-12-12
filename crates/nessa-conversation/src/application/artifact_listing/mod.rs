//! The Library's listing of every chat's artifacts
//! (`docs/state/services/gateway/artifact-index.md`).
//!
//! Each chat's session snapshot owns its artifacts. The listing is a copy in
//! its own store, one row per artifact, so the Library can page artifacts
//! without loading every chat's session. One thing writes the rows: the drain
//! (`service/artifact_listing.rs`), which reads the committed heads through
//! `committed_artifacts` and replaces the chat's rows. A save is only a wake:
//!
//! ```text
//!   save with an artifact change ─▶ ListingStorage ─▶ chat lock ─▶ owe (fresh token)
//!                                                       │ refused if owe fails
//!                                                       ▼
//!                                         inner save (own task, lock held) ─▶ wake
//!   drain ─▶ chat lock ─▶ owed token + committed heads ─▶ unlock
//!         ─▶ ArtifactListingStore::replace (one transaction, clears owed if token unchanged)
//! ```
//!
//! The owed row is the one freshness owner: there is no in-memory wake that
//! outlives a stop and no head digest. A save, erase or discard whose owed
//! mark cannot be written is refused, so the snapshot never moves past what
//! the listing knows it owes.

mod storage;

pub use storage::ListingStorage;

use crate::application::{ConversationError, ConversationFuture};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    published_files, ArtifactRecord, ArtifactSource,
};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tokio::sync::{Mutex as AsyncMutex, Notify, OwnedMutexGuard};

/// The token an owed mark was written with. Tokens only grow within one
/// listing store, so a drain that read an older token cannot clear a newer
/// mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OwedToken(pub i64);

/// Who made an artifact's newest version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListedActor {
    /// An agent published it under a lease.
    Agent,
    /// A person wrote it from a surface of theirs (`artifact.revise`).
    Person,
}

impl ListedActor {
    /// Its stored spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Person => "person",
        }
    }
}

/// One artifact's newest version, as the listing keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedArtifact {
    pub artifact: String,
    pub name: String,
    /// The name case-folded once, here, for the Library's search.
    pub name_folded: String,
    pub media_type: String,
    pub size: u64,
    pub version: u32,
    /// With `version`, what says the head is unchanged.
    pub digest: String,
    pub recorded_at_ms: u64,
    pub actor: ListedActor,
    pub turn: Option<String>,
}

impl ListedArtifact {
    /// The heads a snapshot's records publish now, one per artifact: the
    /// same heads `published_files` gives every other reader.
    pub fn heads(records: &[ArtifactRecord]) -> Vec<Self> {
        published_files(records)
            .into_iter()
            .map(|record| Self {
                artifact: record.id.to_string(),
                name: record.name.as_str().to_owned(),
                name_folded: record.name.as_str().to_lowercase(),
                media_type: record.file.media_type().as_str().to_owned(),
                size: record.file.size(),
                version: record.version,
                digest: record.file.digest().to_string(),
                recorded_at_ms: record.recorded_at_ms,
                actor: match record.source {
                    ArtifactSource::Lease { .. } => ListedActor::Agent,
                    ArtifactSource::Person => ListedActor::Person,
                },
                turn: record.turn().map(|turn| turn.as_str().to_owned()),
            })
            .collect()
    }
}

/// What a drain's replace did with the owed mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// The mark held the token the drain read, and is gone.
    Cleared,
    /// A newer save marked the chat again after the read; the chat stays
    /// owed for the next drain.
    StillOwed,
}

/// The listing's store: its rows, its owed marks and their sequences.
///
/// A store that is new — first run, a restore (a backup does not carry it),
/// a reset of the conversations folder, or a file of another version
/// replaced — starts with every chat owed, written in the transaction that
/// creates it ([`Self::seed`]).
pub trait ArtifactListingStore: Send + Sync {
    /// Mark `conversation` owed with a fresh token, replacing any mark it
    /// has. A failure must leave the caller's write refused.
    fn owe(&self, conversation: &str) -> ConversationFuture<'_, OwedToken>;
    /// The token `conversation` is owed under, if it is owed.
    fn owed_token(&self, conversation: &str) -> ConversationFuture<'_, Option<OwedToken>>;
    /// Every owed chat, oldest token first.
    fn owed(&self) -> ConversationFuture<'_, Vec<String>>;
    /// In one transaction: replace `conversation`'s rows with `heads` (an
    /// unchanged head keeps its row and seq, a changed one takes the next
    /// seq, a missing one's row is deleted) and clear its owed mark if it
    /// still holds `token`.
    fn replace(
        &self,
        conversation: &str,
        heads: Vec<ListedArtifact>,
        token: OwedToken,
    ) -> ConversationFuture<'_, Replaced>;
    /// Once per store: mark every chat in `conversations` owed, in the
    /// transaction that records the store as seeded. A store already seeded
    /// is left as it is. Answers whether this call seeded it.
    fn seed(&self, conversations: Vec<String>) -> ConversationFuture<'_, bool>;
    /// In one transaction: mark owed each chat in `conversations` that has
    /// listed rows. Answers how many it marked.
    fn owe_listed(&self, conversations: Vec<String>) -> ConversationFuture<'_, usize>;
}

/// The one owner of the listing's per-chat lock, its store and the drain's
/// wake, shared by the storage decorator and the drain.
pub struct ArtifactListingIndex {
    store: Arc<dyn ArtifactListingStore>,
    locks: Mutex<HashMap<String, Weak<AsyncMutex<()>>>>,
    wake: Notify,
    held: Box<dyn Fn() -> bool + Send + Sync>,
}

/// Why [`ArtifactListingIndex::owed_write`] did not run its write to an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwedFailure {
    /// The owed mark could not be written, so the write never ran.
    Refused,
    /// The write's task ended without an answer.
    Ended,
}

impl ArtifactListingIndex {
    /// An index over `store`. `held` answers true while an eval world holds
    /// the drain back (`artifact-drain-held`); it is always false outside an
    /// eval build.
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

    /// The listing's lock of one chat, taken by every write that marks it
    /// owed, held until that write ends, and by the drain while it reads.
    /// Entries left by holders that let go are swept when a new one is made.
    ///
    /// Its own lock, not a gate of `ConversationRecords` nor the SDK
    /// session's: the decorator sits below the service, under every lease
    /// and erase, where neither is held, and the session's own lock exists
    /// only while a chat is loaded, while an erase or a discard can run on a
    /// chat that is not.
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

    /// Wake the drain: a chat was marked owed.
    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }

    /// A wait for the next wake; enable it before reading the owed marks, so
    /// a wake between the read and the wait is not lost.
    pub(crate) fn woken(&self) -> tokio::sync::futures::Notified<'_> {
        self.wake.notified()
    }

    pub(crate) fn held(&self) -> bool {
        (self.held)()
    }

    /// Take the chat's lock, mark it owed, run `write` to its end in a task
    /// of its own holding the lock, then wake the drain. Every path that
    /// writes a chat's history goes through here: the storage decorator's
    /// artifact saves, erases and discards, and the service's fetch of a
    /// deferred restored history (`spec_library_002_a_deferred_restore_marks_its_chat_owed_before_it_merges`).
    ///
    /// # Errors
    /// [`OwedFailure::Refused`] when the mark cannot be written: `write` never
    /// runs. [`OwedFailure::Ended`] when the task ends without an answer.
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

    /// At every start, before the service runs, mark owed each chat in
    /// `deleted` (every chat with a deletion row) that still has listed
    /// rows. A restored gateway's start removes a deleted chat's history
    /// below the session storage (`exclude_deleted_streams`), where no erase
    /// runs again to mark it; drained, a chat with no history left lists
    /// nothing. A chat whose rows are already gone is not marked, so the
    /// cost stays with the rows and not with every tombstone ever kept.
    ///
    /// # Errors
    /// The store's failure; composition refuses to start, as for [`Self::seed`].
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

    /// Mark every chat the metadata holds owed, once per store.
    ///
    /// # Errors
    /// The store's failure; composition refuses to start the conversations
    /// then, as it does for any of its stores it cannot open.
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
