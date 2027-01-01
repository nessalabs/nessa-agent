#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![forbid(unsafe_code)]

mod artifact_changes;
mod artifact_comments;
mod artifact_library;
mod artifact_opened;
mod artifact_readers;
mod artifact_reads;
pub mod artifact_wire;
mod artifacts;
pub mod investigation;
mod kept_pages;
mod library_places;
pub mod library_wire;
mod linked_to_chat;
mod live_documents;
mod publish_file;
mod show_investigation;

pub use artifact_changes::{ArtifactChatRow, ArtifactChatsPage, ARTIFACT_CHATS_PAGE};
pub use artifact_comments::{
    ArtifactCommentsView, ArtifactRepliesView, CommentAnswer, CommentAsk, CommentReader,
    ShownThread,
};
pub use artifact_library::{
    LibraryAsk, LibraryCursor, LibraryPage, LibraryReach, LibraryRow, LibrarySort, LIBRARY_APPS,
    LIBRARY_FACETS, LIBRARY_KINDS_ARTIFACTS, LIBRARY_KINDS_CHATS, LIBRARY_SCAN_BUDGET,
};
pub use artifact_opened::OPENED_MARK_FORWARD_MS;
pub use artifact_readers::{ArtifactAdmission, ArtifactReach};
pub use artifact_reads::{ArtifactRow, ArtifactText, ArtifactsPage, ReadArtifactError};
pub use artifacts::{
    artifact_view, AppArtifactSave, ArtifactIndexEntry, ArtifactListing, ArtifactRevise,
    ChatAgentSource, EditArtifactError, MAX_APP_ARTIFACT_BYTES,
};
pub use kept_pages::MAX_KEPT_PAGES;
pub use library_places::{library_place, FoldersPage, LibraryChange, NewArtifact};
pub use nessa_chat_ports::{
    artifact_kind, media_type_for, ArtifactKind, ChatCaller, ChatFacts, ChatParts, ChatPortError,
    FileChunks, FolderFile, FolderFileRefusal, FolderFiles, FolderPath, PublishFuture,
};
pub use publish_file::{
    PublishFileError, PublishOver, PublishedFileAnswer, MAX_DOCUMENT_BYTES, MAX_PUBLISHES,
    PUBLISH_READ,
};

pub use show_investigation::{
    InvestigationError, InvestigationTarget, INVESTIGATION_READ, MAX_FILES_LOOKED_UP,
};

use nessa_agent_ports::agent_execution::sessions::LeaseWrite;
use nessa_artifacts::application::ArtifactStore;
use nessa_chat_ports::{LeaseWriteWork, WritingApp};
use nessa_conversation_core::ConversationId;
use nessa_docs::application::LiveDocs;
use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard, Semaphore, SemaphorePermit};

pub(crate) struct BoundArtifacts {
    pub(crate) store: ArtifactStore,
    pub(crate) incarnation: String,
}

struct Inner {
    facts: Arc<dyn ChatFacts>,
    artifact_store: OnceLock<BoundArtifacts>,
    live_docs: OnceLock<Arc<LiveDocs>>,
    publishes: Semaphore,
    folder_files: OnceLock<Arc<dyn FolderFiles>>,
    publish_gates: Mutex<HashMap<ConversationId, Weak<AsyncMutex<()>>>>,
}

#[derive(Clone)]
pub struct ChatArtifacts {
    inner: Arc<Inner>,
}

impl ChatArtifacts {
    pub fn new(facts: Arc<dyn ChatFacts>) -> Self {
        Self {
            inner: Arc::new(Inner {
                facts,
                artifact_store: OnceLock::new(),
                live_docs: OnceLock::new(),
                publishes: Semaphore::new(MAX_PUBLISHES),
                folder_files: OnceLock::new(),
                publish_gates: Mutex::new(HashMap::new()),
            }),
        }
    }

    pub fn bind_artifacts(&self, store: ArtifactStore, store_identity: [u8; 16]) {
        let incarnation = format!("{:032x}", u128::from_be_bytes(store_identity));
        let _ = self
            .inner
            .artifact_store
            .set(BoundArtifacts { store, incarnation });
    }

    pub fn artifact_store(&self) -> Option<&ArtifactStore> {
        self.inner.artifact_store.get().map(|bound| &bound.store)
    }

    pub fn bind_live_docs(&self, docs: Arc<LiveDocs>) {
        let _ = self.inner.live_docs.set(docs);
    }

    pub fn live_docs(&self) -> Option<&Arc<LiveDocs>> {
        self.inner.live_docs.get()
    }

    pub fn bind_folder_files(&self, files: Arc<dyn FolderFiles>) {
        let _ = self.inner.folder_files.set(files);
    }

    pub(crate) fn folder_files(&self) -> Option<Arc<dyn FolderFiles>> {
        self.inner.folder_files.get().cloned()
    }

    pub(crate) fn facts(&self) -> &dyn ChatFacts {
        self.inner.facts.as_ref()
    }

    pub(crate) fn artifact_incarnation(&self) -> Option<&str> {
        self.inner
            .artifact_store
            .get()
            .map(|bound| bound.incarnation.as_str())
    }

    pub(crate) fn artifacts(&self) -> Result<&ArtifactStore, ChatPortError> {
        self.artifact_store()
            .ok_or(ChatPortError::MethodUnavailable)
    }

    pub(crate) fn written_by(caller: &ChatCaller, app: &WritingApp) -> ChatCaller {
        ChatCaller {
            principal_id: app.acts_for.clone(),
            surface_id: nessa_artifacts::domain::CommentAuthor::app_surface(&app.app),
            ..caller.clone()
        }
    }

    pub(crate) fn reading_room(&self) -> Option<SemaphorePermit<'_>> {
        self.inner.publishes.try_acquire().ok()
    }

    pub(crate) async fn lock_publish(&self, conversation: &ConversationId) -> OwnedMutexGuard<()> {
        let gate = {
            let mut gates = self
                .inner
                .publish_gates
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            gates.retain(|_, weak| weak.strong_count() > 0);
            if let Some(existing) = gates.get(conversation).and_then(Weak::upgrade) {
                existing
            } else {
                let fresh = Arc::new(AsyncMutex::new(()));
                gates.insert(conversation.clone(), Arc::downgrade(&fresh));
                fresh
            }
        };
        gate.lock_owned().await
    }
}

pub(crate) fn supervised<T: Send + 'static>(
    operation: impl Future<Output = Result<T, ChatPortError>> + Send + 'static,
) -> impl Future<Output = Result<T, ChatPortError>> + Send {
    let ended = to_its_end(operation);
    async move { ended.await? }
}

pub(crate) fn to_its_end<T: Send + 'static>(
    operation: impl Future<Output = T> + Send + 'static,
) -> impl Future<Output = Result<T, ChatPortError>> + Send {
    let task = tokio::spawn(operation);
    async move { task.await.map_err(|_| ChatPortError::Unavailable) }
}

pub(crate) async fn run_under_lease<T: Send + 'static>(
    facts: &dyn ChatFacts,
    conversation: &ConversationId,
    lease: &LeaseWrite,
    work: impl Future<Output = T> + Send + 'static,
) -> Result<T, ChatPortError> {
    let boxed: LeaseWriteWork =
        Box::pin(async move { Box::new(work.await) as Box<dyn Any + Send> });
    let result = facts.while_lease_writes(conversation, lease, boxed).await?;
    result
        .downcast::<T>()
        .map(|value| *value)
        .map_err(|_| ChatPortError::Unavailable)
}
