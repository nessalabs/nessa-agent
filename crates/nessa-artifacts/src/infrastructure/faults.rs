use crate::application::{
    ArrangeAsk, Arranged, Artifact, ArtifactOwner, ArtifactVersion, ArtifactWrite, AuditEntry,
    Changed, ChatArtifacts, ChatLink, CommentWrite, CommentWritten, CommentsRead, FacetsBound,
    Folder, FolderAuditEntry, FolderWalk, Keeping, KeptPage, LibraryFacet, LibraryWalk, Linked,
    LinkedArtifact, ListedArtifact, ListedFolder, Marked, OpenedMark, PageKeep, Released,
    RemovedArtifact, RepliesRead, RequestScope, UnlinkBy, WriteRequest, Written,
};
use crate::application::{ArtifactBytes, ArtifactRecords, BytesError, RecordsError, StoredFile};
use crate::domain::{BlobName, CommentId, FoldedName, FolderId, ProjectId, RoomLeft};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, PublishedFile},
};
use nessa_auth_ports::domain::{OrganizationId, Owner};
use nessa_conversation_core::ConversationId;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    future::Future,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::Semaphore;

#[derive(Clone, Debug)]
pub struct Gate(Arc<(Semaphore, Semaphore)>);

impl Default for Gate {
    fn default() -> Self {
        Self(Arc::new((Semaphore::new(0), Semaphore::new(0))))
    }
}

impl Gate {
    pub fn open(&self) {
        self.0 .1.add_permits(1);
    }

    pub async fn reached(&self) {
        taken(&self.0 .0).await;
    }

    async fn pass(&self) {
        self.0 .0.add_permits(1);
        taken(&self.0 .1).await;
    }
}

#[derive(Clone, Debug)]
pub enum RecordsFault {
    Offline,
    Deposed,
    Malformed,
    CommentRefused,
    OutcomeLost,
    PanicsAfter,
    Slow(Gate),
    SlowAnswer(Gate),
}

#[derive(Clone, Debug)]
pub enum BytesFault {
    Offline,
    Absent,
    Slow(Gate),
}

#[derive(Debug)]
pub struct Faults<F>(Arc<Mutex<VecDeque<F>>>);

impl<F> Clone for Faults<F> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<F> Default for Faults<F> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<F> Faults<F> {
    pub fn next(&self, fault: F) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(fault);
    }

    fn take(&self) -> Option<F> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
    }
}

async fn taken(gate: &Semaphore) {
    if let Ok(permit) = gate.acquire().await {
        permit.forget();
    }
}

pub struct FaultyRecords {
    inner: Arc<dyn ArtifactRecords>,
    faults: Faults<RecordsFault>,
}

impl FaultyRecords {
    pub fn new(inner: Arc<dyn ArtifactRecords>, faults: Faults<RecordsFault>) -> Self {
        Self { inner, faults }
    }

    async fn through<T>(
        &self,
        call: impl Future<Output = Result<T, RecordsError>> + Send,
    ) -> Result<T, RecordsError> {
        match self.faults.take() {
            None => call.await,
            Some(RecordsFault::Offline) => Err(RecordsError::Unavailable("offline".into())),
            Some(RecordsFault::Deposed) => Err(RecordsError::Deposed),
            Some(RecordsFault::Malformed) => Err(RecordsError::Corrupt("malformed".into())),
            Some(RecordsFault::CommentRefused) => Err(RecordsError::CommentRefused(
                crate::domain::CommentRefusal::ThreadGone,
            )),
            Some(RecordsFault::OutcomeLost) => {
                let _ = call.await;
                Err(RecordsError::Unavailable("the outcome was lost".into()))
            }
            Some(RecordsFault::PanicsAfter) => {
                let _ = call.await;
                panic!("the records adapter panicked after its call")
            }
            Some(RecordsFault::SlowAnswer(gate)) => {
                let answer = call.await;
                gate.pass().await;
                answer
            }
            Some(RecordsFault::Slow(gate)) => {
                gate.pass().await;
                call.await
            }
        }
    }
}

#[async_trait]
impl ArtifactRecords for FaultyRecords {
    async fn write(&self, write: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError> {
        self.through(self.inner.write(write, file)).await
    }

    async fn answered(
        &self,
        scope: RequestScope,
        author: ActionContext,
        request: WriteRequest,
    ) -> Result<Option<Written>, RecordsError> {
        self.through(self.inner.answered(scope, author, request))
            .await
    }

    async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Linked, RecordsError> {
        self.through(self.inner.link(id, conversation, by, at_ms))
            .await
    }

    async fn unlink(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        standing: UnlinkBy,
        at_ms: u64,
    ) -> Result<Linked, RecordsError> {
        self.through(self.inner.unlink(id, conversation, by, standing, at_ms))
            .await
    }

    async fn delete(
        &self,
        id: ArtifactId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<RemovedArtifact, RecordsError> {
        self.through(self.inner.delete(id, by, at_ms)).await
    }

    async fn release_chat(
        &self,
        conversation: ConversationId,
        owner: ArtifactOwner,
        artifacts: ChatArtifacts,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Released, RecordsError> {
        self.through(
            self.inner
                .release_chat(conversation, owner, artifacts, by, at_ms),
        )
        .await
    }

    async fn move_owner(
        &self,
        conversation: ConversationId,
        to: Owner,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Vec<Changed>, RecordsError> {
        self.through(self.inner.move_owner(conversation, to, by, at_ms))
            .await
    }

    async fn arrange(&self, ask: ArrangeAsk) -> Result<Arranged, RecordsError> {
        self.through(self.inner.arrange(ask)).await
    }

    async fn arranged(&self, ask: ArrangeAsk) -> Result<Option<Arranged>, RecordsError> {
        self.through(self.inner.arranged(ask)).await
    }

    async fn leave_project(
        &self,
        project: ProjectId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<(), RecordsError> {
        self.through(self.inner.leave_project(project, by, at_ms))
            .await
    }

    async fn folder(&self, id: FolderId) -> Result<Option<Folder>, RecordsError> {
        self.through(self.inner.folder(id)).await
    }

    async fn folders(&self, walk: FolderWalk) -> Result<Vec<ListedFolder>, RecordsError> {
        self.through(self.inner.folders(walk)).await
    }

    async fn folder_audit(&self, id: FolderId) -> Result<Vec<FolderAuditEntry>, RecordsError> {
        self.through(self.inner.folder_audit(id)).await
    }

    async fn owned(
        &self,
        owner: Owner,
        after: Option<ArtifactId>,
        limit: usize,
    ) -> Result<Vec<Changed>, RecordsError> {
        self.through(self.inner.owned(owner, after, limit)).await
    }

    async fn artifact(&self, id: ArtifactId) -> Result<Option<Artifact>, RecordsError> {
        self.through(self.inner.artifact(id)).await
    }

    async fn versions(&self, id: ArtifactId) -> Result<Vec<ArtifactVersion>, RecordsError> {
        self.through(self.inner.versions(id)).await
    }

    async fn version(
        &self,
        id: ArtifactId,
        number: u32,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
        self.through(self.inner.version(id, number)).await
    }

    async fn in_chat(
        &self,
        conversation: ConversationId,
    ) -> Result<Vec<LinkedArtifact>, RecordsError> {
        self.through(self.inner.in_chat(conversation)).await
    }

    async fn chats(&self, id: ArtifactId) -> Result<Vec<ChatLink>, RecordsError> {
        self.through(self.inner.chats(id)).await
    }

    async fn audit(&self, id: ArtifactId) -> Result<Vec<AuditEntry>, RecordsError> {
        self.through(self.inner.audit(id)).await
    }

    async fn comments(&self, id: ArtifactId, after: u64) -> Result<CommentsRead, RecordsError> {
        self.through(self.inner.comments(id, after)).await
    }

    async fn replies(
        &self,
        id: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<RepliesRead, RecordsError> {
        self.through(self.inner.replies(id, thread, before)).await
    }

    async fn open_threads(
        &self,
        conversation: ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, RecordsError> {
        self.through(self.inner.open_threads(conversation)).await
    }

    async fn room_left(
        &self,
        id: ArtifactId,
        conversation: Option<ConversationId>,
    ) -> Result<Option<RoomLeft>, RecordsError> {
        self.through(self.inner.room_left(id, conversation)).await
    }

    async fn holds_thread(&self, id: ArtifactId, thread: CommentId) -> Result<bool, RecordsError> {
        self.through(self.inner.holds_thread(id, thread)).await
    }

    async fn comment(&self, write: CommentWrite) -> Result<CommentWritten, RecordsError> {
        self.through(self.inner.comment(write)).await
    }

    async fn walk(&self, walk: LibraryWalk) -> Result<Vec<ListedArtifact>, RecordsError> {
        self.through(self.inner.walk(walk)).await
    }

    async fn facets(
        &self,
        organization: Option<OrganizationId>,
        name_holds: Option<FoldedName>,
        bound: FacetsBound,
    ) -> Result<Option<Vec<LibraryFacet>>, RecordsError> {
        self.through(self.inner.facets(organization, name_holds, bound))
            .await
    }

    async fn mark_opened(&self, mark: OpenedMark) -> Result<Marked, RecordsError> {
        self.through(self.inner.mark_opened(mark)).await
    }

    async fn keep_page(&self, keep: PageKeep) -> Result<Keeping, RecordsError> {
        self.through(self.inner.keep_page(keep)).await
    }

    async fn drop_page(&self, person: String, artifact: ArtifactId) -> Result<(), RecordsError> {
        self.through(self.inner.drop_page(person, artifact)).await
    }

    async fn kept_pages(&self, person: String) -> Result<Vec<KeptPage>, RecordsError> {
        self.through(self.inner.kept_pages(person)).await
    }

    async fn published(
        &self,
        conversation: ConversationId,
        file: PublishedFile,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError> {
        self.through(self.inner.published(conversation, file)).await
    }

    async fn named_blobs(&self) -> Result<HashSet<BlobName>, RecordsError> {
        self.through(self.inner.named_blobs()).await
    }

    async fn removed_blobs(&self) -> Result<Vec<BlobName>, RecordsError> {
        self.through(self.inner.removed_blobs()).await
    }

    async fn forget_blobs(&self, blobs: Vec<BlobName>) -> Result<(), RecordsError> {
        self.through(self.inner.forget_blobs(blobs)).await
    }
}

pub struct FaultyBytes {
    inner: Arc<dyn ArtifactBytes>,
    faults: Faults<BytesFault>,
}

impl FaultyBytes {
    pub fn new(inner: Arc<dyn ArtifactBytes>, faults: Faults<BytesFault>) -> Self {
        Self { inner, faults }
    }

    async fn through<T>(
        &self,
        call: impl Future<Output = Result<T, BytesError>> + Send,
    ) -> Result<T, BytesError> {
        match self.faults.take() {
            None => call.await,
            Some(BytesFault::Offline) => Err(BytesError::Unavailable("offline".into())),
            Some(BytesFault::Absent) => Err(BytesError::Missing),
            Some(BytesFault::Slow(gate)) => {
                gate.pass().await;
                call.await
            }
        }
    }
}

#[async_trait]
impl ArtifactBytes for FaultyBytes {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
        self.through(self.inner.put(blob, bytes)).await
    }

    async fn read(
        &self,
        blob: BlobName,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BytesError> {
        self.through(self.inner.read(blob, offset, max_bytes)).await
    }

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
        self.through(self.inner.remove(blob)).await
    }

    async fn list(&self) -> Result<Vec<crate::application::ListedBlob>, BytesError> {
        self.through(self.inner.list()).await
    }

    async fn list_page(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<crate::application::ListedPage, BytesError> {
        self.through(self.inner.list_page(after, limit)).await
    }

    fn sweep_grace(&self) -> std::time::Duration {
        self.inner.sweep_grace()
    }
}
