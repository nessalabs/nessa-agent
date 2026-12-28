use crate::{NessaRecordSource, RecordStorage};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchError, CommittedChangeWatch};
use nessa_session_records::{
    CommittedChanges, OpenRecordStream, RecordReadStatus, RecordStreamFuture, RecordStreamIdentity,
    RecordStreams,
};
use nessa_sync::replication::{
    application::SourceError,
    domain::{Id, Page, PageRequest, Scope},
};

impl RecordStreams for RecordStorage {
    fn identity<'a>(
        &'a self,
        session: &'a SessionId,
        origin: Id,
    ) -> RecordStreamFuture<'a, Option<RecordStreamIdentity>> {
        Box::pin(self.record_identity(session, origin))
    }

    fn open_expected<'a>(
        &'a self,
        session: &'a SessionId,
        expected: &'a RecordStreamIdentity,
    ) -> RecordStreamFuture<'a, Box<dyn OpenRecordStream>> {
        Box::pin(async move {
            let source = self.record_source_expected(session, expected).await?;
            Ok(Box::new(source) as Box<dyn OpenRecordStream>)
        })
    }

    fn wait_for_release(&self, identity: &RecordStreamIdentity, stopped: &dyn Fn() -> bool) {
        self.wait_for_discovery_release(identity, stopped);
    }

    fn wake_waiters(&self) {
        self.wake_discovery_waiters();
    }
}

impl OpenRecordStream for NessaRecordSource {
    fn scope(&self, receiver: Id, access_epoch: Id) -> Scope {
        NessaRecordSource::scope(self, receiver, access_epoch)
    }

    fn head(&mut self, scope: &Scope) -> Result<RecordReadStatus<u64>, SourceError> {
        self.bounded_head(scope)
    }

    fn page(&mut self, request: &PageRequest) -> Result<RecordReadStatus<Page>, SourceError> {
        self.bounded_page(request)
    }
}

impl CommittedChanges for RecordStorage {
    fn watch(&self, session: &SessionId) -> Result<CommittedChangeWatch, ChangeWatchError> {
        self.watch_committed(session)
    }

    fn watch_any(&self) -> Result<CommittedChangeWatch, ChangeWatchError> {
        self.watch_any_committed()
    }
}
