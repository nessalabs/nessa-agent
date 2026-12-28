//! How a host finds, opens and waits for a session's physical records, without naming the store that keeps them.
#![deny(missing_docs)]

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

/// A record store's asynchronous answer. Dropping it authorizes no later read.
pub type RecordStreamFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, StorageError>> + Send + 'a>>;

/// The record streams of one store, shared by every read of the host.
pub trait RecordStreams: Send + Sync {
    /// The stream identity of `session` under the host's stable `origin`, or
    /// `None` if it has no stream. Opens no worker and takes no writer lease.
    fn identity<'a>(
        &'a self,
        session: &'a SessionId,
        origin: Id,
    ) -> RecordStreamFuture<'a, Option<RecordStreamIdentity>>;

    /// Open the stream only if it is still `expected`. A stream that was reset,
    /// deleted or replaced answers [`StorageError::IdentityMismatch`].
    fn open_expected<'a>(
        &'a self,
        session: &'a SessionId,
        expected: &'a RecordStreamIdentity,
    ) -> RecordStreamFuture<'a, Box<dyn OpenRecordStream>>;

    /// Block until `identity`'s discovery entry can be checked out, or `stopped`
    /// answers true. Returning earlier makes the caller ask again without rest.
    fn wait_for_release(&self, identity: &RecordStreamIdentity, stopped: &dyn Fn() -> bool);

    /// Make every [`Self::wait_for_release`] ask its `stopped` again.
    fn wake_waiters(&self);
}

/// One opened stream. Its calls block. Call it and drop it on a thread outside
/// Tokio, so that its work has ended when the drop returns.
pub trait OpenRecordStream: Send {
    /// The exact scope of the opened stream for a receiver the host verified.
    fn scope(&self, receiver: Id, access_epoch: Id) -> Scope;

    /// One bounded step towards the last committed position of `scope`.
    /// A reset after opening is a [`SourceError`].
    fn head(&mut self, scope: &Scope) -> Result<RecordReadStatus<u64>, SourceError>;

    /// One bounded step towards the page that `request` names, with the bounds of
    /// [`Self::head`].
    fn page(&mut self, request: &PageRequest) -> Result<RecordReadStatus<Page>, SourceError>;
}

/// Interest in durable commits. A notice carries no record and no permission.
pub trait CommittedChanges: Send + Sync {
    /// Watch one session. Refused once the store admits no more watches.
    fn watch(&self, session: &SessionId) -> Result<CommittedChangeWatch, ChangeWatchError>;

    /// Watch every session, with the same refusal.
    fn watch_any(&self) -> Result<CommittedChangeWatch, ChangeWatchError>;
}
