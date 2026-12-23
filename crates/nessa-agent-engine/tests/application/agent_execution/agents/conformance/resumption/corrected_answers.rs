use super::*;

/// The agent runs `target` and `correction`, steered at it, waits in the queue
/// because the agent did not take it.
async fn a_steer_waiting_in_the_queue() -> (Agent, MemoryStorage, oneshot::Sender<()>) {
    let (agent, backend, storage) = workflow().await;
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let _target = Mode::Queued.start(agent.clone(), request("target"));
    bounded(backend.dispatched.notified()).await;
    *backend.target.lock().unwrap() = None;
    let delivery = bounded(agent.steer(request("correction"), Submitter::owner(actor())))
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
    TheLastEvent,
    TheReport,
    TheResult,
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
        Saved::TheLastEvent => record.provider_report = None,
        Saved::TheReport => {}
        Saved::TheResult => {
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
    for last in [Saved::TheLastEvent, Saved::TheReport, Saved::TheResult] {
        for resumes in [true, false] {
            let saved = MemoryStorage::default();
            let died = died_after_saving(last).await;
            assert_eq!(owed_turn_ids(&died).len(), 1, "{last:?}");
            assert!(resumable_turn_ids(&died).is_empty(), "{last:?}");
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
        saved.0.lock().unwrap().snapshot = Some(died_after_saving(Saved::TheReport).await);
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
