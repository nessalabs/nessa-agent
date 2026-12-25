use super::fate::{Applied, Cause, Fate, Fault, Faults, Outcome, Owing, Sent, Stands, Step};

fn sent() -> Sent {
    match kani::any::<u8>() % 3 {
        0 => Sent::Immediate,
        1 => Sent::Queued,
        _ => Sent::IntoRunningTurn,
    }
}

fn cause() -> Cause {
    match kani::any::<u8>() % 5 {
        0 => Cause::Restart,
        1 => Cause::Failed,
        2 => Cause::RunnerStopped,
        3 => Cause::Stopped,
        _ => Cause::Final,
    }
}

fn faults() -> Faults {
    let faults = Faults::NONE.and(Fault {
        retryable: kani::any(),
        limit: kani::any(),
        counts: true,
    });
    if kani::any() {
        faults.beside_a_result()
    } else {
        faults
    }
}

fn outcome() -> Outcome {
    match kani::any::<u8>() % 3 {
        0 => Outcome::Finished,
        1 => Outcome::Cancelled,
        _ => Outcome::Failed(faults()),
    }
}

fn step() -> Step {
    match kani::any::<u8>() % 7 {
        0 => Step::Dispatched,
        1 => Step::Joined,
        2 => Step::NotTaken,
        3 => Step::StopAsked(cause()),
        4 => Step::Result(outcome()),
        5 => Step::Ended(cause()),
        _ => Step::Declined,
    }
}

fn valid() -> Fate {
    let stop = kani::any::<bool>().then(cause);
    let result = kani::any::<bool>().then(outcome);
    let end = kani::any::<bool>().then(cause);
    let fate = Fate::any(sent(), stop, result, end);
    kani::assume(fate.holds());
    fate
}

#[kani::proof]
fn proof_embed_014_a_new_message_holds() {
    let sent = sent();
    let fate = Fate::new(sent, kani::any());
    assert!(fate.holds());
    assert!(fate.applied() == Applied::Unknown);
    kani::cover!(sent == Sent::IntoRunningTurn);
}

#[kani::proof]
fn proof_embed_014_a_step_keeps_the_message_valid_or_changes_nothing() {
    let before = valid();
    let mut after = before;
    let saved = kani::any();
    let step = step();
    match after.step(step, saved) {
        Ok(()) => {
            assert!(after.holds());
            let taken_back = step == Step::NotTaken;
            assert!(taken_back || !before.may_have_been_given() || after.may_have_been_given());
            kani::cover!(after.applied() == Applied::No);
            kani::cover!(after.owing(true, false).is_some());
        }
        Err(_) => assert!(after == before),
    }
    kani::cover!(after == before);
}

#[kani::proof]
fn proof_embed_006_nothing_follows_a_no() {
    let before = valid();
    kani::assume(before.applied() == Applied::No);
    let mut after = before;
    let _ = after.step(step(), kani::any());
    assert!(!after.may_have_been_given());
    assert!(after.owing(false, false).is_none());
    let mut resumed = before;
    assert!(resumed.resume(true).is_err());
    kani::cover!(after != before);
}

#[kani::proof]
fn proof_embed_014_an_ending_that_owes_nothing_stays_so() {
    let before = valid();
    kani::assume(before.ended_owing_nothing());
    let mut after = before;
    let _ = after.step(step(), kani::any());
    assert!(after.ended_owing_nothing());
    kani::cover!(after != before);
}

#[kani::proof]
fn proof_embed_014_only_an_owed_ending_is_resumed() {
    let before = valid();
    let mut after = before;
    let resumed = after.resume(kani::any()).is_ok();
    assert!(!resumed || before.owing(false, false).is_some());
    assert!(!resumed || after.may_have_been_given() == before.may_have_been_given());
    assert!(!resumed || !after.hit_a_limit());
    assert!(resumed || after == before);
    assert!(after.holds());
    kani::cover!(resumed);
}

#[kani::proof]
fn proof_embed_014_later_messages_and_live_turns_only_take_away() {
    let fate = valid();
    let alone = fate.owing(false, false);
    let judged = fate.owing(kani::any(), kani::any());
    let only_ends = matches!(judged, Some(Owing::Ending | Owing::Finish));
    let given_up = only_ends && !fate.is_ended();
    assert!(judged.is_none() || judged == alone || (given_up && alone.is_some()));
    kani::cover!(judged != alone && given_up);
    kani::cover!(judged.is_some());
    kani::cover!(alone.is_some() && judged.is_none());
}

#[kani::proof]
fn proof_embed_013_a_fault_only_takes_the_retry_away() {
    let before = faults();
    let fault = Fault {
        retryable: kani::any(),
        limit: kani::any(),
        counts: kani::any(),
    };
    let after = before.and(fault);
    assert!(!after.can_be_retried() || before.can_be_retried());
    assert!(!before.is_limit() || after.is_limit());
    assert!(fault.counts || after.can_be_retried() == before.can_be_retried());
    kani::cover!(before.can_be_retried() && !after.can_be_retried());
}

#[kani::proof]
fn proof_embed_017_a_message_without_an_ending_is_owed_at_least_that() {
    let fate = valid();
    kani::assume(fate.never_settled());
    let superseded = kani::any();
    assert!(fate.owing(superseded, false).is_some());
    kani::cover!(superseded && fate.owing(superseded, false) == Some(Owing::Ending));
    kani::cover!(superseded && fate.owing(superseded, false) == Some(Owing::Finish));
}

#[kani::proof]
fn proof_embed_018_a_finished_turn_is_never_resumed() {
    let mut fate = valid();
    kani::assume(fate.is_finished());
    let owing = fate.owing(kani::any(), kani::any());
    assert!(!matches!(owing, Some(Owing::Resume { .. })));
    assert!(fate.resume(kani::any()).is_err());
    kani::cover!(owing == Some(Owing::Finish));
}

#[kani::proof]
fn proof_embed_019_a_message_left_unsent_never_reaches_the_agent() {
    let before = valid();
    kani::assume(before.was_left_unsent());
    let mut after = before;
    let _ = after.step(step(), kani::any());
    assert!(!after.may_have_been_given());
    kani::cover!(after.was_left_unsent() && after != before);
    kani::cover!(!after.was_left_unsent());
    kani::cover!(before.applied() == Applied::No);
}

#[kani::proof]
fn proof_embed_033_a_message_is_in_one_place() {
    let fate = valid();
    let live = kani::any();
    let owing = fate.owing(false, false);
    match fate.stands(live) {
        Stands::Held => assert!(live),
        Stands::Owed(needs) => assert!(!live && owing == Some(needs)),
        Stands::Over => {
            assert!(!live && !fate.never_settled());
            assert!(fate.owing(kani::any(), false).is_none());
        }
    }
    kani::cover!(fate.stands(false) == Stands::Over);
    kani::cover!(!live && owing.is_some() && fate.owing(true, false).is_none());
}
