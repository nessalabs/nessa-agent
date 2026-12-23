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
    assert!(owed_turn_ids(&storage.snapshot().invocations).is_empty());
}

/// What a process that died right after saving the agent's report leaves.
async fn died_after_the_report() -> MemoryStorage {
    let (agent, _backend, storage) = workflow().await;
    let finished = bounded(Mode::Queued.start(agent.clone(), request("finished"))).await;
    assert_eq!(finished.unwrap(), Ok(ExecutionOutcome::Completed));
    bounded(agent.close(actor())).await.unwrap();
    let copy = storage.0.lock().unwrap().at_provider_settlement.take();
    let copy = copy.unwrap();
    let record = &copy.invocations[0];
    let report = record.provider_report.as_ref().unwrap();
    assert_eq!(
        report.provider_result(),
        Some(&Ok(ExecutionOutcome::Completed))
    );
    assert_eq!(record.result, None);
    let saved = MemoryStorage::default();
    saved.0.lock().unwrap().snapshot = Some(copy);
    saved
}

#[tokio::test]
async fn spec_embed_018_a_turn_the_agent_finished_before_the_process_died_is_not_run_again() {
    for resumes in [true, false] {
        let (agent, backend, storage, _hold) = restore_holding(died_after_the_report().await).await;
        let turn = agent.owed_turns().await.remove(0);
        if resumes {
            let resumed = bounded(agent.resume_turn(&turn, resumer())).await;
            assert!(matches!(resumed, Ok(Resumed::NotOwed)));
        } else {
            bounded(agent.decline_turn(&turn, resumer())).await.unwrap();
        }
        assert!(agent.owed_turns().await.is_empty());
        let snapshot = storage.snapshot();
        assert_eq!(snapshot.invocations.len(), 1);
        let record = &snapshot.invocations[0];
        assert_eq!(record.result, Some(Ok(ExecutionOutcome::Completed)));
        let ending = record.scheduling.last().unwrap();
        assert_eq!(ending.stage, InvocationStage::Settled);
        assert_eq!(ending.cause, SchedulingCause::ExecutionSettled);
        assert!(resumptions(&backend).is_empty());
        assert_eq!(
            bounded(Mode::Queued.start(agent.clone(), request("finished")))
                .await
                .unwrap(),
            Ok(ExecutionOutcome::Completed)
        );
        assert!(backend.executions.lock().unwrap().is_empty());
        bounded(agent.close(actor())).await.unwrap();
    }
}
