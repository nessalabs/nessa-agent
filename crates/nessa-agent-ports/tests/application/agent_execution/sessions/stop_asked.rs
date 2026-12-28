//! The saved stop of one turn: which one is refused, replayed and restored alike.
use super::super::test_support::{invocation_mut, steered_log, text, DRAWN};
use super::*;
use crate::agent_execution::{
    permissions::ActionContext,
    sessions::{
        records::fold_changes, validation, InvocationCancellationEvent, InvocationSchedulingEvent,
        SessionChange,
    },
};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, InvocationKind, InvocationStage, SchedulingCause,
};

fn person() -> ActionContext {
    ActionContext::new("owner", "test", "stop").unwrap()
}

fn asked(cause: SchedulingCause, actor: Option<ActionContext>) -> SessionChange {
    SessionChange::StopAsked {
        execution_id: ExecutionId::new(DRAWN).unwrap(),
        event: InvocationCancellationEvent { cause, actor },
    }
}

fn stopped() -> SessionChange {
    asked(SchedulingCause::TurnStopped, Some(person()))
}

#[test]
fn a_saved_stop_is_one_of_a_single_turn_and_comes_once_before_its_ending() {
    let log = steered_log(&[], DRAWN, text(), Vec::new(), Vec::new());
    let with = |more: Vec<SessionChange>| fold_changes(None, &[log.clone(), more].concat());
    let valid = with(vec![stopped()]).unwrap();
    assert_eq!(validation::validate(&valid), Ok(()));

    let ended = SessionChange::SchedulingTransition {
        execution_id: ExecutionId::new(DRAWN).unwrap(),
        event: InvocationSchedulingEvent {
            kind: InvocationKind::Queued,
            target: None,
            before: Some(InvocationStage::Running),
            stage: InvocationStage::Cancelled,
            cause: SchedulingCause::TurnStopped,
            steering_failure: None,
            actor: Some(person()),
            at_ms: None,
        },
    };
    with(vec![stopped(), ended.clone()]).unwrap();
    for refused in [
        vec![stopped(), stopped()],
        vec![ended, stopped()],
        vec![asked(SchedulingCause::Suspended, Some(person()))],
        vec![asked(SchedulingCause::RunnerStopped, None)],
    ] {
        let read = with(refused).map(drop);
        assert!(matches!(read, Err(StorageError::Corrupt(_))), "{read:?}");
    }
    let mut restored = valid;
    invocation_mut(&mut restored, DRAWN).stop_asked = Some(InvocationCancellationEvent {
        cause: SchedulingCause::Suspended,
        actor: Some(person()),
    });
    assert!(validation::validate(&restored).is_err());
}
