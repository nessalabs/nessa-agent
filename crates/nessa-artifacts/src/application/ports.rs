use super::{
    ArrangeAsk, Arranged, Artifact, ArtifactOwner, ArtifactVersion, ArtifactWrite, AuditEntry,
    Changed, ChatArtifacts, ChatLink, CommentWrite, CommentWritten, CommentsRead, FacetsBound,
    Folder, FolderAuditEntry, FolderWalk, Keeping, KeptPage, LibraryFacet, LibraryWalk, Linked,
    LinkedArtifact, ListedArtifact, ListedFolder, Marked, OpenedMark, PageKeep, Released,
    RemovedArtifact, RepliesRead, RequestScope, UnlinkBy, WriteRequest, Written,
};
use crate::domain::{
    BlobName, CommentId, CommentRefusal, FirstLine, FoldedName, FolderId, ProjectId, Refusal,
    RoomLeft,
};
use async_trait::async_trait;
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, PublishedFile},
};
use nessa_auth_ports::domain::{OrganizationId, Owner};
use nessa_conversation_core::ConversationId;
use std::{
    collections::{HashMap, HashSet},
    fmt,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredFile {
    pub blob: BlobName,
    pub digest: Sha256Digest,
    pub size: u64,
    pub first_line: Option<FirstLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordsError {
    Refused(Refusal),
    CommentRefused(CommentRefusal),
    Deposed,
    Unavailable(String),
    Corrupt(String),
}

impl fmt::Display for RecordsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => write!(formatter, "refused: {refusal:?}"),
            Self::CommentRefused(refusal) => write!(formatter, "comment refused: {refusal:?}"),
            Self::Deposed => formatter.write_str("another gateway owns the artifact store"),
            Self::Unavailable(detail) => write!(formatter, "artifact store unavailable: {detail}"),
            Self::Corrupt(detail) => write!(formatter, "artifact store corrupt: {detail}"),
        }
    }
}

impl std::error::Error for RecordsError {}

#[async_trait]
pub trait ArtifactRecords: Send + Sync {
    async fn write(&self, write: ArtifactWrite, file: StoredFile) -> Result<Written, RecordsError>;

    async fn answered(
        &self,
        scope: RequestScope,
        author: ActionContext,
        request: WriteRequest,
    ) -> Result<Option<Written>, RecordsError>;

    async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Linked, RecordsError>;

    async fn unlink(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        standing: UnlinkBy,
        at_ms: u64,
    ) -> Result<Linked, RecordsError>;

    async fn delete(
        &self,
        id: ArtifactId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<RemovedArtifact, RecordsError>;

    async fn release_chat(
        &self,
        conversation: ConversationId,
        owner: ArtifactOwner,
        artifacts: ChatArtifacts,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Released, RecordsError>;

    async fn move_owner(
        &self,
        conversation: ConversationId,
        to: Owner,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Vec<Changed>, RecordsError>;

    async fn arrange(&self, ask: ArrangeAsk) -> Result<Arranged, RecordsError>;

    async fn arranged(&self, ask: ArrangeAsk) -> Result<Option<Arranged>, RecordsError>;

    async fn leave_project(
        &self,
        project: ProjectId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<(), RecordsError>;

    async fn folder(&self, id: FolderId) -> Result<Option<Folder>, RecordsError>;

    async fn folders(&self, walk: FolderWalk) -> Result<Vec<ListedFolder>, RecordsError>;

    async fn folder_audit(&self, id: FolderId) -> Result<Vec<FolderAuditEntry>, RecordsError>;

    async fn owned(
        &self,
        owner: Owner,
        after: Option<ArtifactId>,
        limit: usize,
    ) -> Result<Vec<Changed>, RecordsError>;

    async fn artifact(&self, id: ArtifactId) -> Result<Option<Artifact>, RecordsError>;

    async fn versions(&self, id: ArtifactId) -> Result<Vec<ArtifactVersion>, RecordsError>;

    async fn version(
        &self,
        id: ArtifactId,
        number: u32,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError>;

    async fn in_chat(
        &self,
        conversation: ConversationId,
    ) -> Result<Vec<LinkedArtifact>, RecordsError>;

    async fn chats(&self, id: ArtifactId) -> Result<Vec<ChatLink>, RecordsError>;

    async fn audit(&self, id: ArtifactId) -> Result<Vec<AuditEntry>, RecordsError>;

    async fn comments(&self, id: ArtifactId, after: u64) -> Result<CommentsRead, RecordsError>;

    async fn replies(
        &self,
        id: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<RepliesRead, RecordsError>;

    async fn open_threads(
        &self,
        conversation: ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, RecordsError>;

    async fn room_left(
        &self,
        id: ArtifactId,
        conversation: Option<ConversationId>,
    ) -> Result<Option<RoomLeft>, RecordsError>;

    async fn holds_thread(&self, id: ArtifactId, thread: CommentId) -> Result<bool, RecordsError>;

    async fn comment(&self, write: CommentWrite) -> Result<CommentWritten, RecordsError>;

    async fn walk(&self, walk: LibraryWalk) -> Result<Vec<ListedArtifact>, RecordsError>;

    async fn facets(
        &self,
        organization: Option<OrganizationId>,
        name_holds: Option<FoldedName>,
        bound: FacetsBound,
    ) -> Result<Option<Vec<LibraryFacet>>, RecordsError>;

    async fn mark_opened(&self, mark: OpenedMark) -> Result<Marked, RecordsError>;
    async fn keep_page(&self, keep: PageKeep) -> Result<Keeping, RecordsError>;
    async fn drop_page(&self, person: String, artifact: ArtifactId) -> Result<(), RecordsError>;
    async fn kept_pages(&self, person: String) -> Result<Vec<KeptPage>, RecordsError>;

    async fn published(
        &self,
        conversation: ConversationId,
        file: PublishedFile,
    ) -> Result<Option<(ArtifactVersion, BlobName)>, RecordsError>;

    async fn named_blobs(&self) -> Result<HashSet<BlobName>, RecordsError>;

    async fn removed_blobs(&self) -> Result<Vec<BlobName>, RecordsError>;

    async fn forget_blobs(&self, blobs: Vec<BlobName>) -> Result<(), RecordsError>;

    fn initial_event_cursor(&self) -> Option<EventCursor> {
        Some(EventCursor::default())
    }

    async fn latest_event_cursor(&self) -> Result<EventCursor, RecordsError> {
        Ok(EventCursor::default())
    }

    async fn remote_events_after(
        &self,
        _after: EventCursor,
        _limit: usize,
    ) -> Result<RemoteEvents, RecordsError> {
        Ok(RemoteEvents::default())
    }

    async fn prune_events(&self, _now_ms: u64) -> Result<(), RecordsError> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventCursor {
    pub xid: u64,
    pub seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactEventKind {
    Change,
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactEvent {
    pub seq: u64,
    pub kind: ArtifactEventKind,
    pub artifact_id: Option<ArtifactId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteEvents {
    pub events: Vec<ArtifactEvent>,
    pub last_cursor: EventCursor,
    pub has_more: bool,
    pub lagged: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BytesError {
    Missing,
    Unavailable(String),
}

impl fmt::Display for BytesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => formatter.write_str("the artifact's bytes are missing"),
            Self::Unavailable(detail) => {
                write!(formatter, "artifact bytes unavailable: {detail}")
            }
        }
    }
}

impl std::error::Error for BytesError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedBlob {
    pub blob: BlobName,
    pub modified_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedPage {
    pub blobs: Vec<ListedBlob>,
    pub next: Option<String>,
}

#[async_trait]
pub trait ArtifactBytes: Send + Sync {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError>;

    async fn read(
        &self,
        blob: BlobName,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BytesError>;

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError>;

    async fn list(&self) -> Result<Vec<ListedBlob>, BytesError>;

    async fn list_page(&self, after: Option<&str>, limit: usize) -> Result<ListedPage, BytesError> {
        let _ = limit;
        if after.is_some() {
            return Ok(ListedPage {
                blobs: Vec::new(),
                next: None,
            });
        }
        Ok(ListedPage {
            blobs: self.list().await?,
            next: None,
        })
    }

    fn sweep_grace(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}
