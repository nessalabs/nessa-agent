//! A turn cut off by a restart, or stopped by the host's own shutdown, is
//! continued by a successor turn; a person's stop stays final.
use super::*;
use nessa_agent_domain::agent_execution::executions::Resumption;
use nessa_agent_domain::agent_execution::permissions::{
    RefusalOutcome, ReviewDecline, ReviewDeclineId, ReviewDeclineReason,
};
use nessa_agent_engine::agent_execution::{
    agents::{
        owed_turn_ids, resumed_turn_id, AttachmentFailureCode, AttachmentPhase, OwedTurn, Resumed,
    },
    executions::TurnResumption,
    permissions::{ApprovalRuleReference, DeclinedReview},
    providers::{CleanupReport, CloseOutcome, ExecutionReport},
    sessions::InvocationCancellationEvent,
};

mod canonical_admission;
mod cleanup_proof_panics;
mod corrected_answers;
mod refused_lease_cleanup;

fn resumer() -> ActionContext {
    ActionContext::new("gateway", "resume_after_restart", "restart").unwrap()
}

/// Run `id` until the provider has it, then copy saved history as a process
/// that ended there would leave it.
async fn cut_off_while_running(id: &str) -> MemoryStorage {
    let (agent, backend, storage) = workflow().await;
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request(id));
    bounded(backend.dispatched.notified()).await;
    let restored = MemoryStorage::default();
    restored.0.lock().unwrap().snapshot = Some(storage.snapshot());
    bounded(agent.close(actor())).await.unwrap();
    let _ = bounded(running).await;
    restored
}

/// Restore `storage` into a fresh process whose provider holds every turn.
async fn restore_holding(
    storage: MemoryStorage,
) -> (
    Agent,
    Arc<WorkflowBackend>,
    MemoryStorage,
    oneshot::Sender<()>,
) {
    let (agent, backend, storage) = workflow_from_storage(storage).await;
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    (agent, backend, storage, release)
}

fn successor_text(storage: &MemoryStorage, id: &ExecutionId) -> String {
    storage
        .snapshot()
        .invocations
        .iter()
        .find(|record| &record.request.execution_id == id)
        .expect("successor saved")
        .request
        .user_message
        .text_str()
        .to_owned()
}

fn resumptions(backend: &WorkflowBackend) -> Vec<TurnResumption> {
    backend
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            ExecutionAuditRecord::TurnResumed(record) => Some(record.resumption().clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_turn_cut_off_mid_run_is_continued_by_one_successor() {
    let saved = cut_off_while_running("cut").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let owed = agent.owed_turns().await;
    assert_eq!(owed.len(), 1);
    let turn = &owed[0];
    assert_eq!(turn.execution_id().as_str(), "cut");
    assert!(turn.dispatched());
    assert_eq!(turn.submitted_by(), &actor());

    let Resumed::Continued(admission) = bounded(agent.resume_turn(turn, resumer())).await.unwrap()
    else {
        panic!("a cut-off turn is continued")
    };
    bounded(backend.dispatched.notified()).await;
    let successor = admission.id().clone();
    assert_ne!(successor.as_str(), "cut");
    assert_eq!(*backend.executions.lock().unwrap(), vec![successor.clone()]);

    let snapshot = storage.snapshot();
    let original = &snapshot.invocations[0];
    let last = original.scheduling.last().unwrap();
    assert_eq!(last.stage, InvocationStage::Cancelled);
    assert_eq!(last.cause, SchedulingCause::Interrupted);
    let text = successor_text(&storage, &successor);
    assert!(
        text.starts_with("[Nessa restarted while you were working"),
        "{text}"
    );
    assert!(text.ends_with("message cut"), "{text}");
    assert_eq!(
        resumptions(&backend),
        [TurnResumption::Continued {
            successor: successor.clone()
        }]
    );
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_successor_turn_carries_its_predecessors_host_facts_unchanged() {
    use nessa_agent_domain::agent_execution::executions::HostTurnFacts;
    let facts = HostTurnFacts::new(br#"{"payer":"red","originKind":"person"}"#.to_vec()).unwrap();
    let saved = cut_off_while_running("cut").await;
    {
        let mut held = saved.0.lock().unwrap();
        let snapshot = held.snapshot.as_mut().unwrap();
        snapshot.invocations[0].host_facts = Some(facts.clone());
    }
    let (agent, _backend, storage, _hold) = restore_holding(saved).await;
    let owed = agent.owed_turns().await;
    let Resumed::Continued(admission) = bounded(agent.resume_turn(&owed[0], resumer()))
        .await
        .unwrap()
    else {
        panic!("a cut-off turn is continued")
    };
    let snapshot = storage.snapshot();
    let successor = snapshot
        .invocations
        .iter()
        .find(|record| &record.request.execution_id == admission.id())
        .unwrap();
    assert_eq!(successor.host_facts, Some(facts));
    assert_eq!(successor.initiation, snapshot.invocations[0].initiation);
    bounded(agent.close(actor())).await.unwrap();
}

/// A restarted watch can already hold the person's stop, saved before the
/// scheduling edge. Recovery records that edge and does not continue the turn.
fn capture_stop(snapshot: &mut SessionSnapshot, id: &str, cause: SchedulingCause) {
    let record = snapshot
        .invocations
        .iter_mut()
        .find(|record| record.request.execution_id.as_str() == id)
        .expect("execution");
    assert!(
        matches!(
            record.scheduling.last().map(|edge| edge.stage),
            Some(InvocationStage::Queued | InvocationStage::Running)
        ),
        "the stop was captured before its scheduling edge"
    );
    assert!(record.result.is_none());
    record.local_cancellation = Some(InvocationCancellationEvent {
        cause,
        actor: matches!(
            cause,
            SchedulingCause::SessionClosed | SchedulingCause::Suspended
        )
        .then(actor),
    });
    record.provider_report = Some(ExecutionReport::cancelled_locally(
        CleanupReport::confirmed(CloseOutcome { forced: false }),
    ));
}

async fn resumed_watch_stopped_before_its_edge() -> (SessionSnapshot, ExecutionId) {
    let saved = cut_off_while_running("watch").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let owed = agent.owed_turns().await.remove(0);
    let Resumed::Continued(_) = agent.resume_turn(&owed, resumer()).await.unwrap() else {
        panic!("the cut-off watch is resumed")
    };
    bounded(backend.dispatched.notified()).await;
    let mut snapshot = storage.snapshot();
    let successor = snapshot.invocations[1].request.execution_id.clone();
    capture_stop(
        &mut snapshot,
        successor.as_str(),
        SchedulingCause::TurnStopped,
    );
    bounded(agent.close(actor())).await.unwrap();
    (snapshot, successor)
}

#[tokio::test]
async fn a_resumed_watch_stopped_before_its_edge_is_not_continued() {
    let (snapshot, successor) = resumed_watch_stopped_before_its_edge().await;
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(snapshot.clone());
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let owed = agent.owed_turns().await;
    assert_eq!(
        owed.iter()
            .map(|turn| turn.execution_id().clone())
            .collect::<Vec<_>>(),
        vec![successor.clone()],
        "the stopped watch is unfinished until its scheduling edge is recorded"
    );
    assert!(
        matches!(
            agent.resume_turn(&owed[0], resumer()).await.unwrap(),
            Resumed::NotOwed
        ),
        "a person's stop is not continued"
    );
    assert!(
        backend.executions.lock().unwrap().is_empty(),
        "resume admits no successor"
    );
    let history = storage.snapshot();
    assert_eq!(history.invocations.len(), 2);
    let stopped = history
        .invocations
        .iter()
        .find(|record| record.request.execution_id == successor)
        .unwrap();
    assert_eq!(
        stopped.scheduling.last().unwrap().cause,
        SchedulingCause::TurnStopped
    );
    assert_eq!(
        stopped.scheduling.last().unwrap().stage,
        InvocationStage::Cancelled
    );
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();

    let again = MemoryStorage::default();
    again.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (reopened, reopened_backend, _, _hold) = restore_holding(again).await;
    assert!(
        reopened.owed_turns().await.is_empty(),
        "a second restart does not owe the stopped watch"
    );
    assert!(reopened_backend.executions.lock().unwrap().is_empty());
    bounded(reopened.close(actor())).await.unwrap();

    let declined = MemoryStorage::default();
    declined.0.lock().unwrap().snapshot = Some(snapshot);
    let (agent, backend, storage, _hold) = restore_holding(declined).await;
    let turn = agent.owed_turns().await.remove(0);
    agent.decline_turn(&turn, resumer()).await.unwrap();
    assert!(backend.executions.lock().unwrap().is_empty());
    let stopped = storage
        .snapshot()
        .invocations
        .into_iter()
        .find(|record| record.request.execution_id == successor)
        .unwrap();
    assert_eq!(
        stopped.scheduling.last().unwrap().cause,
        SchedulingCause::TurnStopped,
        "decline records the captured stop and does not replace it"
    );
    assert!(stopped.decline.is_none());
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn resume_twice_queues_one_successor() {
    let saved = cut_off_while_running("twice").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn: OwedTurn = agent.owed_turns().await.remove(0);
    let first = bounded(agent.resume_turn(&turn, resumer())).await.unwrap();
    assert!(matches!(first, Resumed::Continued(_)));
    let second = bounded(agent.resume_turn(&turn, resumer())).await.unwrap();
    assert!(matches!(second, Resumed::NotOwed));
    assert_eq!(storage.snapshot().invocations.len(), 2);
    assert_eq!(resumptions(&backend).len(), 1);
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_turn_the_provider_never_had_is_sent_again_whole() {
    let (agent, backend, storage) = workflow().await;
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("first"));
    bounded(backend.dispatched.notified()).await;
    let waiting = agent
        .enqueue(request("waiting"), Submitter::owner(actor()))
        .await
        .unwrap();
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    bounded(agent.close(actor())).await.unwrap();
    let _ = bounded(running).await;
    drop(waiting);

    let (agent, _backend, storage, _hold) = restore_holding(saved).await;
    let owed = agent.owed_turns().await;
    let ids: Vec<_> = owed
        .iter()
        .map(|turn| turn.execution_id().as_str())
        .collect();
    assert_eq!(ids, ["first", "waiting"]);
    assert!(owed[0].dispatched());
    assert!(!owed[1].dispatched());
    let Resumed::Continued(admission) = bounded(agent.resume_turn(&owed[1], resumer()))
        .await
        .unwrap()
    else {
        panic!("a queued turn is continued")
    };
    let text = successor_text(&storage, admission.id());
    assert!(
        text.starts_with("[Nessa restarted before this message reached you"),
        "{text}"
    );
    assert!(text.ends_with("message waiting"), "{text}");
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_turn_cut_off_on_every_start_is_resumed_at_most_three_times() {
    let mut saved = cut_off_while_running("looping").await;
    for attempt in 1..=4 {
        let (agent, backend, storage, _hold) = restore_holding(saved).await;
        let owed = agent.owed_turns().await;
        assert_eq!(owed.len(), 1, "attempt {attempt}");
        let resumed = bounded(agent.resume_turn(&owed[0], resumer()))
            .await
            .unwrap();
        if attempt <= 3 {
            assert!(
                matches!(resumed, Resumed::Continued(_)),
                "attempt {attempt}"
            );
            bounded(backend.dispatched.notified()).await;
        } else {
            assert!(matches!(resumed, Resumed::Exhausted));
            assert_eq!(resumptions(&backend), [TurnResumption::Exhausted]);
            assert!(backend.executions.lock().unwrap().is_empty());
            assert!(agent.owed_turns().await.is_empty());
        }
        saved = MemoryStorage::default();
        saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
        bounded(agent.close(actor())).await.unwrap();
    }
    let (agent, _backend, _storage, _hold) = restore_holding(saved).await;
    assert!(
        agent.owed_turns().await.is_empty(),
        "a spent chain stays ended"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_retry_of_a_resumed_turn_answers_as_its_successor() {
    let saved = cut_off_while_running("retried").await;
    let (agent, backend, _storage, hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    let Resumed::Continued(successor) = bounded(agent.resume_turn(&turn, resumer())).await.unwrap()
    else {
        panic!("a cut-off turn is continued")
    };
    bounded(backend.dispatched.notified()).await;
    let retry = bounded(agent.enqueue(request("retried"), Submitter::owner(actor())))
        .await
        .unwrap();
    assert_eq!(retry.id().as_str(), "retried");
    hold.send(()).unwrap();
    assert_eq!(bounded(retry.wait()).await, Ok(ExecutionOutcome::Completed));
    assert_eq!(
        bounded(successor.wait()).await,
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(
        backend.executions.lock().unwrap().len(),
        1,
        "nothing ran twice"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[derive(Clone, Copy)]
enum Stop {
    Close,
    Suspend,
    CloseThenSuspend,
}

/// Stop a running turn with `stop`, and copy what it saved.
async fn stopped_storage(stop: Stop) -> MemoryStorage {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_report.lock().unwrap() = Some(ExecutionReport::cancelled_locally(
        CleanupReport::confirmed(CloseOutcome { forced: false }),
    ));
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("stopped"));
    bounded(backend.dispatched.notified()).await;
    match stop {
        Stop::Close => {
            bounded(agent.close(actor())).await.unwrap();
        }
        Stop::Suspend => {
            bounded(agent.suspend(resumer())).await.unwrap();
        }
        Stop::CloseThenSuspend => {
            bounded(agent.close(actor())).await.unwrap();
            bounded(agent.suspend(resumer())).await.unwrap();
        }
    }
    assert_eq!(
        bounded(running).await.unwrap(),
        Ok(ExecutionOutcome::Cancelled)
    );
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    saved
}

/// Stop a running turn with `stop`, then restore what it saved.
async fn stopped_while_running(stop: Stop) -> Vec<OwedTurn> {
    let (agent, _backend, _storage, _hold) = restore_holding(stopped_storage(stop).await).await;
    let owed = agent.owed_turns().await;
    bounded(agent.close(actor())).await.unwrap();
    owed
}

#[tokio::test]
async fn a_suspended_turn_is_owed_and_a_persons_close_is_final() {
    let owed = stopped_while_running(Stop::Suspend).await;
    assert_eq!(owed.len(), 1);
    assert_eq!(owed[0].execution_id().as_str(), "stopped");
    assert!(stopped_while_running(Stop::Close).await.is_empty());
}

#[tokio::test]
async fn a_suspend_after_a_persons_close_keeps_the_close_final() {
    assert!(stopped_while_running(Stop::CloseThenSuspend)
        .await
        .is_empty());
}

#[tokio::test]
async fn a_declined_cut_off_turn_is_recorded_ended_and_no_longer_owed() {
    let saved = cut_off_while_running("declined").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    bounded(agent.decline_turn(&turn, resumer())).await.unwrap();
    let snapshot = storage.snapshot();
    assert_eq!(
        last_causes(&snapshot.invocations[0]),
        [SchedulingCause::Interrupted, SchedulingCause::NotResumed]
    );
    let last = snapshot.invocations[0].scheduling.last().unwrap();
    assert_eq!(last.before, Some(InvocationStage::Cancelled));
    assert_eq!(last.actor, Some(resumer()));
    assert_eq!(snapshot.invocations.len(), 1, "nothing was queued");
    assert_eq!(resumptions(&backend), [TurnResumption::Declined]);
    assert!(agent.owed_turns().await.is_empty());
    assert!(backend.executions.lock().unwrap().is_empty());
    bounded(agent.close(actor())).await.unwrap();
    assert_ends_after_restore(&storage).await;
}

#[tokio::test]
async fn a_declined_suspended_turn_is_decided_once() {
    let (agent, backend, storage, _hold) =
        restore_holding(stopped_storage(Stop::Suspend).await).await;
    let turn = agent.owed_turns().await.remove(0);
    bounded(agent.decline_turn(&turn, resumer())).await.unwrap();
    bounded(agent.decline_turn(&turn, resumer())).await.unwrap();
    assert_eq!(
        last_causes(&storage.snapshot().invocations[0]),
        [SchedulingCause::Suspended, SchedulingCause::NotResumed]
    );
    assert_eq!(resumptions(&backend), [TurnResumption::Declined]);
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
    assert_ends_after_restore(&storage).await;
}

#[tokio::test]
async fn a_decline_audits_its_applied_decision_despite_a_failed_terminal_save() {
    for reject_audit in [false, true] {
        let saved = cut_off_while_running("decline-save").await;
        let (agent, backend, storage, _hold) = restore_holding(saved).await;
        let turn = agent.owed_turns().await.remove(0);
        // Interrupted and the original decline preparation commit; the final
        // NotResumed decision is retained but its adapter rejects that write.
        // The additional preparation protects audit attribution through restart.
        let failed_write = storage.writes() + 3;
        storage.0.lock().unwrap().fail_write = Some(failed_write);
        backend.audit.reject.store(reject_audit, Ordering::SeqCst);
        let error = bounded(agent.decline_turn(&turn, resumer()))
            .await
            .unwrap_err();
        let storage_error = AgentError::Storage(StorageError::Io("fixture write failed".into()));
        assert_eq!(
            error,
            if reject_audit {
                AgentError::MultipleOperationFailures {
                    first_error: Box::new(storage_error),
                    subsequent_error: Box::new(AgentError::AuditFailure),
                }
            } else {
                storage_error
            }
        );
        assert_eq!(resumptions(&backend), [TurnResumption::Declined]);
        assert_eq!(
            storage.snapshot().invocations[0]
                .scheduling
                .last()
                .unwrap()
                .cause,
            SchedulingCause::Interrupted
        );
        assert!(
            agent.owed_turns().await.is_empty(),
            "the live decision is retained"
        );
        agent
            .session_manager()
            .save_retained_lease_records()
            .await
            .unwrap();
        assert_eq!(
            storage.snapshot().invocations[0]
                .scheduling
                .last()
                .unwrap()
                .cause,
            SchedulingCause::NotResumed
        );
        assert!(backend.executions.lock().unwrap().is_empty());
        backend.audit.reject.store(false, Ordering::SeqCst);
        bounded(agent.close(actor())).await.unwrap();
        assert_ends_after_restore(&storage).await;
    }
}

#[tokio::test]
async fn a_failed_interrupted_save_does_not_invent_a_decline_decision() {
    let saved = cut_off_while_running("interrupted-save").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    storage.fail_next();
    assert!(matches!(
        bounded(agent.decline_turn(&turn, resumer())).await,
        Err(AgentError::Storage(_))
    ));
    assert!(resumptions(&backend).is_empty());
    assert_eq!(agent.owed_turns().await.len(), 1);
    bounded(agent.decline_turn(&turn, resumer())).await.unwrap();
    assert_eq!(resumptions(&backend), [TurnResumption::Declined]);
    bounded(agent.close(actor())).await.unwrap();
    assert_ends_after_restore(&storage).await;
}

#[tokio::test]
async fn a_spent_chain_of_suspended_turns_is_recorded_ended() {
    let mut saved = stopped_storage(Stop::Suspend).await;
    // The original and its three successors are each stopped by a shutdown.
    for attempt in 1..=4 {
        let (agent, backend, storage, _hold) = restore_holding(saved).await;
        *backend.execution_report.lock().unwrap() = Some(ExecutionReport::cancelled_locally(
            CleanupReport::confirmed(CloseOutcome { forced: false }),
        ));
        let owed = agent.owed_turns().await;
        assert_eq!(owed.len(), 1, "attempt {attempt}");
        let turn = &owed[0];
        let resumed = bounded(agent.resume_turn(turn, resumer())).await.unwrap();
        if attempt <= 3 {
            assert!(
                matches!(resumed, Resumed::Continued(_)),
                "attempt {attempt}"
            );
            bounded(backend.dispatched.notified()).await;
            bounded(agent.suspend(resumer())).await.unwrap();
        } else {
            assert!(matches!(resumed, Resumed::Exhausted));
            assert_eq!(resumptions(&backend), [TurnResumption::Exhausted]);
            let snapshot = storage.snapshot();
            let spent = snapshot
                .invocations
                .iter()
                .find(|record| &record.request.execution_id == turn.execution_id())
                .unwrap();
            assert_eq!(
                last_causes(spent),
                [SchedulingCause::Suspended, SchedulingCause::NotResumed]
            );
            assert!(agent.owed_turns().await.is_empty());
            bounded(agent.close(actor())).await.unwrap();
            assert_ends_after_restore(&storage).await;
            return;
        }
        saved = MemoryStorage::default();
        saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    }
}

fn last_causes(record: &InvocationRecord) -> Vec<SchedulingCause> {
    let causes: Vec<_> = record.scheduling.iter().map(|edge| edge.cause).collect();
    causes[causes.len() - 2..].to_vec()
}

/// A decided turn stays ended in the next process too.
async fn assert_ends_after_restore(storage: &MemoryStorage) {
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (agent, _backend, _storage, _hold) = restore_holding(saved).await;
    assert!(
        agent.owed_turns().await.is_empty(),
        "decided once, for good"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_successor_whose_audit_record_fails_still_runs_and_says_so() {
    let saved = cut_off_while_running("unaudited").await;
    let (agent, backend, storage, hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    backend.audit.reject.store(true, Ordering::SeqCst);
    let Resumed::ContinuedUnaudited { admission, error } =
        bounded(agent.resume_turn(&turn, resumer())).await.unwrap()
    else {
        panic!("the successor is queued whether or not its record saved")
    };
    assert_eq!(error, AgentError::AuditFailure);
    let history = storage.snapshot().invocations;
    assert_eq!(
        resumed_turn_id(&history, turn.execution_id()),
        Some(admission.id().clone())
    );
    assert!(!owed_turn_ids(&storage.snapshot()).contains(turn.execution_id()));
    backend.audit.reject.store(false, Ordering::SeqCst);
    // The host still has the receipt to watch. What the turn then comes to
    // is the agent's own audit rule (the same sink also refused the
    // successor's admission record); the original is not owed again, and
    // a successor that failed this way is owed in its place.
    let successor = admission.id().clone();
    let _ = hold.send(());
    let _ = bounded(admission.wait()).await;
    let owed = agent.owed_turns().await;
    assert!(
        owed.iter().all(|turn| turn.execution_id() == &successor),
        "{:?}",
        owed_ids(&owed)
    );
    bounded(agent.close(actor())).await.unwrap();
}

/// Run `failed` until the provider fails it with `error`, with `behind`
/// queued after it, and wait for both receipts.
async fn failed_with(error: AgentError) -> (Agent, Arc<WorkflowBackend>, MemoryStorage) {
    failed_named(error, "failed").await
}

async fn failed_named(error: AgentError, id: &str) -> (Agent, Arc<WorkflowBackend>, MemoryStorage) {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        error.clone(),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let failed = Mode::Queued.start(agent.clone(), request(id));
    bounded(backend.dispatched.notified()).await;
    let behind = agent
        .enqueue(request("behind"), Submitter::owner(actor()))
        .await
        .unwrap();
    release.send(()).unwrap();
    assert_eq!(bounded(failed).await.unwrap(), Err(error));
    let _ = bounded(behind.wait()).await;
    *backend.execution_fault.lock().unwrap() = None;
    (agent, backend, storage)
}

fn owed_ids(owed: &[OwedTurn]) -> Vec<&str> {
    owed.iter()
        .map(|turn| turn.execution_id().as_str())
        .collect()
}

#[tokio::test]
async fn a_turn_the_provider_failed_and_the_turn_behind_it_are_sent_again() {
    let (agent, backend, storage) = failed_with(AgentError::Provider {
        code: -32077,
        diagnostic: None,
    })
    .await;
    let owed = agent.owed_turns().await;
    assert_eq!(owed_ids(&owed), ["failed", "behind"]);
    assert!(owed[0].dispatched());
    assert!(!owed[1].dispatched());
    let mut successors = Vec::new();
    for turn in &owed {
        let Resumed::Continued(admission) =
            bounded(agent.resume_turn(turn, resumer())).await.unwrap()
        else {
            panic!("a failed turn is continued")
        };
        successors.push(admission);
    }
    let texts: Vec<_> = successors
        .iter()
        .map(|admission| successor_text(&storage, admission.id()))
        .collect();
    assert!(
        texts[0].starts_with("[Your last turn on this request ended early"),
        "{}",
        texts[0]
    );
    assert!(texts[0].ends_with("message failed"), "{}", texts[0]);
    assert!(
        texts[1].starts_with("[This message did not reach you"),
        "{}",
        texts[1]
    );
    for admission in successors {
        assert_eq!(
            bounded(admission.wait()).await,
            Ok(ExecutionOutcome::Completed)
        );
    }
    assert!(agent.owed_turns().await.is_empty());
    assert_eq!(resumptions(&backend).len(), 2);
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_failed_turn_is_owed_after_a_restart_too() {
    let (agent, _backend, storage) = failed_with(AgentError::Transport("pipe".into())).await;
    bounded(agent.close(actor())).await.unwrap();
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (agent, _backend, _storage, _hold) = restore_holding(saved).await;
    assert_eq!(owed_ids(&agent.owed_turns().await), ["failed", "behind"]);
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_failure_a_retry_cannot_fix_ends_the_turn() {
    let (agent, _backend, _storage) =
        failed_with(AgentError::AuthenticationRequired { diagnostic: None }).await;
    assert_eq!(
        owed_ids(&agent.owed_turns().await),
        ["behind"],
        "only the turn the failure kept from the provider is owed"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_usage_limit_does_not_resume_the_failed_turn_or_the_turn_behind_it() {
    let (agent, backend, _storage) = failed_with(AgentError::UsageLimitReached(
        nessa_agent_engine::agent_execution::agents::UsageLimit::unknown(
            nessa_agent_engine::agent_execution::agents::UsageLimitProvider::of(
                nessa_types::agents::AgentId::CLAUDE,
            ),
            nessa_agent_engine::agent_execution::agents::UsageLimitKind::SevenDay,
            None,
        ),
    ))
    .await;
    assert!(
        agent.owed_turns().await.is_empty(),
        "a usage limit spends no resume before the window resets"
    );
    assert!(
        resumptions(&backend).is_empty(),
        "nothing was resumed while the limit was in force"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_declined_failed_turn_is_recorded_ended() {
    let (agent, backend, storage) = failed_with(AgentError::Deadline).await;
    let owed = agent.owed_turns().await;
    for turn in &owed {
        bounded(agent.decline_turn(turn, resumer())).await.unwrap();
    }
    let snapshot = storage.snapshot();
    assert_eq!(
        last_causes(&snapshot.invocations[0]),
        [
            SchedulingCause::ExecutionFailed,
            SchedulingCause::NotResumed
        ]
    );
    assert_eq!(
        last_causes(&snapshot.invocations[1]),
        [SchedulingCause::RunnerStopped, SchedulingCause::NotResumed]
    );
    assert_eq!(
        resumptions(&backend),
        [TurnResumption::Declined, TurnResumption::Declined]
    );
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
    assert_ends_after_restore(&storage).await;
}

#[tokio::test]
async fn a_failed_turn_a_later_message_moved_past_is_not_sent_again() {
    later_person_message("next").await;
}

async fn later_person_message(next_id: &str) {
    let (agent, _backend, storage) = failed_with(AgentError::Provider {
        code: -32077,
        diagnostic: None,
    })
    .await;
    let next = agent
        .enqueue(request(next_id), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(bounded(next.wait()).await, Ok(ExecutionOutcome::Completed));
    assert!(
        agent.owed_turns().await.is_empty(),
        "the person moved on: neither the failed turn nor the one behind it is sent again"
    );
    bounded(agent.close(actor())).await.unwrap();
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (agent, _backend, _storage, _hold) = restore_holding(saved).await;
    assert!(agent.owed_turns().await.is_empty(), "nor after a restart");
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_message_sent_while_a_retry_waits_moves_past_the_retry_that_failed() {
    person_message_while_retry_waits("next").await;
}

async fn person_message_while_retry_waits(next_id: &str) {
    let error = AgentError::Transport("pipe".into());
    let (agent, backend, _storage) = failed_with(error.clone()).await;
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        error.clone(),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let mut successors = Vec::new();
    for turn in &agent.owed_turns().await {
        let Resumed::Continued(admission) =
            bounded(agent.resume_turn(turn, resumer())).await.unwrap()
        else {
            panic!("a failed turn is continued")
        };
        successors.push(admission);
    }
    bounded(backend.dispatched.notified()).await;
    // The person saw the failure and wrote again; it waits behind the retry.
    let next = agent
        .enqueue(request(next_id), Submitter::owner(actor()))
        .await
        .unwrap();
    release.send(()).unwrap();
    for admission in successors {
        let _ = bounded(admission.wait()).await;
    }
    let _ = bounded(next.wait()).await;
    *backend.execution_fault.lock().unwrap() = None;
    assert_eq!(
        owed_ids(&agent.owed_turns().await),
        [next_id],
        "the retries the person wrote past are not sent again, so the next message is not held behind them"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_retry_of_a_failed_turn_answers_as_its_successor() {
    let (agent, _backend, _storage) = failed_with(AgentError::Transport("pipe".into())).await;
    let owed = agent.owed_turns().await;
    let Resumed::Continued(successor) = bounded(agent.resume_turn(&owed[0], resumer()))
        .await
        .unwrap()
    else {
        panic!("a failed turn is continued")
    };
    let retry = bounded(agent.enqueue(request("failed"), Submitter::owner(actor())))
        .await
        .unwrap();
    assert_eq!(retry.id().as_str(), "failed");
    assert_eq!(
        bounded(retry.wait()).await,
        Ok(ExecutionOutcome::Completed),
        "not the original's failure"
    );
    assert_eq!(
        bounded(successor.wait()).await,
        Ok(ExecutionOutcome::Completed)
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[test]
fn a_failure_that_lost_its_evidence_is_not_retried() {
    let provider = || AgentError::Provider {
        code: -32077,
        diagnostic: None,
    };
    assert!(AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
        AttachmentFailureCode::Provider
    ))
    .leaves_work_owed());
    for code in [
        AttachmentFailureCode::Audit,
        AttachmentFailureCode::Cleanup,
        AttachmentFailureCode::AgentUnavailable,
    ] {
        assert!(
            !AgentError::AttachmentUnavailable(AttachmentPhase::Failed(code)).leaves_work_owed()
        );
    }
    assert!(AgentError::MultipleOperationFailures {
        first_error: Box::new(provider()),
        subsequent_error: Box::new(AgentError::Deadline),
    }
    .leaves_work_owed());
    assert!(!AgentError::MultipleOperationFailures {
        first_error: Box::new(provider()),
        subsequent_error: Box::new(AgentError::AuditFailure),
    }
    .leaves_work_owed());
    assert!(!AgentError::OperationAndCleanupFailure {
        operation_error: Box::new(provider()),
        cleanup_error: Box::new(AgentError::CleanupUncertain),
    }
    .leaves_work_owed());
}

#[tokio::test]
async fn a_later_message_that_also_failed_still_moves_past_the_first() {
    let error = AgentError::Provider {
        code: -32077,
        diagnostic: None,
    };
    let (agent, backend, _storage) = failed_with(error.clone()).await;
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        error.clone(),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let next = agent
        .enqueue(request("next"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(bounded(next.wait()).await, Err(error));
    *backend.execution_fault.lock().unwrap() = None;
    assert_eq!(
        owed_ids(&agent.owed_turns().await),
        ["next"],
        "only the request the person moved on to is sent again"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_retry_answers_as_the_successor_that_ended_the_chain() {
    let (agent, backend, _storage) = failed_with(AgentError::Transport("pipe".into())).await;
    let owed = agent.owed_turns().await;
    let refused = AgentError::AuthenticationRequired { diagnostic: None };
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        refused.clone(),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let Resumed::Continued(successor) = bounded(agent.resume_turn(&owed[0], resumer()))
        .await
        .unwrap()
    else {
        panic!("a failed turn is continued")
    };
    assert_eq!(bounded(successor.wait()).await, Err(refused.clone()));
    *backend.execution_fault.lock().unwrap() = None;
    let retry = bounded(agent.enqueue(request("failed"), Submitter::owner(actor())))
        .await
        .unwrap();
    assert_eq!(
        bounded(retry.wait()).await,
        Err(refused),
        "the successor's ending, not the original's"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn continuation_read_waits_for_the_exact_original_successor_and_keeps_person_stop_final() {
    let saved = cut_off_while_running("report-continuation").await;
    let original = ExecutionId::new("report-continuation").unwrap();
    assert!(owed_turn_ids(&saved.snapshot()).contains(&original));
    assert_eq!(
        resumed_turn_id(&saved.snapshot().invocations, &original),
        None
    );
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    let Resumed::Continued(admission) = agent.resume_turn(&turn, resumer()).await.unwrap() else {
        panic!("continued")
    };
    bounded(backend.dispatched.notified()).await;
    let snapshot = storage.snapshot();
    assert_eq!(
        resumed_turn_id(&snapshot.invocations, &original),
        Some(admission.id().clone())
    );
    let mut unrelated = snapshot.invocations.clone();
    unrelated[1].actor = ActionContext::new("other", "panel", "forged-successor").unwrap();
    assert_eq!(resumed_turn_id(&unrelated, &original), None);
    let mut unrelated = snapshot.invocations;
    let mut wrong_request = request("unrelated");
    wrong_request.execution_id = admission.id().clone();
    unrelated[1].request = wrong_request;
    assert_eq!(resumed_turn_id(&unrelated, &original), None);
    bounded(agent.close(actor())).await.unwrap();
    assert!(!owed_turn_ids(&storage.snapshot()).contains(admission.id()));
    assert_eq!(
        resumed_turn_id(&storage.snapshot().invocations, admission.id()),
        None
    );
}

struct HoldBeforeDispatch {
    entered: Mutex<Option<oneshot::Sender<()>>>,
    release: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}
impl InvocationHook for HoldBeforeDispatch {
    fn before_invocation(&self, context: &InvocationContext<'_>) -> Result<(), HookError> {
        if context.request.execution_id.as_str() == "handoff" {
            if let Some(entered) = self.entered.lock().unwrap().take() {
                entered.send(()).unwrap();
                self.release
                    .lock()
                    .unwrap()
                    .take()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap();
            }
        }
        Ok(())
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unsettled_selection_includes_dequeued_work_before_active_provider_dispatch() {
    let (agent, _, _) = workflow().await;
    let (entered, waiting) = oneshot::channel();
    let (release, gate) = std::sync::mpsc::channel();
    agent.add_invocation_hook(Arc::new(HoldBeforeDispatch {
        entered: Mutex::new(Some(entered)),
        release: Mutex::new(Some(gate)),
    }));
    let admission = agent
        .enqueue(request("handoff"), Submitter::owner(actor()))
        .await
        .unwrap();
    bounded(waiting).await.unwrap();
    assert!(agent.active_execution_id().is_none());
    assert!(
        agent.queued_ids().await.is_empty(),
        "the runner already dequeued this work"
    );
    assert_eq!(
        agent.unsettled_execution_ids().await,
        [ExecutionId::new("handoff").unwrap()]
    );
    release.send(()).unwrap();
    bounded(admission.wait()).await.unwrap();
    assert!(agent.unsettled_execution_ids().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_saved_failed_turn_successor_is_still_followed_after_later_person_work() {
    let (agent, _backend, storage) = failed_with(AgentError::Transport("pipe".into())).await;
    let owed = agent.owed_turns().await;
    let Resumed::Continued(successor) = agent.resume_turn(&owed[0], resumer()).await.unwrap()
    else {
        panic!("failed work continues")
    };
    let successor_id = successor.id().clone();
    assert_eq!(
        bounded(successor.wait()).await,
        Ok(ExecutionOutcome::Completed)
    );
    let later = agent
        .enqueue(request("later-person-work"), Submitter::owner(actor()))
        .await
        .unwrap();
    bounded(later.wait()).await.unwrap();
    assert_eq!(
        resumed_turn_id(
            &storage.snapshot().invocations,
            &ExecutionId::new("failed").unwrap()
        ),
        Some(successor_id)
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn historical_continuation_agrees_when_a_person_message_supersedes_a_failed_successor() {
    let error = AgentError::Transport("pipe".into());
    let (agent, backend, storage) = failed_with(error.clone()).await;
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        error,
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let mut successors = Vec::new();
    for turn in &agent.owed_turns().await {
        let Resumed::Continued(admission) = agent.resume_turn(turn, resumer()).await.unwrap()
        else {
            panic!("owed successor")
        };
        successors.push(admission);
    }
    bounded(backend.dispatched.notified()).await;
    let next = agent
        .enqueue(request("next"), Submitter::owner(actor()))
        .await
        .unwrap();
    release.send(()).unwrap();
    let mut ids = Vec::new();
    for admission in successors {
        ids.push(admission.id().clone());
        let _ = bounded(admission.wait()).await;
    }
    let _ = bounded(next.wait()).await;
    *backend.execution_fault.lock().unwrap() = None;
    let owed = agent.owed_turns().await;
    let history = storage.snapshot().invocations;
    for id in ids {
        assert!(!owed.iter().any(|turn| turn.execution_id() == &id));
        assert!(!owed_turn_ids(&storage.snapshot()).contains(&id));
        assert_eq!(resumed_turn_id(&history, &id), None);
    }
    bounded(agent.close(actor())).await.unwrap();
}

fn ordinary_resume_shaped_id() -> ExecutionId {
    Resumption::of(&ExecutionId::new("ordinary").unwrap())
        .successor()
        .unwrap()
}

#[tokio::test]
async fn a_failed_ordinary_resume_shaped_id_is_not_a_retry() {
    let id = ordinary_resume_shaped_id();
    let (agent, _, _) = failed_named(AgentError::Transport("pipe".into()), id.as_str()).await;
    assert_eq!(owed_ids(&agent.owed_turns().await), [id.as_str(), "behind"]);
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_completed_ordinary_resume_shaped_id_is_a_person_intervention() {
    later_person_message(ordinary_resume_shaped_id().as_str()).await;
}

#[tokio::test]
async fn an_ordinary_resume_shaped_id_moves_past_a_failed_retry() {
    person_message_while_retry_waits(ordinary_resume_shaped_id().as_str()).await;
}

#[tokio::test]
async fn a_rejected_decline_preparation_retains_first_actor_without_a_terminal_or_audit() {
    let saved = cut_off_while_running("prepared-decline").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    let failed_write = storage.writes() + 2;
    storage.0.lock().unwrap().fail_write = Some(failed_write);
    assert!(matches!(
        bounded(agent.decline_turn(&turn, resumer())).await,
        Err(AgentError::Storage(_))
    ));
    assert_eq!(
        storage.snapshot().invocations[0]
            .scheduling
            .last()
            .unwrap()
            .cause,
        SchedulingCause::Interrupted
    );
    assert!(
        resumptions(&backend).is_empty(),
        "no audit can orphan an unacknowledged preparation"
    );
    assert!(
        agent.owed_turns().await.is_empty(),
        "the original preparation already owns this decision locally"
    );
    let later = ActionContext::new("other", "another_surface", "later-close").unwrap();
    bounded(agent.decline_turn(&turn, later)).await.unwrap();
    {
        let records = backend.audit.records.lock().unwrap();
        let declined = records
            .iter()
            .find_map(|record| match record {
                ExecutionAuditRecord::TurnResumed(record) => Some(record),
                _ => None,
            })
            .unwrap();
        assert_eq!(declined.resumed_by(), &resumer());
    }
    assert!(storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn an_empty_owed_list_after_restart_rejoins_the_original_decline_audit() {
    let saved = cut_off_while_running("restore-decline-audit").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    backend.audit.reject.store(true, Ordering::SeqCst);
    assert_eq!(
        bounded(agent.decline_turn(&turn, resumer())).await,
        Err(AgentError::AuditFailure)
    );
    let snapshot = storage.snapshot();
    assert!(!snapshot.invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    assert!(agent.owed_turns().await.is_empty());
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(snapshot);
    let (restored, new_backend, new_storage, _new_hold) = restore_holding(saved).await;
    assert!(restored.owed_turns().await.is_empty());
    bounded(restored.retry_declined_turns()).await.unwrap();
    let original = backend
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .find_map(|record| match record {
            ExecutionAuditRecord::TurnResumed(record) => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    let replay = new_backend
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .find_map(|record| match record {
            ExecutionAuditRecord::TurnResumed(record) => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(replay, original);
    assert!(new_storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    let count = new_backend.audit.records.lock().unwrap().len();
    bounded(restored.retry_declined_turns()).await.unwrap();
    assert_eq!(new_backend.audit.records.lock().unwrap().len(), count);
    backend.audit.reject.store(false, Ordering::SeqCst);
    bounded(agent.close(actor())).await.unwrap();
    bounded(restored.close(actor())).await.unwrap();
}

#[tokio::test]
async fn a_decline_audit_ack_save_failure_is_independent_and_retry_does_not_redeliver() {
    let saved = cut_off_while_running("decline-ack-save").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    let failed_write = storage.writes() + 4;
    storage.0.lock().unwrap().fail_write = Some(failed_write);
    assert!(matches!(
        bounded(agent.decline_turn(&turn, resumer())).await,
        Err(AgentError::Storage(_))
    ));
    assert_eq!(resumptions(&backend), [TurnResumption::Declined]);
    assert!(!storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    bounded(agent.retry_declined_turns()).await.unwrap();
    assert_eq!(resumptions(&backend), [TurnResumption::Declined]);
    assert!(storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn close_joins_prepared_decline_evidence_even_when_no_work_is_owed() {
    let saved = cut_off_while_running("close-decline-receipt").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    backend.audit.reject_decline.store(true, Ordering::SeqCst);
    assert_eq!(
        bounded(agent.decline_turn(&turn, resumer())).await,
        Err(AgentError::AuditFailure)
    );
    assert!(agent.owed_turns().await.is_empty());
    assert_eq!(
        bounded(agent.close(actor())).await,
        Err(AgentError::AuditFailure),
        "other close audits succeed; the retained decline receipt alone prevents acknowledgement"
    );
    assert!(!storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    backend.audit.reject_decline.store(false, Ordering::SeqCst);
    bounded(agent.close(actor())).await.unwrap();
    assert!(storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    assert!(backend.executions.lock().unwrap().is_empty());
}

#[tokio::test]
async fn prepared_cancellation_delivery_waits_for_its_own_history_ack_before_retry() {
    let saved = cut_off_while_running("cancellation-history-ack").await;
    let (agent, backend, storage, hold) = restore_holding(saved).await;
    backend.audit.reject.store(true, Ordering::SeqCst);
    let turn = agent.owed_turns().await.remove(0);
    let Resumed::ContinuedUnaudited { admission, .. } =
        bounded(agent.resume_turn(&turn, resumer())).await.unwrap()
    else {
        panic!("audit rejection must retain the original cancellation receipt")
    };
    let _ = hold.send(());
    let _ = bounded(admission.wait()).await;
    let before = storage.snapshot();
    let original = before
        .invocations
        .iter()
        .find(|record| record.cancellation_delivery.is_some())
        .unwrap();
    let id = original.request.execution_id.clone();
    let decision = original.cancellation_delivery.clone().unwrap();
    assert!(!decision.acknowledged());
    let restart = MemoryStorage::default();
    restart.0.lock().unwrap().snapshot = Some(before);
    backend.audit.reject.store(false, Ordering::SeqCst);
    bounded(agent.close(actor())).await.unwrap();

    let (restored, fresh, storage) = workflow_from_storage(restart).await;
    let (entered, waiting) = oneshot::channel();
    let (release, held) = oneshot::channel();
    *fresh.audit.pause.lock().unwrap() = Some((entered, held));
    let delivery = tokio::spawn({
        let restored = restored.clone();
        async move { restored.retry_cancelled_receipts().await }
    });
    bounded(waiting).await.unwrap();
    // Preparation is already saved. Fail precisely the write after audit ACK,
    // before any second retry can flush that first owner's pending receipt.
    storage.fail_next();
    release.send(()).unwrap();
    assert!(matches!(
        bounded(delivery).await.unwrap(),
        Err(AgentError::Storage(_))
    ));
    let failed = storage.snapshot();
    assert_eq!(
        failed
            .invocations
            .iter()
            .find(|record| record.request.execution_id == id)
            .unwrap()
            .cancellation_delivery
            .as_ref(),
        Some(&decision),
        "successful audit delivery cannot acknowledge its rejected history write"
    );
    let deliveries = fresh.audit.records.lock().unwrap().len();
    bounded(restored.retry_cancelled_receipts()).await.unwrap();
    assert_eq!(
        fresh.audit.records.lock().unwrap().len(),
        deliveries,
        "the real writer's retry must persist its retained ACK without redelivery"
    );
    let acknowledged = storage.snapshot();
    let receipt = acknowledged
        .invocations
        .iter()
        .find(|record| record.request.execution_id == id)
        .unwrap()
        .cancellation_delivery
        .as_ref()
        .unwrap();
    assert!(receipt.acknowledged());
    assert_eq!(receipt.event(), decision.event());
    bounded(restored.close(actor())).await.unwrap();
}

#[tokio::test]
async fn prepared_cancellation_receipt_restarts_under_its_original_decision_and_joins_only_real_ack(
) {
    let saved = cut_off_while_running("cancellation-restart").await;
    let (agent, backend, storage, hold) = restore_holding(saved).await;
    backend.audit.reject.store(true, Ordering::SeqCst);
    let turn = agent.owed_turns().await.remove(0);
    let Resumed::ContinuedUnaudited { admission, .. } =
        bounded(agent.resume_turn(&turn, resumer())).await.unwrap()
    else {
        panic!("audit rejection must remain visible")
    };
    let _ = hold.send(());
    let _ = bounded(admission.wait()).await;
    let before = storage.snapshot();
    let cancellation = before
        .invocations
        .iter()
        .find(|record| record.cancellation_delivery.is_some())
        .unwrap();
    let id = cancellation.request.execution_id.clone();
    let submitted_by = cancellation.actor.clone();
    let decision = cancellation.cancellation_delivery.clone().unwrap();
    assert!(!decision.acknowledged());
    let restart = MemoryStorage::default();
    restart.0.lock().unwrap().snapshot = Some(before);
    backend.audit.reject.store(false, Ordering::SeqCst);
    bounded(agent.close(actor())).await.unwrap();
    let (restored, fresh, storage) = workflow_from_storage(restart).await;
    fresh.audit.reject.store(true, Ordering::SeqCst);
    assert_eq!(
        bounded(restored.retry_cancelled_receipts()).await,
        Err(AgentError::AuditFailure)
    );
    let failed = storage.snapshot();
    assert_eq!(
        failed
            .invocations
            .iter()
            .find(|record| record.request.execution_id == id)
            .unwrap()
            .cancellation_delivery
            .as_ref(),
        Some(&decision)
    );
    let rejected_attempts = fresh
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| matches!(record, ExecutionAuditRecord::QueueSettled(_)))
        .count();
    assert_eq!(
        rejected_attempts, 1,
        "the prior failed join attempted its original audit exactly once"
    );
    fresh.audit.reject.store(false, Ordering::SeqCst);
    let (entered, waiting) = oneshot::channel();
    let (release, held) = oneshot::channel();
    *fresh.audit.pause.lock().unwrap() = Some((entered, held));
    let first = tokio::spawn({
        let restored = restored.clone();
        async move { restored.retry_cancelled_receipts().await }
    });
    bounded(waiting).await.unwrap();
    let (started, starting) = oneshot::channel();
    let second = tokio::spawn({
        let restored = restored.clone();
        async move {
            started.send(()).unwrap();
            restored.retry_cancelled_receipts().await
        }
    });
    bounded(starting).await.unwrap();
    assert!(
        !second.is_finished(),
        "the second join cannot acknowledge while the first owner awaits audit ACK"
    );
    release.send(()).unwrap();
    bounded(first).await.unwrap().unwrap();
    bounded(second).await.unwrap().unwrap();
    assert_eq!(
        fresh
            .audit
            .records
            .lock()
            .unwrap()
            .iter()
            .filter(|record| matches!(record, ExecutionAuditRecord::QueueSettled(_)))
            .count(),
        rejected_attempts + 1,
        "competing joins add one successful delivery to the preserved rejected attempt"
    );

    let delivered = fresh
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            ExecutionAuditRecord::QueueSettled(record) => Some(record.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        delivered[0], delivered[1],
        "rejection and ACK retain exact identity, submitter, initiator and cause"
    );
    assert_eq!(delivered[0].submitted_by(), &submitted_by);
    assert_eq!(delivered[0].initiated_by(), decision.event().actor.as_ref());
    assert_eq!(delivered[0].cause(), decision.event().cause);
    let acknowledged = storage.snapshot();
    let record = acknowledged
        .invocations
        .iter()
        .find(|record| record.request.execution_id == id)
        .unwrap();
    let receipt = record.cancellation_delivery.as_ref().unwrap();
    assert!(receipt.acknowledged());
    assert_eq!(receipt.event(), decision.event());
    assert_eq!(
        record
            .scheduling
            .iter()
            .filter(|edge| *edge == decision.event())
            .count(),
        1
    );
    let calls = fresh.audit.records.lock().unwrap().len();
    bounded(restored.retry_cancelled_receipts()).await.unwrap();
    assert_eq!(fresh.audit.records.lock().unwrap().len(), calls);
    bounded(restored.close(actor())).await.unwrap();
}

// Test-only additions for disposable exact-85697c4f source copy.
// Append to tests/application/agent_execution/agents/conformance/resumption.rs.
#[tokio::test]
async fn cycle8_same_lease_sdk_proof_is_retired_before_reacquisition() {
    for mode in [0, 1, 2] {
        let lose_ack = mode == 1;
        use nessa_agent_domain::agent_execution::{leases::*, subagents::*};
        use nessa_agent_engine::agent_execution::{sessions::LeaseRecord, subagents::*};
        struct NoFactory;
        #[async_trait::async_trait]
        impl ChildFactory for NoFactory {
            async fn prepare(&self, _: PrepareRequest) -> Result<PreparedChild, PrepareFailure> {
                panic!("no child factory is reached by this root-only test")
            }
        }
        struct Accept;
        #[async_trait::async_trait]
        impl OwnershipAudit for Accept {
            async fn record(&self, _: &OwnershipEvidence) -> Result<(), PortFailure> {
                Ok(())
            }
        }
        let storage = MemoryStorage::default();
        let backend = workflow_backend();
        let agent = Agent::prepare(
            Arc::new(WorkflowProvider(backend.clone())),
            storage.manager().await,
            backend.audit.clone(),
        )
        .await
        .unwrap();
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(Accept),
            factory: Arc::new(NoFactory),
            room: Arc::new(LiveCapacity::new(1)),
        });
        let root = coordinator
            .open_root(agent.session_manager().id().clone(), Initiator::Runtime)
            .await
            .unwrap();
        let gate = coordinator.participation(&root).unwrap();
        let scope = gate.cleanup_scope().unwrap();
        agent.install_owned_lifetime(gate).unwrap();
        agent
            .session_manager()
            .record_lease(|_| {
                (
                    vec![LeaseRecord::Issued {
                        lease: LeaseId::new("cycle8-same-lease").unwrap(),
                        revision: LeaseRevision::FIRST,
                        terms: LeaseTerms {
                            environment: EnvironmentRef::Here,
                            work: LeaseWork::Agent(AgentWork::new("claude", "sonnet").unwrap()),
                            sandbox: SandboxProfile::HarnessDefault,
                            grants: LeaseGrants::Opening,
                            deadline: LeaseDeadline::UntilEnded,
                        },
                        actor: actor(),
                    }],
                    (),
                )
            })
            .await
            .unwrap()
            .saved
            .unwrap();
        let auth = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        bounded(agent.start_attachment(auth).unwrap().wait())
            .await
            .unwrap();
        bounded(agent.close_report(Close::Now, actor()))
            .await
            .unwrap()
            .into_result()
            .unwrap();
        assert!(storage
            .snapshot()
            .lease
            .as_ref()
            .unwrap()
            .sdk_cleanup_acknowledged(&scope));
        reattach_after_explicit_close(&agent).await;
        let stale = storage
            .snapshot()
            .lease
            .as_ref()
            .unwrap()
            .sdk_cleanup_acknowledged(&scope);
        let _ = bounded(agent.close_report(Close::Now, actor())).await;
        assert!(
            !stale,
            "cycle8: first cleanup ACK still certifies an actual later same-lease attachment"
        );
        assert!(
            storage
                .snapshot()
                .lease
                .as_ref()
                .unwrap()
                .sdk_cleanup_acknowledged(&scope),
            "the actual second cleanup may acknowledge the new acquisition"
        );
        if mode == 2 {
            // Observe the producer's durable fact directly: another gateway
            // obligation must not mask an SDK proof issued without its audit ACK.
            reattach_after_explicit_close(&agent).await;
            *backend.cleanup.lock().unwrap() =
                nessa_agent_engine::agent_execution::providers::CleanupReport::confirmed(
                    nessa_agent_engine::agent_execution::providers::CloseOutcome { forced: false },
                )
                .with_audit(Err(AgentError::AuditFailure));
            let report = bounded(agent.close_report(Close::Now, actor()))
                .await
                .unwrap();
            assert!(report.cleanup().is_confirmed());
            assert!(report.cleanup().audit().is_err());
            assert!(
                !storage
                    .snapshot()
                    .lease
                    .as_ref()
                    .unwrap()
                    .sdk_cleanup_acknowledged(&scope),
                "SDK cleanup audit failure cannot publish a durable cleanup ACK"
            );
            continue;
        }
        if lose_ack {
            storage.lose_next_ack();
        } else {
            storage.fail_next();
        }
        let started_before = backend.audit.records.lock().unwrap().iter().filter(|record| {
        matches!(record, ExecutionAuditRecord::Attachment(record)
            if record.after() == nessa_agent_engine::agent_execution::executions::AttachmentAuditStage::Starting)
    }).count();
        let auth = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        assert!(matches!(
            bounded(agent.start_attachment(auth).unwrap().wait()).await,
            Err(AgentError::Storage(_))
        ));
        let started_after = backend.audit.records.lock().unwrap().iter().filter(|record| {
        matches!(record, ExecutionAuditRecord::Attachment(record)
            if record.after() == nessa_agent_engine::agent_execution::executions::AttachmentAuditStage::Starting)
    }).count();
        assert_eq!(
            started_before, started_after,
            "rejected proof retirement prevents Started effects"
        );
        assert_eq!(storage.snapshot().lease.as_ref().unwrap().sdk_cleanup_acknowledged(&scope), !lose_ack,
        "committed retirement survives a lost reply; rejected retirement had no acquisition effects");
        let _ = bounded(agent.close_report(Close::Now, actor())).await;
    }
}

#[tokio::test(start_paused = true)]
async fn cycle8_overlapping_decline_joins_first_audit_attempt() {
    let saved = cut_off_while_running("cycle8-decline-overlap").await;
    let (agent, backend, _storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    let (entered, waiting) = oneshot::channel();
    let (release, held) = oneshot::channel();
    *backend.audit.pause.lock().unwrap() = Some((entered, held));
    let first = tokio::spawn({
        let agent = agent.clone();
        async move { agent.decline_turn(&turn, resumer()).await }
    });
    bounded(waiting).await.unwrap();
    // This second deterministic sink gate records whether an overlapping retry
    // starts another sink call while the first exact decision is still held.
    let (entered_second, mut waiting_second) = oneshot::channel();
    let (release_second, held_second) = oneshot::channel();
    *backend.audit.pause.lock().unwrap() = Some((entered_second, held_second));
    let second = tokio::spawn({
        let agent = agent.clone();
        async move { agent.retry_declined_turns().await }
    });
    let duplicated = tokio::select! {
        biased;
        entry = &mut waiting_second => { entry.unwrap(); true }
        () = tokio::time::sleep(Duration::from_secs(1)) => false,
    };
    // Release both actual writes before reporting a failed oracle.
    release.send(()).unwrap();
    let _ = release_second.send(());
    bounded(first).await.unwrap().unwrap();
    bounded(second).await.unwrap().unwrap();
    let calls = resumptions(&backend).len();
    let _ = bounded(agent.close(actor())).await;
    assert!(
        !duplicated,
        "cycle8: overlapping decline retry entered a second audit before the first ACK"
    );
    assert_eq!(
        calls, 1,
        "cycle8: same prepared decline has one joined audit attempt"
    );
}

#[tokio::test(start_paused = true)]
async fn cycle9_decline_joiners_share_failure_deadline_then_explicit_retry() {
    let saved = cut_off_while_running("cycle9-decline-deadline").await;
    let (agent, backend, storage, _hold) = restore_holding(saved).await;
    let turn = agent.owed_turns().await.remove(0);
    let (entered, waiting) = oneshot::channel();
    let (release, held) = oneshot::channel();
    *backend.audit.pause.lock().unwrap() = Some((entered, held));
    let first = tokio::spawn({
        let agent = agent.clone();
        async move { agent.decline_turn(&turn, resumer()).await }
    });
    bounded(waiting).await.unwrap();
    tokio::time::advance(Duration::from_secs(25)).await;
    let mut second = Box::pin(agent.retry_declined_turns());
    tokio::select! {
        biased;
        result = &mut second => panic!("a joined pending audit cannot finish early: {result:?}"),
        () = tokio::time::sleep(Duration::from_secs(1)) => {}
    }
    tokio::time::advance(Duration::from_secs(4)).await;
    assert!(matches!(
        bounded(first).await.unwrap(),
        Err(AgentError::AuditFailure)
    ));
    assert!(matches!(
        bounded(second).await,
        Err(AgentError::AuditFailure)
    ));
    assert_eq!(resumptions(&backend).len(), 1);
    assert!(!storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    let _ = release.send(());
    bounded(agent.retry_declined_turns()).await.unwrap();
    assert_eq!(
        resumptions(&backend).len(),
        2,
        "only later explicit retry starts another attempt"
    );
    assert!(storage.snapshot().invocations[0]
        .decline
        .as_ref()
        .unwrap()
        .acknowledged());
    let _ = bounded(agent.close(actor())).await;
}

#[tokio::test]
async fn cycle9_abandoned_authorization_audit_cannot_reuse_prior_sdk_proof() {
    no_acquisition_evidence_retires_prior_proof(false, RetirementWrite::Acknowledged).await;
}

#[tokio::test]
async fn cycle10_authorized_close_audit_cannot_reuse_prior_sdk_proof() {
    no_acquisition_evidence_retires_prior_proof(true, RetirementWrite::Acknowledged).await;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RetirementWrite {
    Acknowledged,
    Rejected,
    LostAcknowledgement,
    Held,
}

#[tokio::test]
async fn cycle10_retirement_writer_ack_precedes_no_resource_audit() {
    for close_authorized in [false, true] {
        for write in [
            RetirementWrite::Rejected,
            RetirementWrite::LostAcknowledgement,
            RetirementWrite::Held,
        ] {
            no_acquisition_evidence_retires_prior_proof(close_authorized, write).await;
        }
    }
}

async fn no_acquisition_evidence_retires_prior_proof(
    close_authorized: bool,
    write: RetirementWrite,
) {
    for reject in [false, true] {
        use nessa_agent_domain::agent_execution::{leases::*, subagents::*};
        use nessa_agent_engine::agent_execution::{sessions::LeaseRecord, subagents::*};
        struct NoFactory;
        #[async_trait::async_trait]
        impl ChildFactory for NoFactory {
            async fn prepare(&self, _: PrepareRequest) -> Result<PreparedChild, PrepareFailure> {
                panic!("no child factory is reached by this root-only test")
            }
        }
        struct Accept;
        #[async_trait::async_trait]
        impl OwnershipAudit for Accept {
            async fn record(&self, _: &OwnershipEvidence) -> Result<(), PortFailure> {
                Ok(())
            }
        }
        let storage = MemoryStorage::default();
        let backend = workflow_backend();
        let agent = Agent::prepare(
            Arc::new(WorkflowProvider(backend.clone())),
            storage.manager().await,
            backend.audit.clone(),
        )
        .await
        .unwrap();
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(Accept),
            factory: Arc::new(NoFactory),
            room: Arc::new(LiveCapacity::new(1)),
        });
        let root = coordinator
            .open_root(agent.session_manager().id().clone(), Initiator::Runtime)
            .await
            .unwrap();
        let gate = coordinator.participation(&root).unwrap();
        let scope = gate.cleanup_scope().unwrap();
        agent.install_owned_lifetime(gate).unwrap();
        agent
            .session_manager()
            .record_lease(|_| {
                (
                    vec![LeaseRecord::Issued {
                        lease: LeaseId::new("cycle8-same-lease").unwrap(),
                        revision: LeaseRevision::FIRST,
                        terms: LeaseTerms {
                            environment: EnvironmentRef::Here,
                            work: LeaseWork::Agent(AgentWork::new("claude", "sonnet").unwrap()),
                            sandbox: SandboxProfile::HarnessDefault,
                            grants: LeaseGrants::Opening,
                            deadline: LeaseDeadline::UntilEnded,
                        },
                        actor: actor(),
                    }],
                    (),
                )
            })
            .await
            .unwrap()
            .saved
            .unwrap();
        let auth = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        bounded(agent.start_attachment(auth).unwrap().wait())
            .await
            .unwrap();
        bounded(agent.close_report(Close::Now, actor()))
            .await
            .unwrap()
            .into_result()
            .unwrap();
        assert!(storage
            .snapshot()
            .lease
            .as_ref()
            .unwrap()
            .sdk_cleanup_acknowledged(&scope));

        let before_audit = backend.audit.records.lock().unwrap().len();
        let paused = if write == RetirementWrite::Held {
            Some(storage.pause_next_save())
        } else {
            None
        };
        {
            let mut saved = storage.0.lock().unwrap();
            let next = saved.writes + 1;
            match write {
                RetirementWrite::Rejected => saved.fail_write = Some(next),
                RetirementWrite::LostAcknowledgement => saved.lose_write_ack = Some(next),
                _ => {}
            }
        }
        let writer_failed = matches!(
            write,
            RetirementWrite::Rejected | RetirementWrite::LostAcknowledgement
        );
        backend.audit.reject.store(reject, Ordering::SeqCst);
        let mut authorization = Some(
            agent
                .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
                .unwrap(),
        );
        let closing = if close_authorized {
            Some(tokio::spawn({
                let agent = agent.clone();
                async move { agent.close_report(Close::Now, actor()).await }
            }))
        } else {
            drop(authorization.take());
            None
        };
        if let Some((started, release)) = paused {
            bounded(started).await.unwrap();
            assert_eq!(
                backend.audit.records.lock().unwrap().len(),
                before_audit,
                "mandatory attachment audit waits for the actual retirement writer ACK"
            );
            assert!(
                storage
                    .snapshot()
                    .lease
                    .as_ref()
                    .unwrap()
                    .sdk_cleanup_acknowledged(&scope),
                "an unanswered retirement write has not published a new fact"
            );
            assert!(!agent.may_hold_provider_resources());
            release.send(()).unwrap();
        }
        let report = if let Some(closing) = closing {
            bounded(closing).await.unwrap().unwrap()
        } else {
            bounded(async {
                while agent.attachment_status().phase() == AttachmentPhase::Waiting {
                    tokio::task::yield_now().await;
                }
            })
            .await;
            assert_eq!(
                agent.attachment_status().phase(),
                if reject || writer_failed {
                    AttachmentPhase::Failed(AttachmentFailureCode::Audit)
                } else {
                    AttachmentPhase::Absent
                }
            );
            bounded(agent.close_report(Close::Now, actor()))
                .await
                .unwrap()
        };
        assert!(
            !agent.may_hold_provider_resources(),
            "authorization alone acquired no provider resources"
        );
        if writer_failed {
            assert_eq!(
                backend.audit.records.lock().unwrap().len(),
                before_audit,
                "a rejected retirement or lost ACK cannot dispatch mandatory audit"
            );
            assert!(
                agent
                    .session_manager()
                    .snapshot()
                    .await
                    .unwrap()
                    .lease
                    .as_ref()
                    .unwrap()
                    .sdk_cleanup_acknowledged(&scope),
                "the manager publishes only the last acknowledged state before writer retry"
            );
            assert_eq!(
                storage
                    .snapshot()
                    .lease
                    .as_ref()
                    .unwrap()
                    .sdk_cleanup_acknowledged(&scope),
                write == RetirementWrite::Rejected,
                "storage distinguishes rejection from committed retirement with a lost ACK"
            );
            bounded(agent.session_manager().save_retained_lease_records())
                .await
                .unwrap();
            assert!(
                !agent
                    .session_manager()
                    .snapshot()
                    .await
                    .unwrap()
                    .lease
                    .as_ref()
                    .unwrap()
                    .sdk_cleanup_acknowledged(&scope),
                "the same writer retains and acknowledges retirement on its explicit retry"
            );
            assert_eq!(
                backend.audit.records.lock().unwrap().len(),
                before_audit,
                "writer retry alone cannot manufacture mandatory audit delivery"
            );
        }
        drop(authorization);
        assert!(report.cleanup().is_confirmed());
        assert_eq!(report.cleanup().audit().is_err(), reject || writer_failed);
        let result = report.into_result();
        assert_eq!(
            result.is_err(),
            reject || writer_failed,
            "live close keeps the actual abandonment audit outcome"
        );
        let committed = storage.snapshot();
        let certified = committed
            .lease
            .as_ref()
            .unwrap()
            .sdk_cleanup_acknowledged(&scope);
        assert_eq!(
            certified,
            !(reject || writer_failed),
            "a failed later SDK attachment audit cannot reuse an earlier cleanup acknowledgement"
        );
    }
}

fn usage_limit_error_for_resumption() -> AgentError {
    use nessa_agent_engine::agent_execution::agents::{
        UsageLimit, UsageLimitKind, UsageLimitProvider,
    };
    AgentError::UsageLimitReached(UsageLimit::unknown(
        UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
        UsageLimitKind::SevenDay,
        None,
    ))
}

#[tokio::test]
async fn a_canonical_successor_limit_withholds_an_earlier_runner_stopped_tail() {
    let (agent, backend, storage) = failed_with(AgentError::Deadline).await;
    let owed = agent.owed_turns().await;
    // Setup uses failed_with's existing deterministic failed/behind fixture.
    let failed = owed
        .iter()
        .find(|turn| turn.execution_id().as_str() == "failed")
        .expect("failed_with leaves its retryable source owed")
        .clone();
    let behind = owed
        .iter()
        .find(|turn| turn.execution_id().as_str() == "behind")
        .expect("failed_with leaves the stopped queued tail owed")
        .clone();

    let limit = usage_limit_error_for_resumption();
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        limit.clone(),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let continued = bounded(agent.resume_turn(&failed, resumer())).await;
    let admission = match continued {
        Ok(Resumed::Continued(admission)) => admission,
        Ok(Resumed::ContinuedUnaudited { admission, error }) => {
            let outcome = bounded(admission.wait()).await;
            let closed = bounded(agent.close(actor())).await;
            panic!("setup admission was unaudited: {error:?}; {outcome:?}; close={closed:?}");
        }
        Ok(Resumed::NotOwed | Resumed::Exhausted) => {
            let closed = bounded(agent.close(actor())).await;
            panic!("setup did not canonically continue source; close={closed:?}");
        }
        Err(error) => {
            let closed = bounded(agent.close(actor())).await;
            panic!("setup continuation failed: {error:?}; close={closed:?}");
        }
    };
    let successor = admission.id().clone();
    let successor_outcome = bounded(admission.wait()).await;
    let snapshot = storage.snapshot();
    let canonical = resumed_turn_id(&snapshot.invocations, failed.execution_id());
    let live = agent.owed_turns().await;
    let live_ids: Vec<_> = live
        .iter()
        .map(|turn| turn.execution_id().clone())
        .collect();
    let saved_ids = owed_turn_ids(&snapshot);
    let executions_before_stale = backend.executions.lock().unwrap().clone();

    // Test the stale captured capability too: an empty listing alone is not
    // proof that settle_owed refuses the earlier RunnerStopped tail.
    let (stale_not_owed, stale_observation) =
        match bounded(agent.resume_turn(&behind, resumer())).await {
            Ok(Resumed::NotOwed) => (true, "NotOwed".to_owned()),
            Ok(Resumed::Continued(admission)) => {
                let id = admission.id().clone();
                let outcome = bounded(admission.wait()).await;
                (false, format!("Continued({id:?}), outcome={outcome:?}"))
            }
            Ok(Resumed::ContinuedUnaudited { admission, error }) => {
                let id = admission.id().clone();
                let outcome = bounded(admission.wait()).await;
                (
                    false,
                    format!("ContinuedUnaudited({id:?}, {error:?}), outcome={outcome:?}"),
                )
            }
            Ok(Resumed::Exhausted) => (false, "Exhausted".to_owned()),
            Err(error) => (false, format!("Err({error:?})")),
        };
    let executions_after_stale = backend.executions.lock().unwrap().clone();
    let resumption_audits = resumptions(&backend);
    *backend.execution_fault.lock().unwrap() = None;
    let closed = bounded(agent.close(actor())).await;

    // Distinguishing assertions run after draining any unexpectedly admitted
    // work and closing the actual Agent. Observations are from before close.
    assert_eq!(closed, Ok(CloseOutcome { forced: false }));
    assert_eq!(successor_outcome, Err(limit));
    assert_eq!(canonical, Some(successor.clone()));
    let saved_tail = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id == *behind.execution_id())
        .unwrap();
    assert_eq!(
        saved_tail.scheduling.last().unwrap().cause,
        SchedulingCause::RunnerStopped
    );
    assert!(!behind.dispatched());
    assert_eq!(
        executions_before_stale,
        vec![failed.execution_id().clone(), successor.clone()]
    );
    assert!(live_ids.is_empty(), "live owed before close: {live_ids:?}");
    assert!(
        saved_ids.is_empty(),
        "saved owed before close: {saved_ids:?}"
    );
    assert!(stale_not_owed, "stale captured tail: {stale_observation}");
    assert_eq!(executions_after_stale, executions_before_stale);
    assert_eq!(
        resumption_audits,
        vec![TurnResumption::Continued { successor }]
    );
}

#[tokio::test]
async fn a_later_limit_does_not_acknowledge_an_original_pending_decline() {
    let (agent, backend, storage) = failed_with(AgentError::Deadline).await;
    let turn = agent
        .owed_turns()
        .await
        .into_iter()
        .find(|turn| turn.execution_id().as_str() == "failed")
        .expect("failed_with leaves its original source owed");
    backend.audit.reject_decline.store(true, Ordering::SeqCst);
    let first_decline = bounded(agent.decline_turn(&turn, resumer())).await;
    let original_decision = storage.snapshot().invocations[0].decline.clone();

    let limit = usage_limit_error_for_resumption();
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        limit.clone(),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let admitted = agent
        .enqueue(request("limit-after-decline"), Submitter::owner(actor()))
        .await;
    let limited = match admitted {
        Ok(admission) => bounded(admission.wait()).await,
        Err(error) => {
            backend.audit.reject_decline.store(false, Ordering::SeqCst);
            *backend.execution_fault.lock().unwrap() = None;
            let closed = bounded(agent.close(actor())).await;
            panic!("later ordinary input setup failed: {error:?}; close={closed:?}");
        }
    };
    let live_ids: Vec<_> = agent
        .owed_turns()
        .await
        .iter()
        .map(|turn| turn.execution_id().clone())
        .collect();
    let saved_ids = owed_turn_ids(&storage.snapshot());
    let still_rejected = bounded(agent.retry_declined_turns()).await;
    let pending_decision = storage.snapshot().invocations[0].decline.clone();
    let executions_before_retry = backend.executions.lock().unwrap().clone();

    backend.audit.reject_decline.store(false, Ordering::SeqCst);
    let recovered = bounded(agent.retry_declined_turns()).await;
    let acknowledged_decision = storage.snapshot().invocations[0].decline.clone();
    let executions_after_retry = backend.executions.lock().unwrap().clone();
    let declines: Vec<_> = backend
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            ExecutionAuditRecord::TurnResumed(record)
                if record.resumption() == &TurnResumption::Declined =>
            {
                Some(record.clone())
            }
            _ => None,
        })
        .collect();
    *backend.execution_fault.lock().unwrap() = None;
    let closed = bounded(agent.close(actor())).await;

    assert_eq!(closed, Ok(CloseOutcome { forced: false }));
    assert_eq!(first_decline, Err(AgentError::AuditFailure));
    assert_eq!(limited, Err(limit));
    assert!(live_ids.is_empty(), "live owed: {live_ids:?}");
    assert!(saved_ids.is_empty(), "saved owed: {saved_ids:?}");
    assert_eq!(still_rejected, Err(AgentError::AuditFailure));
    let original_decision = original_decision.expect("original preparation exists");
    let pending_decision = pending_decision.expect("later limit cannot erase decline");
    assert!(!original_decision.acknowledged());
    assert!(!pending_decision.acknowledged());
    assert_eq!(pending_decision.event(), original_decision.event());
    assert_eq!(recovered, Ok(()));
    let acknowledged_decision = acknowledged_decision.expect("same decision acknowledged");
    assert!(acknowledged_decision.acknowledged());
    assert_eq!(acknowledged_decision.event(), original_decision.event());
    assert_eq!(
        acknowledged_decision.event().actor.as_ref(),
        Some(&resumer())
    );
    assert_eq!(executions_after_retry, executions_before_retry);
    assert_eq!(
        declines.len(),
        3,
        "original rejection, rejected retry, acknowledged retry"
    );
    assert!(declines.windows(2).all(|pair| pair[0] == pair[1]));
    assert!(declines
        .iter()
        .all(|record| record.resumed_by() == &resumer()));
}

/// `saved` after each save that `act` makes, as a process that ends there leaves it.
async fn saved_prefixes(
    storage: &MemoryStorage,
    act: impl std::future::Future<Output = ()> + Send + 'static,
) -> Vec<SessionSnapshot> {
    let mut acting = tokio::spawn(act);
    let mut saved = Vec::new();
    loop {
        let (started, reached) = oneshot::channel();
        let (release, held) = oneshot::channel();
        storage.0.lock().unwrap().pause_save = Some((started, held));
        tokio::select! {
            biased;
            done = &mut acting => {
                done.unwrap();
                storage.0.lock().unwrap().pause_save = None;
                saved.push(storage.snapshot());
                return saved;
            }
            _ = reached => saved.push(storage.snapshot()),
        }
        release.send(()).unwrap();
    }
}

fn lost_after(saved: &[SessionSnapshot], id: &str) -> Vec<String> {
    saved
        .iter()
        .filter(|snapshot| {
            !owed_turn_ids(snapshot)
                .iter()
                .any(|owed| owed.as_str() == id)
        })
        .filter_map(|snapshot| {
            let turn = snapshot
                .invocations
                .iter()
                .find(|turn| turn.request.execution_id.as_str() == id)?;
            Some(format!(
                "result {:?}, last edge {:?}",
                turn.result,
                turn.scheduling.last().map(|edge| edge.stage)
            ))
        })
        .collect()
}

#[tokio::test]
async fn a_turn_the_hosts_shutdown_cuts_is_owed_wherever_the_process_dies() {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_report.lock().unwrap() = Some(ExecutionReport::cancelled_locally(
        CleanupReport::confirmed(CloseOutcome { forced: false }),
    ));
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("stopped"));
    bounded(backend.dispatched.notified()).await;
    let saved = bounded(saved_prefixes(&storage, async move {
        agent.suspend(resumer()).await.unwrap();
        let _ = running.await;
    }))
    .await;
    assert!(saved.len() > 1);
    let lost = lost_after(&saved, "stopped");
    assert!(lost.is_empty(), "nothing goes on with it after: {lost:#?}");
}

#[tokio::test]
async fn a_turn_the_agent_finished_is_not_run_again_wherever_the_process_dies() {
    let (agent, backend, storage) = workflow().await;
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("finished"));
    bounded(backend.dispatched.notified()).await;
    let saved = bounded(saved_prefixes(&storage, async move {
        release.send(()).unwrap();
        assert_eq!(running.await.unwrap(), Ok(ExecutionOutcome::Completed));
    }))
    .await;
    let mut again = Vec::new();
    for snapshot in saved {
        let turn = &snapshot.invocations[0];
        let said_finished = turn
            .events
            .iter()
            .any(|event| matches!(event.update(), ExecutionUpdate::Finished(_)));
        if !said_finished {
            continue;
        }
        let shown = format!(
            "result {:?}, last edge {:?}",
            turn.result,
            turn.scheduling.last().map(|edge| edge.stage)
        );
        let restored = MemoryStorage::default();
        restored.0.lock().unwrap().snapshot = Some(snapshot);
        let (agent, _backend, _storage, _hold) = restore_holding(restored).await;
        for owed in agent.owed_turns().await {
            if let Ok(Resumed::Continued(_)) = bounded(agent.resume_turn(&owed, resumer())).await {
                again.push(shown.clone());
            }
        }
        let settled = &agent
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .invocations[0];
        assert_eq!(
            settled.result,
            Some(Ok(ExecutionOutcome::Completed)),
            "{shown}"
        );
        assert_eq!(
            settled.scheduling.last().unwrap().cause,
            SchedulingCause::ExecutionSettled
        );
        let _ = bounded(agent.close(actor())).await;
    }
    assert!(again.is_empty(), "run again after: {again:#?}");
}

async fn recovered(snapshot: SessionSnapshot) -> (InvocationRecord, usize) {
    let restored = MemoryStorage::default();
    restored.0.lock().unwrap().snapshot = Some(snapshot);
    let (agent, _backend, _storage, _hold) = restore_holding(restored).await;
    let mut continued = 0;
    for owed in agent.owed_turns().await {
        if let Ok(Resumed::Continued(_)) = bounded(agent.resume_turn(&owed, resumer())).await {
            continued += 1;
        }
    }
    let turn = agent
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .invocations[0]
        .clone();
    let _ = bounded(agent.close(actor())).await;
    (turn, continued)
}

#[tokio::test]
async fn a_turn_a_close_ends_keeps_its_caller_wherever_the_process_dies() {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_report.lock().unwrap() = Some(ExecutionReport::cancelled_locally(
        CleanupReport::confirmed(CloseOutcome { forced: false }),
    ));
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("closed"));
    bounded(backend.dispatched.notified()).await;
    let saved = bounded(saved_prefixes(&storage, async move {
        agent.close(actor()).await.unwrap();
        let _ = running.await;
    }))
    .await;
    let mut without_ending = 0;
    for snapshot in saved {
        if snapshot.invocations[0].provider_report.is_none() {
            continue;
        }
        without_ending += usize::from(snapshot.invocations[0].ending().is_none());
        let (turn, continued) = recovered(snapshot).await;
        assert_eq!(continued, 0);
        let ending = turn.ending().unwrap();
        assert_eq!(ending.cause, SchedulingCause::SessionClosed);
        assert_eq!(ending.actor.as_ref(), Some(&actor()));
    }
    assert!(without_ending > 0);
}

/// Runs one turn the provider answers with `report`, and reads the ending and
/// the number of successors after a restart from each save since the report.
async fn endings_after(
    events: Vec<ExecutionUpdate>,
    report: ExecutionReport,
    stop: bool,
) -> Vec<(bool, InvocationSchedulingEvent, usize)> {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_report.lock().unwrap() = Some(report);
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("ended"));
    bounded(backend.dispatched.notified()).await;
    for update in events {
        let event = ExecutionEvent::new(request("ended").execution_id, update);
        backend.output.lock().unwrap().send(Some(event)).unwrap();
    }
    let saved = bounded(saved_prefixes(&storage, async move {
        if stop {
            let _ = agent.suspend(resumer()).await;
        } else {
            release.send(()).unwrap();
        }
        let _ = running.await;
    }))
    .await;
    let mut endings = Vec::new();
    for snapshot in saved {
        if snapshot.invocations[0].provider_report.is_none() {
            continue;
        }
        let has_result = snapshot.invocations[0].result.is_some();
        let (turn, continued) = recovered(snapshot).await;
        endings.push((has_result, turn.ending().unwrap().clone(), continued));
    }
    endings
}

#[tokio::test]
async fn a_failure_after_the_agent_said_cancelled_ends_the_turn_once_it_is_the_result() {
    let report = ExecutionReport::new(
        None,
        Some(AgentError::Transport("connection lost".into())),
        ProviderSessionState::Usable,
    );
    let told = vec![ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)];
    let endings = endings_after(told, report, false).await;
    for has in [false, true] {
        assert!(endings.iter().any(|(has_result, _, _)| *has_result == has));
    }
    for (has_result, ending, continued) in endings {
        let (cause, successors) = if has_result {
            (SchedulingCause::ExecutionSettled, 0)
        } else {
            (SchedulingCause::Interrupted, 1)
        };
        assert_eq!((ending.cause, continued), (cause, successors));
    }
}

#[tokio::test]
async fn a_saved_failure_of_a_cancelled_turn_gets_one_ending_for_each_stop() {
    for (cause, ending) in [
        (
            SchedulingCause::RunnerStopped,
            SchedulingCause::ExecutionSettled,
        ),
        (
            SchedulingCause::Suspended,
            SchedulingCause::ExecutionSettled,
        ),
        (SchedulingCause::TurnStopped, SchedulingCause::TurnStopped),
        (
            SchedulingCause::SessionClosed,
            SchedulingCause::SessionClosed,
        ),
    ] {
        let mut snapshot = cut_off_while_running("ended").await.snapshot();
        capture_stop(&mut snapshot, "ended", cause);
        let turn = &mut snapshot.invocations[0];
        turn.events.push(ExecutionEvent::new(
            request("ended").execution_id,
            ExecutionUpdate::Finished(ExecutionOutcome::Cancelled),
        ));
        turn.result = Some(Err(AgentError::Storage(StorageError::Io("full".into()))));
        let (turn, continued) = recovered(snapshot).await;
        assert_eq!(continued, 0, "{cause:?}");
        assert_eq!(turn.ending().map(|edge| edge.cause), Some(ending));
    }
}

#[tokio::test]
async fn a_shutdown_the_agent_acknowledged_is_saved_with_the_result() {
    let report = ExecutionReport::new(
        Some(Ok(ExecutionOutcome::Cancelled)),
        None,
        ProviderSessionState::Usable,
    );
    let endings = endings_after(Vec::new(), report, true).await;
    assert!(endings.iter().any(|(has_result, _, _)| *has_result));
    for (has_result, ending, continued) in endings {
        assert_eq!(continued, 1);
        if has_result {
            assert_eq!(ending.cause, SchedulingCause::Suspended);
        }
    }
}

#[tokio::test]
async fn a_turn_a_refusal_stopped_does_not_go_on_wherever_the_process_dies() {
    for event in [
        None,
        Some(ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)),
    ] {
        let report = ExecutionReport::stopped_by_policy(ProviderSessionState::Usable);
        let endings = endings_after(event.into_iter().collect(), report, false).await;
        assert!(endings.iter().any(|(has_result, _, _)| !*has_result));
        for (_, ending, continued) in endings {
            assert_eq!(continued, 0);
            assert_eq!(ending.cause, SchedulingCause::ExecutionSettled);
        }
    }
}

#[tokio::test]
async fn a_turn_a_refusal_stopped_with_its_session_does_not_go_on() {
    for event in [
        None,
        Some(ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)),
    ] {
        let report = ExecutionReport::stopped_by_policy(ProviderSessionState::CleanupRequired);
        let endings = endings_after(event.into_iter().collect(), report, false).await;
        assert!(endings.iter().any(|(has_result, _, _)| *has_result));
        for (has_result, ending, continued) in endings {
            assert_eq!(continued, 0, "{has_result} {ending:?}");
        }
    }
}

fn stopping_refusal() -> ExecutionUpdate {
    ExecutionUpdate::ReviewDeclined(
        DeclinedReview::selected(
            ReviewDeclineId::new("1").unwrap(),
            ReviewDecline::new(
                Some("Bash"),
                ReviewDeclineReason::ToolNotReviewable,
                RefusalOutcome::EndTurn,
            ),
            Some(ApprovalRuleReference::new("refuse-shell", "1", actor()).unwrap()),
        )
        .unwrap(),
    )
}

#[tokio::test]
async fn a_saved_refusal_ends_the_turn_whatever_the_agent_answers() {
    for (result, failure, state) in [
        (
            Some(Ok(ExecutionOutcome::Cancelled)),
            None,
            ProviderSessionState::Usable,
        ),
        (
            None,
            Some(AgentError::Deadline),
            ProviderSessionState::CleanupRequired,
        ),
    ] {
        let report = ExecutionReport::new(result, failure, state);
        for (has_result, ending, continued) in
            endings_after(vec![stopping_refusal()], report.clone(), false).await
        {
            assert_eq!(continued, 0, "{report:?} {has_result} {ending:?}");
            assert_ne!(ending.cause, SchedulingCause::Interrupted, "{report:?}");
        }
    }
}

#[tokio::test]
async fn a_history_that_went_on_with_a_refused_turn_still_opens() {
    for declined in [false, true] {
        let (agent, backend, storage) = workflow().await;
        let (_release, gate) = oneshot::channel();
        *backend.execution_gate.lock().unwrap() = Some(gate);
        let running = Mode::Queued.start(agent.clone(), request("ended"));
        bounded(backend.dispatched.notified()).await;
        let saved = storage.snapshot();
        let _ = bounded(agent.close(actor())).await;
        let _ = running.await;

        let restored = MemoryStorage::default();
        restored.0.lock().unwrap().snapshot = Some(saved);
        let (agent, _backend, storage, _hold) = restore_holding(restored).await;
        let owed = agent.owed_turns().await.pop().unwrap();
        if declined {
            bounded(agent.decline_turn(&owed, resumer())).await.unwrap();
        } else {
            bounded(agent.resume_turn(&owed, resumer())).await.unwrap();
        }
        let mut history = storage.snapshot();
        let _ = bounded(agent.close(actor())).await;
        history.invocations[0].events.push(ExecutionEvent::new(
            request("ended").execution_id,
            stopping_refusal(),
        ));

        let restored = MemoryStorage::default();
        restored.0.lock().unwrap().snapshot = Some(history);
        let (agent, _backend, _storage, _hold) = restore_holding(restored).await;
        assert!(agent
            .owed_turns()
            .await
            .iter()
            .all(|turn| turn.execution_id().as_str() != "ended"));
        let _ = bounded(agent.close(actor())).await;
    }
}

#[tokio::test]
async fn a_turn_told_two_endings_does_not_go_on_wherever_the_process_dies() {
    let report = ExecutionReport::new(
        Some(Ok(ExecutionOutcome::Cancelled)),
        None,
        ProviderSessionState::Usable,
    );
    let endings = endings_after(
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Completed)],
        report,
        false,
    )
    .await;
    assert!(endings.iter().any(|(has_result, _, _)| !*has_result));
    for (_, _, continued) in endings {
        assert_eq!(continued, 0);
    }
}

#[tokio::test]
async fn a_close_while_a_turn_is_prepared_never_leaves_it_owed_with_its_result() {
    let (agent, backend, storage) = workflow().await;
    let (release, gate) = oneshot::channel();
    *backend.prepare_gate.lock().unwrap() = Some(gate);
    let running = Mode::Queued.start(agent.clone(), request("closed"));
    bounded(backend.preparing.notified()).await;
    let saved = bounded(saved_prefixes(&storage, async move {
        let closing = tokio::spawn(async move { agent.close(actor()).await });
        tokio::task::yield_now().await;
        let _ = release.send(());
        let _ = closing.await.unwrap();
        let _ = running.await;
    }))
    .await;
    let mut ended = 0;
    for snapshot in saved {
        if snapshot.invocations[0].result.is_none() {
            continue;
        }
        ended += 1;
        let (turn, continued) = recovered(snapshot).await;
        assert_eq!(continued, 0);
        assert_eq!(turn.ending().unwrap().cause, SchedulingCause::SessionClosed);
    }
    assert!(ended > 0);
}

#[tokio::test]
async fn a_turn_a_passing_failure_ends_is_owed_wherever_the_process_dies() {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        AgentError::Transport("pipe".into()),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let failed = Mode::Queued.start(agent.clone(), request("failed"));
    bounded(backend.dispatched.notified()).await;
    let saved = bounded(saved_prefixes(&storage, async move {
        release.send(()).unwrap();
        let _ = failed.await;
    }))
    .await;
    assert!(saved.len() > 1);
    let lost = lost_after(&saved, "failed");
    assert!(lost.is_empty(), "nothing goes on with it after: {lost:#?}");
    let told = |snapshot: &SessionSnapshot| snapshot.invocations[0].provider_report.is_some();
    for snapshot in saved.into_iter().filter(told) {
        let (turn, continued) = recovered(snapshot).await;
        assert_eq!(continued, 1);
        assert_eq!(turn.result, Some(Err(AgentError::Transport("pipe".into()))));
        assert_eq!(
            turn.ending().map(|edge| (edge.stage, edge.cause)),
            Some((InvocationStage::Settled, SchedulingCause::ExecutionFailed))
        );
    }
}

#[tokio::test]
async fn a_turn_a_final_failure_ends_gets_its_ending_and_does_not_go_on() {
    let (agent, backend, storage) = workflow().await;
    *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
        AgentError::InvalidInput("refused".into()),
        ProviderSessionState::Usable,
    ));
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let failed = Mode::Queued.start(agent.clone(), request("refused"));
    bounded(backend.dispatched.notified()).await;
    let saved = bounded(saved_prefixes(&storage, async move {
        release.send(()).unwrap();
        let _ = failed.await;
    }))
    .await;
    let mut without_ending = 0;
    for snapshot in saved {
        if snapshot.invocations[0].provider_report.is_none() {
            continue;
        }
        without_ending += usize::from(snapshot.invocations[0].ending().is_none());
        let (turn, continued) = recovered(snapshot).await;
        assert_eq!(continued, 0);
        assert_eq!(
            turn.ending().map(|edge| (edge.stage, edge.cause)),
            Some((InvocationStage::Settled, SchedulingCause::ExecutionFailed))
        );
    }
    assert!(without_ending > 0);
}

#[tokio::test]
async fn a_turn_the_agent_cancelled_itself_does_not_go_on_once_its_result_is_saved() {
    let report = ExecutionReport::new(
        Some(Ok(ExecutionOutcome::Cancelled)),
        None,
        ProviderSessionState::Usable,
    );
    let endings = endings_after(Vec::new(), report, false).await;
    assert!(endings.iter().any(|(has_result, _, _)| *has_result));
    for (has_result, ending, continued) in endings {
        if has_result {
            assert_eq!(continued, 0);
            assert_eq!(ending.cause, SchedulingCause::ExecutionSettled);
        }
    }
}
