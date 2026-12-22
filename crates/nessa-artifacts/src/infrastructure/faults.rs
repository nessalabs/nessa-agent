use crate::application::{
    Artifact, ArtifactVersion, ArtifactWrite, AuditEntry, Changed, ChatArtifacts, ChatLink,
    LinkedArtifact, Released, RemovedArtifact, Written,
};
use crate::application::{ArtifactBytes, ArtifactRecords, BytesError, RecordsError, StoredFile};
use crate::domain::BlobName;
use async_trait::async_trait;
use nessa_auth::domain::Owner;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
use std::{
    collections::{HashSet, VecDeque},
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

    async fn link(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Changed, RecordsError> {
        self.through(self.inner.link(id, conversation, by, at_ms))
            .await
    }

    async fn unlink(
        &self,
        id: ArtifactId,
        conversation: ConversationId,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Changed, RecordsError> {
        self.through(self.inner.unlink(id, conversation, by, at_ms))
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
        owner: Owner,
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
        from: Owner,
        to: Owner,
        by: ActionContext,
        at_ms: u64,
    ) -> Result<Vec<Changed>, RecordsError> {
        self.through(self.inner.move_owner(conversation, from, to, by, at_ms))
            .await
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

    async fn list(&self) -> Result<Vec<BlobName>, BytesError> {
        self.through(self.inner.list()).await
    }
}
