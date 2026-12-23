//! A turn the agent finished just before the gateway died is told as finished:
//! its watcher gets the report, and a stop of it finds nothing left to stop.
use super::*;
use crate::application::{ReportRegistration, ThreadReport};
use crate::infrastructure::LocalThreadReports;
use nessa_sdk::application::agent_execution::{
    commands::MutationOutcome,
    sessions::{
        SessionChange, SessionLoad, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit,
        SessionStorage, SessionStorageLease, StorageError, StorageFuture,
    },
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::session_storage::RecordStorage;

/// Keeps nothing after an agent's report on its turn, as if the process had
/// died there.
struct DiesAfterTheReport {
    died: Arc<AtomicBool>,
    inner: Arc<InMemoryStorage>,
}
impl SessionStorage for DiesAfterTheReport {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(DyingLease {
                died: self.died.clone(),
                inner: self.inner.open(id).await?,
            }) as Box<dyn SessionStorageLease>)
        })
    }
}

struct DyingLease {
    died: Arc<AtomicBool>,
    inner: Box<dyn SessionStorageLease>,
}
impl SessionStorageLease for DyingLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        let reports = units
            .iter()
            .flat_map(SessionSaveUnit::changes)
            .any(|change| matches!(change, SessionChange::ProviderReport { .. }));
        let died = self.died.load(Ordering::SeqCst);
        self.died.fetch_or(reports, Ordering::SeqCst);
        if died {
            return Box::pin(async { Err(StorageError::Io("the process died".into())) });
        }
        self.inner.save_changes(binding, units)
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

/// A gateway that died after the agent said it had finished `work`, and before
/// the turn's result was saved.
async fn died_after_the_report(durable: &Durable) -> ConversationId {
    let died = Arc::new(AtomicBool::new(false));
    let dying = Arc::new(DiesAfterTheReport {
        died: died.clone(),
        inner: durable.storage.clone(),
    });
    let service = durable.start_on(dying, FailureBackoff::default());
    let (id, release) = running_turn(&service, durable).await;
    *durable.provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Completed)];
    *durable.provider.execution_reply.lock().unwrap() = Some(ProviderExecutionReply::Finished(
        ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        ),
    ));
    release.send(()).unwrap();
    until(|| died.load(Ordering::SeqCst)).await;
    let _the_store_is_gone = tokio::time::timeout(BOUND, service.shutdown()).await.unwrap();
    drop(service);
    durable.marks.mark(&id).await.unwrap();
    let saved = durable
        .storage
        .read_committed(conversation_session(&id))
        .await
        .unwrap()
        .unwrap();
    let record = &saved.snapshot().unwrap().invocations[0];
    assert!(record.provider_report.is_some());
    assert!(record.result.is_none());
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_018_a_finished_thread_turn_reports_that_it_finished_after_the_restart() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("reports");
    nessa_local_storage::create_directory(&private).unwrap();
    let durable = Durable::new();
    let child = died_after_the_report(&durable).await;
    let service = durable.start();
    service.bind_commands(Arc::new(
        RecordStorage::new(directory.path().join("records")).unwrap(),
    ));
    service.bind_thread_reports(Arc::new(
        LocalThreadReports::open(&private.join("reports.sqlite3")).unwrap(),
    ));
    let parent = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let requested = crate::application::RequestedConversation::default();
    let created = service.create(parent.clone(), caller("parent"), requested);
    created.await.unwrap();
    let report = ThreadReport {
        parent: parent.clone(),
        caller: caller("report"),
        execution: "report".into(),
    };
    let registered = service.report_thread_turn(child.clone(), "work".into(), report);
    assert_eq!(registered.await, ReportRegistration::Registered);
    assert_eq!(service.resume_unfinished().await.unwrap(), 1);
    let told = || {
        let texts = durable.texts();
        texts
            .into_iter()
            .find(|text| text.starts_with("[Thread report]"))
    };
    until(|| told().is_some()).await;
    let told = told().unwrap();
    assert!(told.contains(": completed."), "{told}");
    until(|| !durable.marks.holds(&child)).await;
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_018_a_stop_of_a_finished_turn_after_the_restart_says_it_was_over() {
    let directory = tempfile::tempdir().unwrap();
    let commands = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let durable = Durable::new();
    let id = died_after_the_report(&durable).await;
    let service = durable.start();
    service.bind_commands(commands.clone());
    let stopped = service.stop_command(commands, id.clone(), caller("stop"), "work".into());
    let receipt = tokio::time::timeout(BOUND, stopped).await.unwrap().unwrap();
    assert_eq!(receipt.outcome(), Some(MutationOutcome::AlreadyFinal));
    let view = service.read(id, caller("read")).await.unwrap();
    assert_eq!(view.messages[0].status, ConversationMessageStatus::Completed);
    assert_eq!(durable.texts().len(), 1);
    service.shutdown().await.unwrap();
}
