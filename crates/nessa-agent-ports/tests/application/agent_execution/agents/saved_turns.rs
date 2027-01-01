use super::*;
use crate::agent_execution::{
    agents::saved_resumption::successor_request,
    executions::ExecutionRequest,
    permissions::ActionContext,
    providers::ProviderIdentity,
    sessions::{ProviderContext, SubmissionAcknowledgement},
};
use nessa_agent_domain::agent_execution::{
    executions::{Initiation, InvocationKind, Resumption},
    prompts::{AnsweredAsk, PersonWords, PromptText, UserMessage, ViewId, ViewPress, ViewVersion},
    sessions::{ExecutionSessionId, SessionId, ViewBody, ViewRecord, ViewStanding},
};

fn cancelled(id: usize, submission: SubmissionMode, cause: SchedulingCause) -> InvocationRecord {
    let steered = submission == SubmissionMode::Steering;
    let edge = |before, stage, cause| InvocationSchedulingEvent {
        kind: if steered {
            InvocationKind::Steering
        } else {
            InvocationKind::Queued
        },
        target: steered.then(|| ExecutionId::new("running").unwrap()),
        before,
        stage,
        cause,
        actor: None,
        steering_failure: None,
        at_ms: None,
    };
    let queued = InvocationStage::Queued;
    InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        request: ExecutionRequest {
            execution_id: ExecutionId::new(format!("turn-{id}")).unwrap(),
            user_message: UserMessage::text_only(PromptText::new("message").unwrap()),
            estimated_input_tokens: 1,
            reserved_output_tokens: 1,
        },
        submission,
        target_event_offset: None,
        actor: ActionContext::new("user", "surface", "request").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: Vec::new(),
        scheduling: vec![
            edge(None, queued, SchedulingCause::Submitted),
            edge(Some(queued), InvocationStage::Cancelled, cause),
        ],
        local_cancellation: None,
        stop_asked: None,
        provider_report: None,
        result: None,
        local_outcome: None,
    }
}

#[test]
fn spec_embed_014_a_saved_decision_about_a_steered_message_still_loads() {
    for cause in [SchedulingCause::Suspended, SchedulingCause::RunnerStopped] {
        let steered = cancelled(0, SubmissionMode::Steering, cause);
        assert!(stopped_owed(&steered, 1));
        assert!(owed_among(&[steered], &HashSet::new(), |_| false).is_empty());
    }
}

#[test]
fn spec_embed_014_every_waiting_message_of_a_long_queue_is_owed() {
    let turn = |id| cancelled(id, SubmissionMode::Queued, SchedulingCause::RunnerStopped);
    let mut history: Vec<_> = (0..500).map(turn).collect();
    let places: Vec<_> = owed_among(&history, &HashSet::new(), |_| false)
        .iter()
        .map(|it| it.index)
        .collect();
    assert_eq!(places, (0..500).collect::<Vec<_>>());
    history.push(cancelled(
        500,
        SubmissionMode::Queued,
        SchedulingCause::TurnStopped,
    ));
    assert!(owed_among(&history, &HashSet::new(), |_| false).is_empty());
}

fn saved(invocations: Vec<InvocationRecord>) -> SessionSnapshot {
    SessionSnapshot {
        id: SessionId::new("conversation").unwrap(),
        provider: ProviderIdentity::new("fixture", "model", "configuration").unwrap(),
        provider_context: ProviderContext::recorded_after(
            ExecutionSessionId::new("program").unwrap(),
            0,
        ),
        model_change: None,
        current_configuration: None,
        invocations,
        queue_history: Vec::new(),
        lease: None,
        notes: Vec::new(),
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
    }
}

fn seen(history: &[InvocationRecord], id: &str) -> Option<(Applied, bool, bool)> {
    let id = ExecutionId::new(id).unwrap();
    message_record(&saved(history.to_vec()), &id).map(|it| (it.applied, it.owed, it.ran))
}

#[test]
fn spec_embed_006_a_waiting_message_that_was_closed_never_went() {
    let queued = |id, cause| cancelled(id, SubmissionMode::Queued, cause);
    let history = [
        queued(0, SchedulingCause::SessionClosed),
        queued(1, SchedulingCause::Suspended),
    ];
    assert_eq!(seen(&history, "turn-0"), Some((Applied::No, false, false)));
    assert_eq!(
        seen(&history, "turn-1"),
        Some((Applied::Unknown, true, false))
    );
    assert_eq!(seen(&history, "turn-2"), None);
}

#[test]
fn spec_embed_005_a_message_says_how_its_last_turn_ended() {
    for cause in [
        SchedulingCause::RunnerStopped,
        SchedulingCause::SessionClosed,
        SchedulingCause::Withdrawn,
    ] {
        let history = saved(vec![cancelled(0, SubmissionMode::Queued, cause)]);
        let id = &history.invocations[0].request.execution_id;
        assert_eq!(message_record(&history, id).unwrap().ending, Some(cause));
    }
}

#[test]
fn spec_embed_006_a_message_and_its_successor_are_one() {
    let cause = SchedulingCause::Suspended;
    let first = cancelled(0, SubmissionMode::Queued, cause);
    let id = &first.request.execution_id;
    let next = Resumption::of(id).successor().unwrap();
    let mut second = cancelled(1, SubmissionMode::Queued, SchedulingCause::SessionClosed);
    second.resumed_from = Some(id.clone());
    second.request = successor_request(&first, cause, next.clone()).unwrap();
    let history = [first, second];
    assert_eq!(canonical_successors(&history), [Some(1), None]);
    assert_eq!(seen(&history, "turn-0"), Some((Applied::No, false, false)));
    assert_eq!(
        seen(&history, next.as_str()),
        Some((Applied::No, false, false))
    );
}

#[test]
fn spec_words_006_a_turn_run_again_carries_the_persons_words() {
    let cause = SchedulingCause::Suspended;
    let mut first = cancelled(0, SubmissionMode::Queued, cause);
    let words = PersonWords::new(
        ExecutionId::new("theirs").unwrap(),
        PromptText::new("Keep it").unwrap(),
    )
    .unwrap();
    first.request.user_message = first
        .request
        .user_message
        .passing_on(vec![words.clone()])
        .unwrap();
    let next = Resumption::of(&first.request.execution_id)
        .successor()
        .unwrap();
    let again = successor_request(&first, cause, next).unwrap();
    assert_eq!(again.user_message.person_words(), [words]);
}

#[test]
fn spec_embed_006_a_record_that_contradicts_itself_is_unknown() {
    let mut broken = cancelled(0, SubmissionMode::Queued, SchedulingCause::SessionClosed);
    let ending = broken.scheduling[1].clone();
    broken.scheduling.push(ending);
    assert_eq!(
        seen(&[broken], "turn-0"),
        Some((Applied::Unknown, false, false))
    );
}

fn pressing(id: usize, cause: SchedulingCause) -> InvocationRecord {
    let mut record = cancelled(id, SubmissionMode::Queued, cause);
    let press = ViewPress::new(
        ViewId::from_bytes([7; 16]),
        ViewVersion::new(1, 0).unwrap(),
        "send",
    )
    .unwrap();
    record.request.user_message = record.request.user_message.pressing(Some(press));
    record
}

fn standing(history: Vec<InvocationRecord>) -> ViewStanding {
    let view = ViewId::from_bytes([7; 16]);
    let mut snapshot = saved(history);
    let shown = snapshot.invocations[0].request.execution_id.clone();
    snapshot.views.push(ViewRecord {
        view,
        turn: shown.clone(),
        changed_by: shown,
        revision: 1,
        body: ViewBody::new("{}").unwrap(),
        ended: false,
    });
    snapshot.view_standings().remove(&view).unwrap()
}

#[test]
fn a_press_that_is_owed_holds_its_view_until_a_later_message_overtakes_it() {
    let press = pressing(0, SchedulingCause::RunnerStopped);
    let held = ViewVersion::new(1, 0).unwrap();
    assert_eq!(
        standing(vec![press.clone()]),
        ViewStanding::Answered(held, press.request.execution_id.clone())
    );
    let stopped = cancelled(1, SubmissionMode::Queued, SchedulingCause::TurnStopped);
    assert_eq!(
        standing(vec![press, stopped]),
        ViewStanding::Open(ViewVersion::new(1, 1).unwrap())
    );
}

#[test]
fn spec_chatview_017_the_words_a_press_sent_count_towards_what_a_chat_keeps() {
    let plain = pressing(0, SchedulingCause::SessionClosed);
    let mut changed = plain.clone();
    let press = plain.request.user_message.press().unwrap().clone();
    let words = "Late, sorry. é";
    changed.request.user_message = changed
        .request
        .user_message
        .pressing(Some(press.showing(Some(words)).unwrap()));
    assert_eq!(
        saved(vec![changed]).retained_bytes() - saved(vec![plain]).retained_bytes(),
        words.len()
    );
}

#[test]
fn spec_dset_012_a_turn_run_again_keeps_what_it_answered_and_it_counts() {
    let cause = SchedulingCause::Suspended;
    let plain = cancelled(0, SubmissionMode::Queued, cause);
    let mut first = plain.clone();
    let options = ["Saturday", "Sunday"];
    let asked = AnsweredAsk::new(&"a".repeat(32), "Which day?", options, Some(1)).unwrap();
    first.request.user_message = first.request.user_message.answering(Some(asked.clone()));
    let next = Resumption::of(&first.request.execution_id)
        .successor()
        .unwrap();
    let again = successor_request(&first, cause, next).unwrap();
    assert_eq!(again.user_message.answered(), Some(&asked));
    assert_eq!(
        saved(vec![first]).retained_bytes() - saved(vec![plain]).retained_bytes(),
        size_of_val(&asked) + asked.payload_bytes()
    );
}

#[test]
fn a_press_run_again_keeps_its_button_and_counts_once() {
    let cause = SchedulingCause::Suspended;
    let first = pressing(0, cause);
    let id = &first.request.execution_id;
    let next = Resumption::of(id).successor().unwrap();
    let again = |ending| {
        let mut second = cancelled(1, SubmissionMode::Queued, ending);
        second.resumed_from = Some(id.clone());
        second.request = successor_request(&first, cause, next.clone()).unwrap();
        second
    };
    let over = again(SchedulingCause::SessionClosed);
    assert_eq!(
        over.request.user_message.press(),
        first.request.user_message.press()
    );
    assert_eq!(
        standing(vec![first.clone(), over]),
        ViewStanding::Open(ViewVersion::new(1, 1).unwrap())
    );
    let mut running = again(cause);
    running.scheduling.truncate(1);
    assert_eq!(
        standing(vec![first.clone(), running]),
        ViewStanding::Answered(ViewVersion::new(1, 0).unwrap(), id.clone())
    );
}
