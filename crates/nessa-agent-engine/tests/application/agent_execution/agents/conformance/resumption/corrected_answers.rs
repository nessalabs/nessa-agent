use super::*;

/// The agent runs `target` and `steer`, steered at it, waits in the queue
/// because the agent did not take it.
async fn a_steer_waiting_in_the_queue() -> (Agent, MemoryStorage, oneshot::Sender<()>) {
    waiting_in_the_queue("correction").await
}

async fn waiting_in_the_queue(steer: &str) -> (Agent, MemoryStorage, oneshot::Sender<()>) {
    let (agent, backend, storage) = workflow().await;
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let _target = Mode::Queued.start(agent.clone(), request("target"));
    bounded(backend.dispatched.notified()).await;
    *backend.target.lock().unwrap() = None;
    let delivery = bounded(agent.steer(request(steer), Submitter::owner(actor())))
        .await
        .unwrap();
    assert!(matches!(delivery, SteeringDelivery::Queued(_)));
    assert!(backend.steering.lock().unwrap().is_empty());
    (agent, storage, release)
}

async fn is_sent_once_after_a_restart(saved: SessionSnapshot, others: &[&str]) {
    let restored = MemoryStorage::default();
    restored.0.lock().unwrap().snapshot = Some(saved);
    let (agent, backend, storage, _hold) = restore_holding(restored).await;
    let owed = agent.owed_turns().await;
    assert_eq!(owed_ids(&owed), [others, &["correction"]].concat());
    let steer = owed.last().unwrap();
    assert!(!steer.dispatched());
    let Resumed::Continued(admission) = bounded(agent.resume_turn(steer, resumer())).await.unwrap()
    else {
        panic!("a steer the agent did not take is sent")
    };
    bounded(backend.dispatched.notified()).await;
    let text = successor_text(&storage, admission.id());
    assert!(text.starts_with("[Nessa restarted before this message reached you"));
    assert!(text.ends_with("message correction"));
    assert_eq!(
        *backend.executions.lock().unwrap(),
        [admission.id().clone()]
    );
    assert_eq!(owed_ids(&agent.owed_turns().await), others);
    let again = bounded(agent.resume_turn(steer, resumer())).await;
    assert!(matches!(again, Ok(Resumed::NotOwed)));
    bounded(agent.close(actor())).await.unwrap();
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (agent, _, _, _hold) = restore_holding(saved).await;
    assert_eq!(owed_ids(&agent.owed_turns().await), others);
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_017_a_steer_waiting_when_the_host_stops_is_sent_after_the_restart() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    bounded(agent.suspend(actor())).await.unwrap();
    is_sent_once_after_a_restart(storage.snapshot(), &[]).await;
}

#[tokio::test]
async fn spec_embed_017_a_steer_waiting_when_the_process_dies_is_sent_after_the_restart() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    is_sent_once_after_a_restart(saved, &["target"]).await;
}

#[tokio::test]
async fn spec_embed_017_a_steer_waiting_when_a_person_closes_is_not_sent_again() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    bounded(agent.close(actor())).await.unwrap();
    assert!(owed_turn_ids(&storage.snapshot()).is_empty());
}

#[tokio::test]
async fn spec_embed_017_a_steer_the_queue_took_in_is_sent_whatever_its_receipt_says() {
    for receipt in [
        SubmissionAcknowledgement::Pending,
        SubmissionAcknowledgement::Failed {
            audit: Some(AgentError::AuditFailure),
            storage: None,
        },
    ] {
        let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
        let mut saved = storage.snapshot();
        bounded(agent.close(actor())).await.unwrap();
        saved.invocations[1].acknowledgement = receipt;
        is_sent_once_after_a_restart(saved, &["target"]).await;
    }
}

#[tokio::test]
async fn spec_embed_017_a_steer_the_queue_never_took_in_is_not_sent_again() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let mut saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    saved.queue_history.retain(|entry| {
        !matches!(&entry.mutation, QueueMutation::Admitted { id, .. } if id.as_str() == "correction")
    });
    let owed = owed_turn_ids(&saved);
    assert_eq!(owed, [ExecutionId::new("target").unwrap()]);
}

#[tokio::test]
async fn spec_embed_017_a_waiting_steer_a_later_message_went_past_is_not_sent_again() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    bounded(agent.suspend(actor())).await.unwrap();
    let restored = MemoryStorage::default();
    restored.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (agent, _backend, storage) = workflow_from_storage(restored).await;
    assert_eq!(owed_ids(&agent.owed_turns().await), ["correction"]);
    let later = bounded(Mode::Queued.start(agent.clone(), request("later"))).await;
    assert_eq!(later.unwrap(), Ok(ExecutionOutcome::Completed));
    assert!(agent.owed_turns().await.is_empty());
    assert!(owed_turn_ids(&storage.snapshot()).is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

/// How much of a finished turn was saved before the process died.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Saved {
    LastEvent,
    Report,
    Outcome,
}

async fn died_after_saving(last: Saved) -> SessionSnapshot {
    let (agent, _backend, storage) = workflow().await;
    let finished = bounded(Mode::Queued.start(agent.clone(), request("finished"))).await;
    assert_eq!(finished.unwrap(), Ok(ExecutionOutcome::Completed));
    bounded(agent.close(actor())).await.unwrap();
    let copy = storage.0.lock().unwrap().at_provider_settlement.take();
    let mut copy = copy.unwrap();
    let record = &mut copy.invocations[0];
    assert!(record.provider_report.is_some());
    assert_eq!(record.result, None);
    let told = |event: &ExecutionEvent| {
        *event.update() == ExecutionUpdate::Finished(ExecutionOutcome::Completed)
    };
    assert!(record.events.iter().any(told));
    match last {
        Saved::LastEvent => record.provider_report = None,
        Saved::Report => {}
        Saved::Outcome => {
            record.result = Some(Ok(ExecutionOutcome::Completed));
            record.local_outcome = Some(ExecutionOutcome::Completed);
        }
    }
    copy
}

fn is_settled_as_finished(storage: &MemoryStorage) {
    let snapshot = storage.snapshot();
    assert_eq!(snapshot.invocations.len(), 1);
    let record = &snapshot.invocations[0];
    assert_eq!(record.result, Some(Ok(ExecutionOutcome::Completed)));
    let ending = record.scheduling.last().unwrap();
    assert_eq!(ending.stage, InvocationStage::Settled);
    assert_eq!(ending.cause, SchedulingCause::ExecutionSettled);
}

#[tokio::test]
async fn spec_embed_018_a_turn_the_agent_finished_before_the_process_died_is_not_run_again() {
    for last in [Saved::LastEvent, Saved::Report, Saved::Outcome] {
        for resumes in [true, false] {
            let saved = MemoryStorage::default();
            let died = died_after_saving(last).await;
            assert_eq!(owed_turn_ids(&died).len(), 1, "{last:?}");
            assert!(ended_turns(&died).resumable.is_empty(), "{last:?}");
            saved.0.lock().unwrap().snapshot = Some(died);
            let (agent, backend, storage, _hold) = restore_holding(saved).await;
            let turn = agent.owed_turns().await.remove(0);
            if resumes {
                let resumed = bounded(agent.resume_turn(&turn, resumer())).await;
                assert!(matches!(resumed, Ok(Resumed::NotOwed)));
            } else {
                let declined = bounded(agent.decline_turn(&turn, resumer())).await;
                assert_eq!(declined, Ok(Declined::AlreadyFinished));
            }
            assert!(agent.owed_turns().await.is_empty());
            let again = bounded(agent.decline_turn(&turn, resumer())).await;
            assert_eq!(again, Ok(Declined::AlreadyFinished));
            is_settled_as_finished(&storage);
            assert!(resumptions(&backend).is_empty());
            let repeated = Mode::Queued.start(agent.clone(), request("finished"));
            let repeated = bounded(repeated).await.unwrap();
            assert_eq!(repeated, Ok(ExecutionOutcome::Completed));
            assert!(backend.executions.lock().unwrap().is_empty());
            bounded(agent.close(actor())).await.unwrap();
        }
    }
}

#[tokio::test]
async fn spec_embed_018_a_finished_turn_whose_ending_was_not_saved_is_settled_by_the_next_start() {
    for lost in [1, 2] {
        let saved = MemoryStorage::default();
        saved.0.lock().unwrap().snapshot = Some(died_after_saving(Saved::Report).await);
        let (agent, _backend, storage, _hold) = restore_holding(saved).await;
        let turn = agent.owed_turns().await.remove(0);
        let writes = storage.0.lock().unwrap().writes;
        storage.0.lock().unwrap().fail_write = Some(writes + lost);
        let failed = bounded(agent.resume_turn(&turn, resumer())).await;
        assert!(matches!(failed, Err(AgentError::Storage(_))), "{lost}");
        let left = MemoryStorage::default();
        left.0.lock().unwrap().snapshot = Some(storage.snapshot());
        let (agent, backend, storage, _hold) = restore_holding(left).await;
        let turn = agent.owed_turns().await.remove(0);
        let resumed = bounded(agent.resume_turn(&turn, resumer())).await;
        assert!(matches!(resumed, Ok(Resumed::NotOwed)));
        is_settled_as_finished(&storage);
        assert!(backend.executions.lock().unwrap().is_empty());
        bounded(agent.close(actor())).await.unwrap();
    }
}

fn reopened(saved: SessionSnapshot) -> MemoryStorage {
    let storage = MemoryStorage::default();
    storage.0.lock().unwrap().snapshot = Some(saved);
    storage
}

fn told_of_the_end(event: &ExecutionEvent) -> bool {
    matches!(event.update(), ExecutionUpdate::Finished(_))
}

#[tokio::test]
async fn spec_embed_018_a_declined_turn_the_agent_had_failed_still_loads() {
    let mut died = died_after_saving(Saved::Report).await;
    let record = &mut died.invocations[0];
    record.events.retain(|event| !told_of_the_end(event));
    record.provider_report = Some(ExecutionReport::new(
        Some(Err(AgentError::Closed)),
        None,
        ProviderSessionState::CleanupRequired,
    ));
    let (agent, _backend, storage, _hold) = restore_holding(reopened(died)).await;
    let turn = agent.owed_turns().await.remove(0);
    let declined = bounded(agent.decline_turn(&turn, resumer())).await;
    assert_eq!(declined, Ok(Declined::LeftUndone));
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
    let (agent, _backend, _storage, _hold) = restore_holding(reopened(storage.snapshot())).await;
    assert!(agent.owed_turns().await.is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_018_a_finished_turn_that_was_once_run_again_still_loads() {
    let mut died = died_after_saving(Saved::LastEvent).await;
    let events = died.invocations[0].events.clone();
    died.invocations[0]
        .events
        .retain(|event| !told_of_the_end(event));
    let (agent, backend, storage, _hold) = restore_holding(reopened(died)).await;
    let turn = agent.owed_turns().await.remove(0);
    let resumed = bounded(agent.resume_turn(&turn, resumer())).await.unwrap();
    let Resumed::Continued(admission) = resumed else {
        panic!("a turn with no word from the agent is resumed")
    };
    let successor = admission.id().clone();
    bounded(backend.dispatched.notified()).await;
    let mut cut_off_again = storage.snapshot();
    cut_off_again.invocations[0].events = events;
    bounded(agent.close(actor())).await.unwrap();
    let (agent, _backend, _storage, _hold) = restore_holding(reopened(cut_off_again)).await;
    assert_eq!(
        owed_ids(&agent.owed_turns().await),
        [successor.as_str()],
        "only the turn that was cut off is owed"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_018_finished_turns_are_settled_without_a_decision_about_them() {
    for last in [Saved::LastEvent, Saved::Report, Saved::Outcome] {
        let died = died_after_saving(last).await;
        let (agent, backend, storage, _hold) = restore_holding(reopened(died)).await;
        assert_eq!(bounded(agent.settle_finished_turns()).await, Ok(1));
        is_settled_as_finished(&storage);
        assert_eq!(bounded(agent.settle_finished_turns()).await, Ok(0));
        assert!(agent.owed_turns().await.is_empty());
        assert!(backend.executions.lock().unwrap().is_empty());
        bounded(agent.close(actor())).await.unwrap();
    }
}

#[tokio::test]
async fn spec_embed_018_an_agent_that_gave_two_endings_is_settled_as_a_protocol_failure() {
    let mut died = died_after_saving(Saved::Report).await;
    let record = &mut died.invocations[0];
    record.provider_report = Some(ExecutionReport::new(
        Some(Ok(ExecutionOutcome::Refused)),
        None,
        ProviderSessionState::Usable,
    ));
    let (agent, backend, storage, _hold) = restore_holding(reopened(died)).await;
    assert_eq!(bounded(agent.settle_finished_turns()).await, Ok(1));
    let snapshot = storage.snapshot();
    let record = &snapshot.invocations[0];
    let Some(Err(AgentError::ExecutionObservation {
        error,
        execution_result,
    })) = &record.result
    else {
        panic!("both endings are kept: {:?}", record.result)
    };
    assert!(matches!(**error, AgentError::Protocol(_)));
    assert_eq!(
        execution_result.as_deref(),
        Some(&Ok(ExecutionOutcome::Refused))
    );
    assert!(record.ending().is_some());
    assert!(agent.owed_turns().await.is_empty());
    assert!(backend.executions.lock().unwrap().is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

fn prepared_stop(record: &InvocationRecord, cause: SchedulingCause) -> CancellationDecision {
    let queued = record.scheduling.last().unwrap();
    assert_eq!(queued.stage, InvocationStage::Queued);
    let event = InvocationSchedulingEvent {
        before: Some(InvocationStage::Queued),
        stage: InvocationStage::Cancelled,
        cause,
        actor: Some(actor()),
        steering_failure: None,
        at_ms: None,
        ..queued.clone()
    };
    CancellationDecision::new(event, false)
}

#[tokio::test]
async fn spec_embed_017_a_steer_whose_stop_was_prepared_when_the_process_died_is_sent() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let mut saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    let stop = prepared_stop(&saved.invocations[1], SchedulingCause::Suspended);
    saved.invocations[1].cancellation_delivery = Some(stop);
    is_sent_once_after_a_restart(saved, &["target"]).await;
}

#[tokio::test]
async fn spec_embed_017_a_steer_a_person_had_closed_when_the_process_died_is_only_ended() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let mut saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    let stop = prepared_stop(&saved.invocations[1], SchedulingCause::SessionClosed);
    saved.invocations[1].cancellation_delivery = Some(stop.clone());
    assert_eq!(owed_turn_ids(&saved).len(), 2);
    assert_eq!(ended_turns(&saved).resumable.len(), 1);
    let (agent, backend, storage, _hold) = restore_holding(reopened(saved)).await;
    let steer = agent.owed_turns().await.remove(1);
    let resumed = bounded(agent.resume_turn(&steer, resumer())).await;
    assert!(matches!(resumed, Ok(Resumed::NotOwed)));
    let ended = storage.snapshot().invocations[1].scheduling.last().cloned();
    assert_eq!(ended.as_ref(), Some(stop.event()));
    assert_eq!(owed_ids(&agent.owed_turns().await), ["target"]);
    assert!(backend.executions.lock().unwrap().is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_017_a_closed_message_with_no_resumes_left_is_only_ended() {
    let mut last = request("correction").execution_id;
    while let Some(next) = Resumption::of(&last).successor() {
        last = next;
    }
    for cause in [
        SchedulingCause::SessionClosed,
        SchedulingCause::RunnerStopped,
    ] {
        let (agent, storage, _hold) = waiting_in_the_queue(last.as_str()).await;
        let mut saved = storage.snapshot();
        bounded(agent.close(actor())).await.unwrap();
        let mut event = prepared_stop(&saved.invocations[1], cause).event().clone();
        if cause == SchedulingCause::RunnerStopped {
            event.actor = None;
        }
        saved.invocations[1].cancellation_delivery =
            Some(CancellationDecision::new(event.clone(), false));
        let (agent, backend, storage) = workflow_from_storage(reopened(saved)).await;
        let later = bounded(Mode::Queued.start(agent.clone(), request("later"))).await;
        assert_eq!(later.unwrap(), Ok(ExecutionOutcome::Completed));
        let steer = agent.owed_turns().await.pop().unwrap();
        assert_eq!(steer.execution_id(), &last);
        let resumed = bounded(agent.resume_turn(&steer, resumer())).await;
        assert!(matches!(resumed, Ok(Resumed::NotOwed)), "{cause:?}");
        let ended = storage.snapshot().invocations[1].scheduling.last().cloned();
        assert_eq!(ended.as_ref(), Some(&event));
        assert!(resumptions(&backend).is_empty());
        bounded(agent.close(actor())).await.unwrap();
    }
}

#[tokio::test]
async fn spec_embed_017_a_waiting_steer_left_behind_by_a_later_message_is_only_ended() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    let (agent, backend, storage) = workflow_from_storage(reopened(saved)).await;
    let later = bounded(Mode::Queued.start(agent.clone(), request("later"))).await;
    assert_eq!(later.unwrap(), Ok(ExecutionOutcome::Completed));
    let steer = agent.owed_turns().await.pop().unwrap();
    assert_eq!(steer.execution_id().as_str(), "correction");
    let ran = backend.executions.lock().unwrap().len();
    let resumed = bounded(agent.resume_turn(&steer, resumer())).await;
    assert!(matches!(resumed, Ok(Resumed::NotOwed)));
    assert!(storage.snapshot().invocations[1].ending().is_some());
    assert_eq!(backend.executions.lock().unwrap().len(), ran);
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_019_the_history_names_the_messages_that_were_never_sent() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let saved = storage.snapshot();
    bounded(agent.suspend(actor())).await.unwrap();
    let waiting = ended_turns(&storage.snapshot());
    let steer = request("correction").execution_id;
    assert!(waiting.unsent.is_empty());
    assert!(waiting.resumable.contains(&steer));
    let (agent, _backend, storage) = workflow_from_storage(reopened(saved)).await;
    let later = bounded(Mode::Queued.start(agent.clone(), request("later"))).await;
    assert_eq!(later.unwrap(), Ok(ExecutionOutcome::Completed));
    let owed = agent.owed_turns().await.pop().unwrap();
    bounded(agent.resume_turn(&owed, resumer())).await.unwrap();
    let left_behind = ended_turns(&storage.snapshot());
    assert_eq!(left_behind.unsent, std::slice::from_ref(&steer));
    assert!(!left_behind.resumable.contains(&steer));
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_019_a_message_sent_after_a_restart_is_no_longer_unsent() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    bounded(agent.suspend(actor())).await.unwrap();
    let (agent, _backend, storage, _hold) = restore_holding(reopened(storage.snapshot())).await;
    let owed = agent.owed_turns().await.pop().unwrap();
    let resumed = bounded(agent.resume_turn(&owed, resumer())).await;
    assert!(matches!(resumed, Ok(Resumed::Continued(_))));
    assert!(ended_turns(&storage.snapshot()).unsent.is_empty());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_019_a_stop_after_a_message_was_left_behind_is_saved() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    let (agent, _backend, storage) = workflow_from_storage(reopened(saved)).await;
    let later = bounded(Mode::Queued.start(agent.clone(), request("later"))).await;
    assert_eq!(later.unwrap(), Ok(ExecutionOutcome::Completed));
    let owed = agent.owed_turns().await.pop().unwrap();
    bounded(agent.decline_turn(&owed, actor())).await.unwrap();
    let saved = storage.snapshot();
    assert!(ended_turns(&saved).unsent.is_empty());
    let stopped = saved
        .invocations
        .iter()
        .find(|record| record.decline.is_some());
    assert_eq!(&stopped.unwrap().request.execution_id, owed.execution_id());
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_019_a_waiting_message_a_person_then_declined_is_not_unsent() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    bounded(agent.suspend(actor())).await.unwrap();
    let (agent, _backend, storage, _hold) = restore_holding(reopened(storage.snapshot())).await;
    let owed = agent.owed_turns().await.pop().unwrap();
    bounded(agent.decline_turn(&owed, actor())).await.unwrap();
    let later = ended_turns(&storage.snapshot());
    assert!(later.unsent.is_empty());
    assert!(!later.resumable.contains(owed.execution_id()));
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn spec_embed_017_a_message_stopped_behind_a_failure_and_left_behind_is_ended() {
    let (agent, storage, _hold) = a_steer_waiting_in_the_queue().await;
    let mut saved = storage.snapshot();
    bounded(agent.close(actor())).await.unwrap();
    let mut stop = prepared_stop(&saved.invocations[1], SchedulingCause::RunnerStopped);
    let mut event = stop.event().clone();
    event.actor = None;
    stop = CancellationDecision::new(event, false);
    saved.invocations[1].cancellation_delivery = Some(stop.clone());
    let (agent, _backend, storage) = workflow_from_storage(reopened(saved)).await;
    let later = bounded(Mode::Queued.start(agent.clone(), request("later"))).await;
    assert_eq!(later.unwrap(), Ok(ExecutionOutcome::Completed));
    let steer = agent.owed_turns().await.pop().unwrap();
    assert_eq!(steer.execution_id().as_str(), "correction");
    let resumed = bounded(agent.resume_turn(&steer, resumer())).await;
    assert!(matches!(resumed, Ok(Resumed::NotOwed)));
    let ended = storage.snapshot().invocations[1].scheduling.last().cloned();
    assert_eq!(ended.as_ref(), Some(stop.event()));
    bounded(agent.close(actor())).await.unwrap();
}
