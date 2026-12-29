use crate::domain::{
    Author, Caller, CheckpointError, CheckpointPolicy, CheckpointRecord, DocId, DocLeaseGrant,
    LeaseEpoch, LeaseRefusal, NoRoom, PersonId, Request, RequestId, SessionNumber, ThreadId,
    WorkerId, WriterId,
};
use async_trait::async_trait;
use nessa_docs_core::edits::Splice;
use nessa_docs_core::version_ledger::{OwedVersion, VersionBy};
use nessa_sync::shared_log::application::{Event, Events, Inspected, MergeProblem};
use nessa_sync::shared_log::domain::Growth;
use std::any::Any;
use std::sync::Arc;

pub type LiveEvent = Event<Author>;
pub type LiveEvents = Events<Author>;

pub trait DocMerge: Send + Sync {
    fn open(&self, writer: WriterId) -> Result<Box<dyn MergedDoc>, MergeProblem>;

    fn adds(&self, splice: &Splice) -> Growth;
}

pub trait MergedDoc: Any + Send + Sync {
    fn text(&self) -> String;

    fn state(&self) -> Vec<u8>;

    fn lacking(&self, have: Option<&[u8]>) -> Result<Vec<u8>, MergeProblem>;

    fn missing_in(&self, other: &dyn MergedDoc) -> Result<Option<Vec<u8>>, MergeProblem>;

    fn inspect(&self, change: &[u8]) -> Result<Inspected, MergeProblem>;

    fn merge(&mut self, change: &[u8]) -> Result<Option<Vec<u8>>, MergeProblem>;

    fn splice(&mut self, splices: &[Splice]) -> Result<Option<Vec<u8>>, MergeProblem>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocLogError {
    Gone,
    Superseded,
    Corrupt(String),
    Unavailable(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedChange {
    pub seq: u64,
    pub change: Vec<u8>,
    pub author: Option<Author>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwedRecord {
    pub after: u64,
    pub owed: OwedVersion,
    pub thread: Option<ThreadId>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimedLog {
    pub session: SessionNumber,
    pub writer: WriterId,
    pub head: u64,
    pub versioned: u64,
    pub copied: u64,
    pub version: u32,
    pub owed: Vec<OwedRecord>,
    pub changes: Vec<SavedChange>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogEntry {
    pub head: u64,
    pub change: Option<Vec<u8>>,
    pub author: Option<Author>,
    pub request: Option<(PersonId, Request)>,
    pub answer: Option<u32>,
    pub thread: Option<ThreadId>,
    pub at_ms: u64,
    pub owes: Vec<OwedVersion>,
    pub version: Option<u32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoggedDoc {
    pub doc: DocId,
    pub unsettled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receipt {
    pub ask: String,
    pub seq: u64,
    pub version: Option<u32>,
}

pub trait Draws: Send + Sync {
    fn draw(&self) -> Result<u32, DocLogError>;
}

#[async_trait]
pub trait DocLog: Send + Sync {
    async fn claim(&self, doc: &DocId) -> Result<ClaimedLog, DocLogError>;

    async fn write(
        &self,
        doc: &DocId,
        session: SessionNumber,
        entry: LogEntry,
    ) -> Result<(), DocLogError>;

    async fn new_writer(
        &self,
        doc: &DocId,
        session: SessionNumber,
        person: &PersonId,
    ) -> Result<WriterId, DocLogError>;

    async fn hold_outside_writer(
        &self,
        doc: &DocId,
        session: SessionNumber,
        writer: WriterId,
        person: &PersonId,
    ) -> Result<PersonId, DocLogError>;

    async fn holder(&self, doc: &DocId, writer: WriterId) -> Result<Option<PersonId>, DocLogError>;

    async fn receipt(
        &self,
        doc: &DocId,
        person: &PersonId,
        request: &RequestId,
    ) -> Result<Option<Receipt>, DocLogError>;

    async fn version_made(
        &self,
        doc: &DocId,
        session: SessionNumber,
        seq: u64,
        version: u32,
    ) -> Result<(), DocLogError>;

    async fn capped(&self, doc: &DocId, session: SessionNumber) -> Result<(), DocLogError>;

    async fn copy(
        &self,
        doc: &DocId,
        session: SessionNumber,
        through: u64,
        kept: Vec<SavedChange>,
    ) -> Result<(), DocLogError>;

    async fn drop_doc(&self, doc: &DocId) -> Result<(), DocLogError>;

    async fn docs(
        &self,
        after: Option<&DocId>,
        limit: usize,
    ) -> Result<Vec<LoggedDoc>, DocLogError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionRefusal {
    Gone,
    NotADocument,
    NoRoom(NoRoom),
    MovedOn,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionsLeft {
    pub versions: u32,
    pub bytes: u64,
}

impl VersionsLeft {
    pub(super) fn holds<'a>(self, texts: impl Iterator<Item = &'a str>) -> Result<(), NoRoom> {
        let sizes = texts.map(|text| text.len() as u64);
        let (versions, bytes) = sizes.fold((0, 0), |(n, sum), size| (n + 1, sum + size));
        if versions > self.versions {
            return Err(NoRoom::Versions);
        }
        if bytes > self.bytes {
            return Err(NoRoom::Storage);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewestVersion {
    pub version: u32,
    pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewVersion {
    pub seq: u64,
    pub base: u32,
    pub text: Arc<str>,
    pub by: VersionBy,
    pub thread: Option<ThreadId>,
    pub contributors: Vec<Author>,
    pub at_ms: u64,
}

#[async_trait]
pub trait DocVersions: Send + Sync {
    async fn newest(&self, doc: &DocId) -> Result<NewestVersion, VersionRefusal>;

    async fn left(&self, doc: &DocId) -> Result<VersionsLeft, VersionRefusal>;

    async fn has_thread(&self, doc: &DocId, thread: &ThreadId) -> Result<bool, VersionRefusal>;

    async fn record(&self, doc: &DocId, version: NewVersion) -> Result<u32, VersionRefusal>;
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AccessAsk {
    Read,
    Write,
}

#[async_trait]
pub trait DocAccess: Send + Sync {
    async fn may(&self, doc: &DocId, caller: &Caller, ask: AccessAsk) -> Option<bool>;
}

pub trait DocClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

#[async_trait]
pub trait DocLeases: Send + Sync {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal>;

    async fn renew(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal>;

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal>;

    async fn verify(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
    ) -> Result<(), LeaseRefusal>;
}

#[async_trait]
pub trait DocCheckpoints: Send + Sync {
    async fn write_checkpoint(
        &self,
        doc: &DocId,
        record: &CheckpointRecord,
    ) -> Result<(), CheckpointError>;

    async fn latest_checkpoint(
        &self,
        doc: &DocId,
    ) -> Result<Option<CheckpointRecord>, CheckpointError>;

    async fn list_checkpoints(&self, doc: &DocId) -> Result<Vec<u64>, CheckpointError>;

    async fn prune_old(&self, doc: &DocId, keep_last: usize) -> Result<usize, CheckpointError>;
}

pub async fn compact_and_prune(
    checkpoints: &dyn DocCheckpoints,
    doc: &DocId,
    record: &CheckpointRecord,
    policy: CheckpointPolicy,
) -> Result<usize, CheckpointError> {
    checkpoints.write_checkpoint(doc, record).await?;
    checkpoints.prune_old(doc, policy.keep_last()).await
}

#[derive(Clone)]
pub struct DocPorts {
    pub merge: Arc<dyn DocMerge>,
    pub log: Arc<dyn DocLog>,
    pub versions: Arc<dyn DocVersions>,
    pub access: Arc<dyn DocAccess>,
    pub clock: Arc<dyn DocClock>,
    pub document_bytes: usize,
}
