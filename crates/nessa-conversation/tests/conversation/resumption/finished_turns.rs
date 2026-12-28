use super::super::faulty_storage::{Fault, FaultyStorage};
use super::super::sending::settled_turns::{in_record, invocation, Found, SettledHistory};
use super::*;
use crate::application::session_key::conversation_session;
use crate::application::{PendingReport, ReportRegistration, ThreadReport, ThreadReportStore};
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_domain::agent_execution::executions::Resumption;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::commands::MutationOutcome;
use nessa_session_store::RecordStorage;
use uuid::Uuid;

#[derive(Default)]
struct WaitingReports(StdMutex<Vec<PendingReport>>);
impl ThreadReportStore for WaitingReports {
    fn save(&self, report: &PendingReport) -> ConversationFuture<'_, bool> {
        let mut rows = self.0.lock().unwrap();
        let waits = rows
            .iter()
            .any(|row| row.report.execution == report.report.execution);
        if !waits {
            rows.push(report.clone());
        }
        Box::pin(async move { Ok(!waits) })
    }
    fn settle(&self, child: &ConversationId, report: &str) -> ConversationFuture<'_, ()> {
        let mut rows = self.0.lock().unwrap();
        rows.retain(|row| row.child != *child || row.report.execution != report);
        Box::pin(async { Ok(()) })
    }
    fn forget_conversation(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let mut rows = self.0.lock().unwrap();
        rows.retain(|row| row.child != *id && row.report.parent != *id);
        Box::pin(async { Ok(()) })
    }
    fn pending(&self) -> ConversationFuture<'_, Vec<PendingReport>> {
        let rows = self.0.lock().unwrap().clone();
        Box::pin(async { Ok(rows) })
    }
}

async fn died_after_the_report(durable: &Durable) -> ConversationId {
    let died = Arc::new(AtomicBool::new(false));
    let dying = Arc::new(FaultyStorage {
        fault: Fault::DiesAfterTheReport { died: died.clone() },
        inner: durable.storage.clone(),
    });
    let service = durable.start_on(dying, FailureBackoff::default());
    let (id, release) = running_turn(&service, durable).await;
    *durable.provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Completed)];
    *durable.provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        )));
    release.send(()).unwrap();
    until(|| died.load(Ordering::SeqCst)).await;
    until(|| durable.marks.failures(&id) == Some(1)).await;
    let _the_store_is_gone = tokio::time::timeout(BOUND, service.shutdown())
        .await
        .unwrap();
    drop(service);
    durable.marks.clear(&id).await.unwrap();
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

async fn the_parent_is_told(
    durable: &Durable,
    child: ConversationId,
    storage: Arc<dyn SessionStorage>,
) {
    let directory = tempfile::tempdir().unwrap();
    let service = durable.start_on_wired(
        storage,
        FailureBackoff::default(),
        crate::application::ConversationWiring {
            commands: Some(Arc::new(
                RecordStorage::new(directory.path().join("records")).unwrap(),
            )),
            thread_reports: Some(Arc::new(WaitingReports::default())),
            ..Default::default()
        },
    );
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
async fn spec_embed_018_a_finished_thread_turn_reports_that_it_finished_after_the_restart() {
    let durable = Durable::new();
    let child = died_after_the_report(&durable).await;
    the_parent_is_told(&durable, child, durable.storage.clone()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_018_a_finished_turn_is_reported_though_its_ending_saved_only_later() {
    let durable = Durable::new();
    let child = died_after_the_report(&durable).await;
    let refused = Arc::new(AtomicBool::new(false));
    let storage = Arc::new(FaultyStorage {
        fault: Fault::RefusesOneSettlement {
            refused: refused.clone(),
        },
        inner: durable.storage.clone(),
    });
    the_parent_is_told(&durable, child, storage).await;
    assert!(refused.load(Ordering::SeqCst));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_018_a_stop_of_a_finished_turn_after_the_restart_says_it_was_over() {
    let directory = tempfile::tempdir().unwrap();
    let commands = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let durable = Durable::new();
    let id = died_after_the_report(&durable).await;
    let service = durable.start_with_wiring(crate::application::ConversationWiring {
        commands: Some(commands.clone()),
        ..Default::default()
    });
    let stopped = service.stop_command(commands, id.clone(), caller("stop"), "work".into());
    let receipt = tokio::time::timeout(BOUND, stopped).await.unwrap().unwrap();
    assert_eq!(receipt.outcome(), Some(MutationOutcome::AlreadyFinal));
    let view = service.read(id, caller("read")).await.unwrap();
    assert_eq!(
        view.messages[0].status,
        ConversationMessageStatus::Completed
    );
    assert_eq!(durable.texts().len(), 1);
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_018_a_finished_turn_is_settled_though_its_agent_cannot_attach() {
    let durable = Durable::new();
    let id = died_after_the_report(&durable).await;
    *durable.provider.open_failure.lock().unwrap() = Some(AgentError::Unsupported("down".into()));
    let service = durable.start();
    assert_eq!(service.resume_unfinished().await.unwrap(), 1);
    let saved = durable
        .storage
        .read_committed(conversation_session(&id))
        .await
        .unwrap()
        .unwrap();
    let record = &saved.snapshot().unwrap().invocations[0];
    assert_eq!(record.result, Some(Ok(ExecutionOutcome::Completed)));
    assert!(record.ending().is_some());
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_018_a_finished_last_resume_is_not_told_as_interrupted() {
    let durable = Durable::new();
    let id = died_after_the_report(&durable).await;
    let saved = durable
        .storage
        .read_committed(conversation_session(&id))
        .await
        .unwrap()
        .unwrap();
    let mut snapshot = saved.snapshot().unwrap().clone();
    let mut last = snapshot.invocations[0].request.execution_id.clone();
    while let Some(next) = Resumption::of(&last).successor() {
        last = next;
    }
    snapshot.invocations[0].request.execution_id = last.clone();
    snapshot.invocations[0].events.clear();
    let history = SettledHistory::of(&snapshot);
    let record = invocation(&history, last.as_str()).unwrap();
    assert!(matches!(
        in_record(&history, record, false),
        Found::Continuing
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_that_meets_a_reopening_ends_the_message_and_opens_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let commands = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let durable = Durable::new();
    let service = durable.start_with_wiring(crate::application::ConversationWiring {
        commands: Some(commands.clone()),
        ..Default::default()
    });
    let (id, release) = running_turn(&service, &durable).await;
    let (closes, close_gate) = tokio::sync::oneshot::channel();
    *durable.provider.close_gate.lock().unwrap() = Some(close_gate);
    let slot = service.inner.conversations.lock().await.get(&id).cloned();
    let reopening = {
        let (service, id) = (service.clone(), id.clone());
        tokio::spawn(async move {
            let ended = crate::application::service::Reopen::Ended;
            service.reopen_ended(&id, slot.unwrap(), ended).await
        })
    };
    detaching(&service, &id).await;
    release.send(()).unwrap();
    let stopping = {
        let (service, id) = (service.clone(), id.clone());
        tokio::spawn(async move {
            let stopped = service.stop_command(commands, id, caller("stop"), "work".into());
            stopped.await
        })
    };
    let receipt = tokio::time::timeout(BOUND, stopping).await.unwrap();
    let outcome = receipt.unwrap().unwrap().outcome();
    assert_eq!(outcome, Some(MutationOutcome::Withdrawn));
    let _ = closes.send(());
    reopening.await.unwrap();
    assert!(!service.inner.conversations.lock().await.contains_key(&id));
    let session = conversation_session(&id);
    let saved = durable.storage.read_committed(session);
    let saved = saved.await.unwrap().unwrap();
    let record = saved.snapshot().unwrap().invocations[0].clone();
    let declined = record.decline.expect("the stop is saved as a decline");
    let by = declined.event().actor.as_ref().unwrap();
    assert_eq!(
        by.request_id(),
        caller("stop").actor().unwrap().request_id()
    );
    assert_eq!(durable.texts().len(), 1);
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_that_ran_out_of_budget_is_stopped_by_the_gateway() {
    use nessa_agent_ports::agent_execution::sessions::HostTurnOutcome;
    let durable = Durable::new();
    durable.provider.turn_cancel.store(true, Ordering::SeqCst);
    let service = durable.start();
    let (id, release) = running_turn(&service, &durable).await;
    let outcome = HostTurnOutcome::new(b"budget refused".to_vec()).unwrap();
    let chat = id.to_string();
    let written = service.record_turn_outcome(&chat, "work", outcome);
    assert_eq!(
        written.await,
        crate::application::TurnOutcomeWrite::Recorded
    );
    until(|| durable.provider.cancel_calls.load(Ordering::SeqCst) == 1).await;
    let _ = release.send(());
    until(|| !durable.marks.holds(&id)).await;
    service.shutdown().await.unwrap();
    let session = conversation_session(&id);
    let saved = durable.storage.read_committed(session);
    let saved = saved.await.unwrap().unwrap();
    let record = saved.snapshot().unwrap().invocations[0].clone();
    let by = record
        .scheduling
        .iter()
        .rev()
        .find_map(|event| event.actor.clone());
    let by = by.expect("the saved ending names who stopped the turn");
    assert_eq!(
        (by.principal_id(), by.surface_id()),
        ("gateway", "turn_outcome")
    );
}
