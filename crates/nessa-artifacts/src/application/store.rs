use super::{
    ArrangeAsk, Arranged, Artifact, ArtifactOwner, ArtifactVersion, ArtifactWrite, AuditEntry,
    Changed, ChatArtifacts, ChatLink, CommentWrite, CommentWritten, CommentsRead, FacetsBound,
    Folder, FolderAuditEntry, FolderWalk, LibraryFacet, LibraryPage, LibraryWalk, Linked,
    LinkedArtifact, ListedFolder, Marked, OpenedMark, Released, RemovedArtifact, RepliesRead,
    RequestScope, UnlinkBy, WriteRequest, Written,
};
use super::{ArtifactBytes, ArtifactRecords, BytesError, RecordsError, StoredFile};
use crate::domain::{
    BlobName, CommentId, FirstLine, FoldedName, FolderId, Opening, ProjectId, RoomLeft,
};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, PublishedFile},
};
use nessa_auth_ports::domain::{OrganizationId, Owner};
use nessa_conversation_core::ConversationId;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fmt,
    future::Future,
    slice,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::{broadcast, watch};

const REMOVALS_WAITING: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactStoreError {
    Size,
    NotFound,
    Records(RecordsError),
    Bytes(BytesError),
}

impl fmt::Display for ArtifactStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => write!(
                formatter,
                "an artifact version must be 1 to {} bytes long",
                PublishedFile::MAX_BYTES
            ),
            Self::NotFound => formatter.write_str("no such artifact version"),
            Self::Records(error) => error.fmt(formatter),
            Self::Bytes(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ArtifactStoreError {}

impl From<RecordsError> for ArtifactStoreError {
    fn from(error: RecordsError) -> Self {
        Self::Records(error)
    }
}

impl From<BytesError> for ArtifactStoreError {
    fn from(error: BytesError) -> Self {
        Self::Bytes(error)
    }
}

const MAX_UNKNOWN_PINS: usize = 4096;

#[derive(Default)]
struct PinState {
    active: HashSet<BlobName>,
    unknown: std::collections::VecDeque<BlobName>,
}

#[derive(Clone, Default)]
struct Pins(Arc<Mutex<PinState>>);

impl Pins {
    fn held(&self) -> MutexGuard<'_, PinState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pin(&self, blob: BlobName) {
        self.held().active.insert(blob);
    }

    fn unpin(&self, blob: BlobName) {
        self.held().active.remove(&blob);
    }

    fn keep_unknown(&self, blob: BlobName) {
        let mut state = self.held();
        if state.active.remove(&blob) {
            if state.unknown.len() >= MAX_UNKNOWN_PINS {
                state.unknown.pop_front();
            }
            state.unknown.push_back(blob);
        }
    }

    fn all(&self) -> HashSet<BlobName> {
        let state = self.held();
        state
            .active
            .iter()
            .copied()
            .chain(state.unknown.iter().copied())
            .collect()
    }
}

struct Unrecorded {
    blob: BlobName,
    bytes: Arc<dyn ArtifactBytes>,
    pins: Pins,
    settled: bool,
}

impl Unrecorded {
    fn named(self) {
        self.pins.unpin(self.blob);
    }

    fn keep_unknown(self) {
        self.pins.keep_unknown(self.blob);
    }

    fn asked(mut self) -> Self {
        self.settled = true;
        self
    }

    async fn discard(mut self) {
        self.settled = true;
        remove(&*self.bytes, self.blob).await;
        self.pins.unpin(self.blob);
    }
}

impl Drop for Unrecorded {
    fn drop(&mut self) {
        if self.settled {
            self.pins.keep_unknown(self.blob);
            return;
        }
        let (blob, bytes, pins) = (self.blob, self.bytes.clone(), self.pins.clone());
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                remove(&*bytes, blob).await;
                pins.unpin(blob);
            });
        } else {
            pins.unpin(blob);
        }
    }
}

async fn remove(bytes: &dyn ArtifactBytes, blob: BlobName) -> bool {
    match bytes.remove(blob).await {
        Ok(()) | Err(BytesError::Missing) => true,
        Err(error) => {
            tracing::warn!(%blob, %error, "an artifact file stays for the next sweep");
            false
        }
    }
}

struct TellsWhenOver(watch::Sender<u64>);

impl Drop for TellsWhenOver {
    fn drop(&mut self) {
        self.0.send_modify(|told| *told = told.wrapping_add(1));
    }
}

pub struct Placed {
    file: StoredFile,
    opening: Opening,
    unrecorded: Unrecorded,
    records: Arc<dyn ArtifactRecords>,
    changes: watch::Sender<u64>,
}

impl Placed {
    pub fn digest(&self) -> &Sha256Digest {
        &self.file.digest
    }

    pub fn size(&self) -> u64 {
        self.file.size
    }

    pub async fn record(self, write: ArtifactWrite) -> Result<Written, ArtifactStoreError> {
        let Self {
            mut file,
            opening,
            unrecorded,
            records,
            changes,
        } = self;
        file.first_line = FirstLine::of(write.version.media_type.as_str(), &opening);
        change(changes, async move {
            let unrecorded = unrecorded.asked();
            match records.write(write, file).await {
                Ok(written) if written.added => {
                    unrecorded.named();
                    Ok(written)
                }
                Ok(written) => {
                    unrecorded.discard().await;
                    Ok(written)
                }
                Err(
                    error @ (RecordsError::Refused(_)
                    | RecordsError::Deposed
                    | RecordsError::Corrupt(_)),
                ) => {
                    unrecorded.discard().await;
                    Err(error.into())
                }
                Err(error) => {
                    unrecorded.keep_unknown();
                    Err(error.into())
                }
            }
        })
        .await
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removal<T> {
    pub outcome: T,
    pub files_cleared: bool,
}

#[derive(Clone)]
pub struct ArtifactStore {
    records: Arc<dyn ArtifactRecords>,
    bytes: Arc<dyn ArtifactBytes>,
    pins: Pins,
    removals: broadcast::Sender<ArtifactId>,
    changes: watch::Sender<u64>,
}

impl ArtifactStore {
    pub fn new(records: Arc<dyn ArtifactRecords>, bytes: Arc<dyn ArtifactBytes>) -> Self {
        Self {
            records,
            bytes,
            pins: Pins::default(),
            removals: broadcast::Sender::new(REMOVALS_WAITING),
            changes: watch::Sender::new(0),
        }
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    async fn change<T, F>(
        &self,
        work: impl FnOnce(Self) -> F + Send + 'static,
    ) -> Result<T, ArtifactStoreError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ArtifactStoreError>> + Send + 'static,
    {
        change(self.changes.clone(), work(self.clone())).await
    }

    pub fn removals(&self) -> broadcast::Receiver<ArtifactId> {
        self.removals.subscribe()
    }

    fn tell_removed(&self, removed: &[RemovedArtifact]) {
        for artifact in removed {
            let _nobody_listens = self.removals.send(artifact.id);
        }
    }

    pub async fn place(&self, content: Vec<u8>) -> Result<Placed, ArtifactStoreError> {
        let size = content.len() as u64;
        if size == 0 || size > PublishedFile::MAX_BYTES {
            return Err(ArtifactStoreError::Size);
        }
        let blob = BlobName::fresh();
        self.pins.pin(blob);
        let unrecorded = Unrecorded {
            blob,
            bytes: self.bytes.clone(),
            pins: self.pins.clone(),
            settled: false,
        };
        let (records, bytes) = (self.records.clone(), self.bytes.clone());
        let changes = self.changes.clone();
        finish(async move {
            let digest = Sha256Digest::from_bytes(Sha256::digest(&content).into());
            let opening = Opening::of(&content);
            match bytes.put(blob, content).await {
                Ok(()) => Ok(Placed {
                    file: StoredFile {
                        blob,
                        digest,
                        size,
                        first_line: None,
                    },
                    opening,
                    unrecorded,
                    records,
                    changes,
                }),
                Err(error) => {
                    unrecorded.discard().await;
                    Err(error.into())
                }
            }
        })
        .await
    }

    pub async fn write(
        &self,
        content: Vec<u8>,
        write: ArtifactWrite,
    ) -> Result<Written, ArtifactStoreError> {
        let placed = self.place(content).await?;
        placed.record(write).await
    }

    pub async fn answered(
        &self,
        scope: RequestScope,
        author: ActionContext,
        request: WriteRequest,
    ) -> Result<Option<Written>, ArtifactStoreError> {
        Ok(self.records.answered(scope, author, request).await?)
    }

    pub async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Linked, ArtifactStoreError> {
        self.change(move |store| async move {
            Ok(store.records.link(id, conversation, by, at_ms).await?)
        })
        .await
    }

    pub async fn unlink(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        standing: UnlinkBy,
        at_ms: u64,
    ) -> Result<Linked, ArtifactStoreError> {
        self.change(move |store| async move {
            Ok(store
                .records
                .unlink(id, conversation, by, standing, at_ms)
                .await?)
        })
        .await
    }

    pub async fn delete(
        &self,
        id: ArtifactId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Removal<RemovedArtifact>, ArtifactStoreError> {
        self.change(move |store| async move {
            let outcome = store.records.delete(id, by, at_ms).await?;
            store.tell_removed(slice::from_ref(&outcome));
            let files_cleared = store.cleared().await;
            Ok(Removal {
                outcome,
                files_cleared,
            })
        })
        .await
    }

    pub async fn release_chat(
        &self,
        conversation: ConversationId,
        owner: ArtifactOwner,
        artifacts: ChatArtifacts,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Removal<Released>, ArtifactStoreError> {
        self.change(move |store| async move {
            let outcome = store
                .records
                .release_chat(conversation, owner, artifacts, by, at_ms)
                .await?;
            store.tell_removed(&outcome.removed);
            let files_cleared = store.cleared().await;
            Ok(Removal {
                outcome,
                files_cleared,
            })
        })
        .await
    }

    pub async fn move_owner(
        &self,
        conversation: ConversationId,
        to: Owner,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Vec<Changed>, ArtifactStoreError> {
        self.change(move |store| async move {
            Ok(store
                .records
                .move_owner(conversation, to, by, at_ms)
                .await?)
        })
        .await
    }

    pub async fn arrange(&self, ask: ArrangeAsk) -> Result<Arranged, ArtifactStoreError> {
        self.change(move |store| async move { Ok(store.records.arrange(ask).await?) })
            .await
    }

    pub async fn arranged(&self, ask: ArrangeAsk) -> Result<Option<Arranged>, ArtifactStoreError> {
        Ok(self.records.arranged(ask).await?)
    }

    pub async fn leave_project(
        &self,
        project: ProjectId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<(), ArtifactStoreError> {
        self.change(move |store| async move {
            Ok(store.records.leave_project(project, by, at_ms).await?)
        })
        .await
    }

    pub async fn folder(&self, id: FolderId) -> Result<Option<Folder>, ArtifactStoreError> {
        Ok(self.records.folder(id).await?)
    }

    pub async fn folders(&self, walk: FolderWalk) -> Result<Vec<ListedFolder>, ArtifactStoreError> {
        Ok(self.records.folders(walk).await?)
    }

    pub async fn folder_audit(
        &self,
        id: FolderId,
    ) -> Result<Vec<FolderAuditEntry>, ArtifactStoreError> {
        Ok(self.records.folder_audit(id).await?)
    }

    pub async fn owned(
        &self,
        owner: Owner,
        after: Option<ArtifactId>,
        limit: usize,
    ) -> Result<Vec<Changed>, ArtifactStoreError> {
        Ok(self.records.owned(owner, after, limit).await?)
    }

    pub async fn artifact(&self, id: ArtifactId) -> Result<Option<Artifact>, ArtifactStoreError> {
        Ok(self.records.artifact(id).await?)
    }

    pub async fn version(
        &self,
        id: ArtifactId,
        number: u32,
    ) -> Result<Option<ArtifactVersion>, ArtifactStoreError> {
        Ok(self
            .records
            .version(id, number)
            .await?
            .map(|(version, _)| version))
    }

    pub async fn versions(
        &self,
        id: ArtifactId,
    ) -> Result<Vec<ArtifactVersion>, ArtifactStoreError> {
        Ok(self.records.versions(id).await?)
    }

    pub async fn room_left(
        &self,
        id: ArtifactId,
        conversation: Option<ConversationId>,
    ) -> Result<Option<RoomLeft>, ArtifactStoreError> {
        let left = self.records.room_left(id, conversation).await?;
        Ok(left.map(|left| RoomLeft {
            bytes: left.bytes.min(PublishedFile::MAX_BYTES),
            ..left
        }))
    }

    pub async fn in_chat(
        &self,
        conversation: ConversationId,
    ) -> Result<Vec<LinkedArtifact>, ArtifactStoreError> {
        Ok(self.records.in_chat(conversation).await?)
    }

    pub async fn chats(&self, id: ArtifactId) -> Result<Vec<ChatLink>, ArtifactStoreError> {
        Ok(self.records.chats(id).await?)
    }

    pub async fn audit(&self, id: ArtifactId) -> Result<Vec<AuditEntry>, ArtifactStoreError> {
        Ok(self.records.audit(id).await?)
    }

    pub async fn comments(
        &self,
        id: ArtifactId,
        after: u64,
    ) -> Result<CommentsRead, ArtifactStoreError> {
        Ok(self.records.comments(id, after).await?)
    }

    pub async fn replies(
        &self,
        id: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<RepliesRead, ArtifactStoreError> {
        Ok(self.records.replies(id, thread, before).await?)
    }

    pub async fn open_threads(
        &self,
        conversation: ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, ArtifactStoreError> {
        Ok(self.records.open_threads(conversation).await?)
    }

    pub async fn holds_thread(
        &self,
        id: ArtifactId,
        thread: CommentId,
    ) -> Result<bool, ArtifactStoreError> {
        Ok(self.records.holds_thread(id, thread).await?)
    }

    pub async fn comment(&self, write: CommentWrite) -> Result<CommentWritten, ArtifactStoreError> {
        self.change(move |store| async move { Ok(store.records.comment(write).await?) })
            .await
    }

    pub async fn walk(&self, walk: LibraryWalk) -> Result<LibraryPage, ArtifactStoreError> {
        let limit = walk.limit;
        let past = LibraryWalk {
            limit: limit.saturating_add(1),
            ..walk
        };
        let mut rows = self.records.walk(past).await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        Ok(LibraryPage { rows, more })
    }

    pub async fn facets(
        &self,
        organization: Option<OrganizationId>,
        name_holds: Option<FoldedName>,
        bound: FacetsBound,
    ) -> Result<Option<Vec<LibraryFacet>>, ArtifactStoreError> {
        let name_holds = name_holds.filter(|part| !part.as_str().is_empty());
        Ok(self.records.facets(organization, name_holds, bound).await?)
    }

    pub async fn mark_opened(&self, mark: OpenedMark) -> Result<Marked, ArtifactStoreError> {
        Ok(self.records.mark_opened(mark).await?)
    }

    pub async fn read(
        &self,
        id: ArtifactId,
        version: u32,
        offset: u64,
        max_bytes: usize,
    ) -> Result<(ArtifactVersion, Vec<u8>), ArtifactStoreError> {
        let (version, blob) = self
            .records
            .version(id, version)
            .await?
            .ok_or(ArtifactStoreError::NotFound)?;
        match self.bytes.read(blob, offset, max_bytes).await {
            Ok(content) => Ok((version, content)),
            Err(BytesError::Missing)
                if self.records.version(id, version.number).await?.is_none() =>
            {
                Err(ArtifactStoreError::NotFound)
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn read_published(
        &self,
        conversation: ConversationId,
        file: PublishedFile,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, ArtifactStoreError> {
        let find = || self.records.published(conversation.clone(), file.clone());
        let (_, blob) = find().await?.ok_or(ArtifactStoreError::NotFound)?;
        match self.bytes.read(blob, offset, max_bytes).await {
            Ok(content) => Ok(content),
            Err(BytesError::Missing) if find().await?.is_none() => {
                Err(ArtifactStoreError::NotFound)
            }
            Err(error) => Err(error.into()),
        }
    }

    pub fn supports_local_pin_sweep(&self) -> bool {
        self.bytes.supports_local_pin_sweep()
    }

    pub async fn sweep(&self) -> Result<usize, ArtifactStoreError> {
        let removed_left = self.clear_removed().await?;
        if !self.bytes.supports_local_pin_sweep() {
            return Ok(removed_left);
        }
        let listed = self.bytes.list().await?;
        let pinned = self.pins.all();
        let named = self.records.named_blobs().await?;
        let mut left = removed_left;
        for blob in listed {
            if !pinned.contains(&blob) && !named.contains(&blob) {
                left += usize::from(!remove(&*self.bytes, blob).await);
            }
        }
        Ok(left)
    }

    async fn cleared(&self) -> bool {
        match self.clear_removed().await {
            Ok(0) => true,
            Ok(_) => false,
            Err(error) => {
                tracing::warn!(%error, "removed artifact files stay for the next deletion or sweep");
                false
            }
        }
    }

    async fn clear_removed(&self) -> Result<usize, ArtifactStoreError> {
        let owed = self.records.removed_blobs().await?;
        let asked = owed.len();
        let mut gone = Vec::with_capacity(asked);
        for blob in owed {
            if remove(&*self.bytes, blob).await {
                gone.push(blob);
            }
        }
        let left = asked - gone.len();
        if !gone.is_empty() {
            self.records.forget_blobs(gone).await?;
        }
        Ok(left)
    }
}

async fn change<T: Send + 'static>(
    changes: watch::Sender<u64>,
    work: impl Future<Output = Result<T, ArtifactStoreError>> + Send + 'static,
) -> Result<T, ArtifactStoreError> {
    finish(async move {
        let _tells = TellsWhenOver(changes);
        work.await
    })
    .await
}

async fn finish<T: Send + 'static>(
    work: impl Future<Output = Result<T, ArtifactStoreError>> + Send + 'static,
) -> Result<T, ArtifactStoreError> {
    tokio::spawn(work).await.map_err(|error| {
        ArtifactStoreError::Records(RecordsError::Unavailable(format!(
            "an artifact step ended early: {error}"
        )))
    })?
}
