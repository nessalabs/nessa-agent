use crate::{RecordReadStatus, RecordStreamIdentity};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{
    ChangeWatchError, CommittedChangeWatch, StorageError,
};
use nessa_sync::replication::{
    application::SourceError,
    domain::{Id, Page, PageRequest, Scope},
};
use std::{future::Future, pin::Pin};

pub type RecordStreamFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, StorageError>> + Send + 'a>>;

pub trait RecordStreams: Send + Sync {
    fn identity<'a>(
        &'a self,
        session: &'a SessionId,
        origin: Id,
    ) -> RecordStreamFuture<'a, Option<RecordStreamIdentity>>;

    fn open_expected<'a>(
        &'a self,
        session: &'a SessionId,
        expected: &'a RecordStreamIdentity,
    ) -> RecordStreamFuture<'a, Box<dyn OpenRecordStream>>;

    fn wait_for_release(&self, identity: &RecordStreamIdentity, stopped: &dyn Fn() -> bool);

    fn wake_waiters(&self);
}

pub trait OpenRecordStream: Send {
    fn scope(&self, receiver: Id, access_epoch: Id) -> Scope;

    fn head(&mut self, scope: &Scope) -> Result<RecordReadStatus<u64>, SourceError>;

    fn page(&mut self, request: &PageRequest) -> Result<RecordReadStatus<Page>, SourceError>;
}

pub trait CommittedChanges: Send + Sync {
    fn watch(&self, session: &SessionId) -> Result<CommittedChangeWatch, ChangeWatchError>;

    fn watch_any(&self) -> Result<CommittedChangeWatch, ChangeWatchError>;
}
