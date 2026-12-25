use nessa_agent_core::fate::{
    Applied, Cause, Contradiction, Fault, Faults, Outcome, Owing, Sent, Stands, Step,
};
use nessa_agent_core::messages::Messages;

const RETRYABLE: Fault = Fault {
    retryable: true,
    limit: false,
    counts: true,
};
const REFUSED: Fault = Fault {
    retryable: false,
    ..RETRYABLE
};
const LIMIT: Fault = Fault {
    limit: true,
    ..REFUSED
};

fn failed(faults: &[Fault]) -> Step {
    let faults = faults.iter().copied().fold(Faults::NONE, Faults::and);
    Step::Result(Outcome::Failed(faults))
}

fn session(turns: &[(&'static str, Sent, &[Step])]) -> Messages<&'static str> {
    let mut messages = Messages::default();
    for (id, sent, steps) in turns {
        messages.admit(*id, *sent, true).unwrap();
        run(&mut messages, id, steps);
    }
    messages
}

fn run(messages: &mut Messages<&'static str>, id: &'static str, steps: &[Step]) {
    for step in steps {
        messages.step(&id, *step, true).unwrap();
    }
}

fn owed(messages: &Messages<&'static str>, live: &[&str]) -> Vec<&'static str> {
    let owed = messages.owed(|id| live.contains(id));
    owed.into_iter().map(|owed| *owed.id).collect()
}

const CUT: [Step; 2] = [Step::Dispatched, Step::Ended(Cause::Restart)];
const BEHIND: [Step; 1] = [Step::Ended(Cause::RunnerStopped)];

fn ran_into(fault: Fault) -> [Step; 3] {
    [
        Step::Dispatched,
        failed(&[fault]),
        Step::Ended(Cause::Failed),
    ]
}

const DONE: [Step; 3] = [
    Step::Dispatched,
    Step::Result(Outcome::Finished),
    Step::Ended(Cause::Final),
];

#[test]
fn spec_embed_014_a_cut_saved_without_its_result_is_owed() {
    let messages = session(&[("a", Sent::Queued, &CUT)]);
    assert_eq!(owed(&messages, &[]), ["a"]);
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
}

#[test]
fn spec_embed_014_an_earlier_fault_does_not_outlive_its_turn() {
    let mut messages = session(&[("a", Sent::Queued, &ran_into(RETRYABLE))]);
    messages.resume(&"a", true).unwrap();
    run(&mut messages, "a", &[Step::Ended(Cause::Restart)]);
    assert_eq!(owed(&messages, &[]), ["a"]);
    let fate = messages.fate(&"a").unwrap();
    assert!(fate.may_have_been_given());
}

#[test]
fn spec_embed_014_a_known_result_beside_a_fault_is_not_owed() {
    let faults = Faults::NONE.and(RETRYABLE).beside_a_result();
    let steps = [
        Step::Dispatched,
        Step::Result(Outcome::Failed(faults)),
        Step::Ended(Cause::Failed),
    ];
    let messages = session(&[("a", Sent::Queued, &steps)]);
    assert!(owed(&messages, &[]).is_empty());
}

fn owing_of_a(result: Step, stop: Option<Cause>, later: bool) -> Option<Owing> {
    let steps: Vec<_> = [Step::Dispatched]
        .into_iter()
        .chain(stop.map(Step::StopAsked))
        .chain([result])
        .collect();
    let mut turns = vec![("a", Sent::Queued, &steps[..])];
    if later {
        turns.push(("b", Sent::Queued, &DONE));
    }
    let messages = session(&turns);
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
    assert!(owed(&messages, &["a"]).is_empty());
    let owing = messages.owed(|_| false).first().map(|owed| owed.owing);
    owing
}

#[test]
fn spec_embed_014_a_result_saved_without_its_ending_is_owed_what_the_ending_would_leave() {
    let again = Some(Owing::Resume {
        behind_a_failure: false,
    });
    let cut = Step::Result(Outcome::Cancelled);
    let finish = Some(Owing::Finish);
    for (result, stop, later, owing) in [
        (failed(&[RETRYABLE]), None, false, again),
        (failed(&[RETRYABLE]), None, true, finish),
        (failed(&[REFUSED]), None, false, finish),
        (failed(&[LIMIT]), None, false, finish),
        (failed(&[RETRYABLE]), Some(Cause::Restart), false, finish),
        (
            failed(&[RETRYABLE]),
            Some(Cause::Stopped),
            false,
            Some(Owing::Ending),
        ),
        (cut, None, false, finish),
        (cut, Some(Cause::Restart), false, again),
        (cut, Some(Cause::Stopped), false, Some(Owing::Ending)),
    ] {
        assert_eq!(
            owing_of_a(result, stop, later),
            owing,
            "{result:?} {stop:?} {later}"
        );
    }
}

#[test]
fn spec_embed_014_a_cut_steer_cannot_be_declined() {
    let steps = [Step::Ended(Cause::Restart)];
    let mut messages = session(&[("a", Sent::IntoRunningTurn, &steps)]);
    assert!(owed(&messages, &[]).is_empty());
    assert_eq!(
        messages.step(&"a", Step::Declined, true),
        Err(Contradiction)
    );
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
}

#[test]
fn spec_embed_017_a_steer_the_agent_did_not_take_is_owed_when_the_host_stops() {
    let steps = [Step::NotTaken, Step::Ended(Cause::Restart)];
    let messages = session(&[("a", Sent::IntoRunningTurn, &steps)]);
    assert_eq!(owed(&messages, &[]), ["a"]);
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
}

#[test]
fn spec_embed_017_a_waiting_steer_is_not_owed_once_a_later_message_ran() {
    let steps = [Step::NotTaken, Step::Ended(Cause::Restart)];
    let mut messages = session(&[
        ("a", Sent::IntoRunningTurn, &steps),
        ("b", Sent::Queued, &DONE),
    ]);
    assert!(owed(&messages, &[]).is_empty());
    messages.release(|_| false);
    assert!(messages.fate(&"a").is_none());
}

#[test]
fn spec_embed_017_a_waiting_steer_stays_owed_when_a_later_message_never_ran() {
    let left = [
        &[][..],
        &[Step::Ended(Cause::Final)],
        &[Step::Ended(Cause::Stopped)],
        &[Step::Ended(Cause::Restart)],
    ];
    for ended in [None, Some(Step::Ended(Cause::Restart))] {
        for later in left {
            for (sent, refused) in [(Sent::Queued, None), (Sent::IntoRunningTurn, Some(()))] {
                let steer: Vec<_> = [Step::NotTaken].into_iter().chain(ended).collect();
                let refused = refused.map(|()| Step::NotTaken);
                let steps: Vec<_> = refused.into_iter().chain(later.iter().copied()).collect();
                let mut messages =
                    session(&[("a", Sent::IntoRunningTurn, &steer), ("b", sent, &steps)]);
                messages.release(|_| false);
                for live in [&[][..], &["b"]] {
                    assert_eq!(owed(&messages, live).first(), Some(&"a"), "{steps:?}");
                }
            }
        }
    }
}

#[test]
fn spec_embed_017_a_waiting_steer_left_behind_is_owed_only_its_ending() {
    for (later, steps) in [(Sent::Queued, &DONE[..]), (Sent::Immediate, &[])] {
        let mut messages = session(&[
            ("a", Sent::IntoRunningTurn, &[Step::NotTaken]),
            ("b", later, steps),
            ("c", Sent::Queued, &[Step::Ended(Cause::Final)]),
        ]);
        messages.release(|_| false);
        assert_eq!(messages.owed(|_| false)[0].owing, Owing::Ending);
        run(&mut messages, "a", &[Step::Ended(Cause::Restart)]);
        assert!(owed(&messages, &[]).is_empty());
    }
}

#[test]
fn spec_embed_017_a_message_stopped_behind_a_failure_is_owed_its_ending_when_not_sent() {
    let stopped = Step::StopAsked(Cause::RunnerStopped);
    for (sent, steps) in [
        (Sent::Queued, &[stopped][..]),
        (Sent::IntoRunningTurn, &[Step::NotTaken, stopped]),
    ] {
        let passed = session(&[("a", sent, steps), ("b", Sent::Queued, &DONE)]);
        let held = session(&[("l", Sent::Queued, &ran_into(LIMIT)), ("a", sent, steps)]);
        for mut messages in [passed, held] {
            let found = |messages: &Messages<&str>| {
                let owed = messages.owed(|_| false);
                owed.iter()
                    .find(|owed| *owed.id == "a")
                    .map(|owed| owed.owing)
            };
            assert_eq!(found(&messages), Some(Owing::Ending));
            run(&mut messages, "a", &[Step::Ended(Cause::RunnerStopped)]);
            assert_eq!(found(&messages), None);
        }
    }
}

#[test]
fn spec_embed_017_a_steer_left_behind_while_it_was_live_stays_left_behind() {
    let mut messages = session(&[
        (
            "a",
            Sent::IntoRunningTurn,
            &[Step::NotTaken, Step::Ended(Cause::RunnerStopped)],
        ),
        ("b", Sent::Immediate, &[]),
    ]);
    messages.release(|id| *id == "a");
    assert!(owed(&messages, &[]).is_empty());
    messages.release(|_| false);
    messages.release(|_| false);
    assert_eq!(messages.kept(), 0);
}

#[test]
fn spec_embed_018_a_finished_turn_without_its_ending_is_owed_only_that() {
    let steps = [Step::Dispatched, Step::Result(Outcome::Finished)];
    let mut messages = session(&[("a", Sent::Queued, &steps)]);
    assert_eq!(messages.owed(|_| false)[0].owing, Owing::Finish);
    assert!(owed(&messages, &["a"]).is_empty());
    assert_eq!(messages.resume(&"a", true), Err(Contradiction));
    run(&mut messages, "a", &[Step::Ended(Cause::Final)]);
    assert!(owed(&messages, &[]).is_empty());
}

#[test]
fn spec_embed_006_a_steer_the_agent_did_not_take_and_a_person_stopped_was_not_applied() {
    let steps = [Step::NotTaken, Step::Ended(Cause::Stopped)];
    let messages = session(&[("a", Sent::IntoRunningTurn, &steps)]);
    assert!(owed(&messages, &[]).is_empty());
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::No);
}

#[test]
fn spec_embed_006_an_unsaved_step_is_never_a_no() {
    let mut messages = Messages::default();
    messages.admit("a", Sent::Queued, true).unwrap();
    messages
        .step(&"a", Step::Ended(Cause::Final), false)
        .unwrap();
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
}

#[test]
fn spec_embed_014_a_message_resumed_after_the_one_behind_it_keeps_the_limit() {
    let mut messages = session(&[
        ("a", Sent::Queued, &ran_into(RETRYABLE)),
        ("b", Sent::Queued, &BEHIND),
    ]);
    assert_eq!(owed(&messages, &[]), ["a", "b"]);
    messages.resume(&"a", true).unwrap();
    run(&mut messages, "a", &ran_into(LIMIT));
    assert!(owed(&messages, &[]).is_empty());
}

#[test]
fn spec_embed_014_a_message_held_back_by_a_live_one_returns_when_that_is_cut() {
    let mut messages = session(&[
        ("a", Sent::Queued, &ran_into(RETRYABLE)),
        ("b", Sent::Queued, &[]),
    ]);
    assert!(owed(&messages, &["b"]).is_empty());
    messages.release(|id| *id == "b");
    assert_eq!(messages.kept(), 2);
    run(&mut messages, "b", &[Step::Ended(Cause::Restart)]);
    assert_eq!(owed(&messages, &[]), ["a", "b"]);
}

#[test]
fn spec_embed_014_a_long_session_keeps_what_is_owed_and_the_newest() {
    let mut messages = Messages::default();
    messages.admit(0_u32, Sent::Queued, true).unwrap();
    for step in CUT {
        messages.step(&0, step, true).unwrap();
    }
    for id in 1..500 {
        messages.admit(id, Sent::Queued, true).unwrap();
        for step in DONE {
            messages.step(&id, step, true).unwrap();
        }
        messages.release(|_| false);
        assert_eq!(messages.kept(), 2);
    }
    let owed: Vec<_> = messages
        .owed(|_| false)
        .iter()
        .map(|owed| *owed.id)
        .collect();
    assert_eq!(owed, [0]);
}

#[test]
fn spec_embed_014_a_declined_message_is_kept_until_its_ending_is_saved() {
    let mut messages = session(&[("a", Sent::Queued, &CUT), ("b", Sent::Queued, &DONE)]);
    run(&mut messages, "a", &[Step::Declined]);
    messages.release(|_| false);
    assert_eq!(messages.kept(), 2);
    run(&mut messages, "a", &[Step::Ended(Cause::Final)]);
    messages.release(|_| false);
    assert_eq!(messages.kept(), 1);
}

#[test]
fn spec_embed_006_a_message_stopped_before_it_ran_at_once_was_not_applied() {
    let steps = [Step::NotTaken, Step::Result(Outcome::Cancelled)];
    let messages = session(&[("a", Sent::Immediate, &steps)]);
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::No);
    let steps = [Step::Result(Outcome::Finished)];
    let messages = session(&[("a", Sent::Immediate, &steps)]);
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
}

#[test]
fn spec_embed_014_a_message_run_at_once_is_let_go_when_it_settles() {
    let mut messages = Messages::default();
    for id in 0..500_u32 {
        messages.admit(id, Sent::Immediate, true).unwrap();
        let done = Step::Result(Outcome::Finished);
        messages.step(&id, done, true).unwrap();
        messages.release(|_| false);
        assert_eq!(messages.kept(), 0);
    }
}

#[test]
fn spec_embed_014_a_settled_message_that_stays_live_is_let_go() {
    let mut messages = session(&[("a", Sent::Queued, &DONE), ("b", Sent::Queued, &DONE)]);
    assert!(messages.owed(|_| true).is_empty());
    messages.release(|_| false);
    assert_eq!(messages.kept(), 1);
}

#[test]
fn spec_embed_014_a_stop_saved_after_a_failed_ending_ends_the_retry() {
    let mut messages = session(&[("a", Sent::Queued, &ran_into(RETRYABLE))]);
    run(&mut messages, "a", &[Step::StopAsked(Cause::Stopped)]);
    assert!(owed(&messages, &[]).is_empty());
}

#[test]
fn spec_embed_014_messages_cut_in_the_queue_and_resumed_are_let_go() {
    for last in [DONE, ran_into(RETRYABLE), ran_into(LIMIT)] {
        let mut messages = Messages::default();
        for id in 0..500_u32 {
            messages.admit(id, Sent::Queued, true).unwrap();
            messages
                .step(&id, Step::Ended(Cause::Restart), true)
                .unwrap();
            messages.resume(&id, true).unwrap();
            for step in last {
                messages.step(&id, step, true).unwrap();
            }
            messages.release(|_| false);
            assert!(messages.kept() <= 1);
        }
    }
}

#[test]
fn spec_embed_014_an_owed_message_can_be_ended_without_a_decline() {
    let mut messages = session(&[("a", Sent::Queued, &CUT)]);
    run(&mut messages, "a", &[Step::Ended(Cause::Final)]);
    assert!(owed(&messages, &[]).is_empty());
    assert_eq!(messages.fate(&"a").unwrap().applied(), Applied::Unknown);
}

#[test]
fn spec_embed_014_a_failure_behind_a_finished_message_is_let_go() {
    let mut messages = session(&[
        ("a", Sent::Queued, &ran_into(RETRYABLE)),
        ("b", Sent::Queued, &DONE),
    ]);
    messages.release(|_| false);
    assert!(messages.fate(&"a").is_none());
    assert_eq!(messages.kept(), 1);
}

#[test]
fn spec_embed_014_a_run_of_failures_keeps_only_the_newest() {
    let mut messages = Messages::default();
    for id in 0..500_u32 {
        messages.admit(id, Sent::Queued, true).unwrap();
        for step in ran_into(RETRYABLE) {
            messages.step(&id, step, true).unwrap();
        }
        messages.release(|_| false);
        assert_eq!(messages.kept(), 1);
    }
}

#[test]
fn spec_embed_014_a_message_that_may_still_be_owed_frees_nothing() {
    let mut messages = session(&[
        ("a", Sent::Queued, &ran_into(RETRYABLE)),
        ("b", Sent::Queued, &[failed(&[RETRYABLE])]),
    ]);
    assert!(owed(&messages, &["b"]).is_empty());
    messages.release(|id| *id == "b");
    run(&mut messages, "b", &[Step::Ended(Cause::Failed)]);
    assert_eq!(owed(&messages, &[]), ["a", "b"]);
}

#[test]
fn spec_embed_014_an_ended_message_frees_earlier_ones_while_it_may_still_step() {
    let mut messages = Messages::default();
    for id in 0..500_u32 {
        messages.admit(id, Sent::Queued, true).unwrap();
        let ending = if id == 499 {
            Cause::Final
        } else {
            Cause::RunnerStopped
        };
        messages.step(&id, Step::Ended(ending), true).unwrap();
    }
    messages.release(|id| *id == 499);
    assert_eq!(messages.kept(), 1);
}

#[test]
fn spec_embed_014_messages_stopped_behind_a_failure_are_let_go_once_overtaken() {
    let mut messages = Messages::default();
    for id in 0..500_u32 {
        let ending = [Cause::RunnerStopped, Cause::Final][usize::from(id % 2 == 1)];
        messages.admit(id, Sent::Queued, true).unwrap();
        messages.step(&id, Step::Ended(ending), true).unwrap();
        messages.release(|_| false);
        assert!(messages.kept() <= 2);
    }
}

fn left_unsent(messages: &Messages<&'static str>, id: &'static str) -> bool {
    messages.fate(&id).unwrap().was_left_unsent()
}

#[test]
fn spec_embed_019_a_message_the_host_stopped_in_the_queue_was_left_unsent() {
    for cause in [Cause::Restart, Cause::RunnerStopped] {
        let queued = session(&[("a", Sent::Queued, &[Step::Ended(cause)])]);
        assert!(left_unsent(&queued, "a"), "{cause:?}");
        let steps = [Step::NotTaken, Step::Ended(cause)];
        let steered = session(&[("a", Sent::IntoRunningTurn, &steps)]);
        assert!(left_unsent(&steered, "a"), "{cause:?}");
    }
}

#[test]
fn spec_embed_019_a_message_somebody_decided_about_was_not_left_unsent() {
    let left = Step::Ended(Cause::Restart);
    let deciding = [left, Step::Declined];
    let decided = [left, Step::Declined, Step::Ended(Cause::Final)];
    let given_up = [left, Step::Ended(Cause::Final)];
    let asked = [Step::StopAsked(Cause::Stopped), left];
    for steps in [&deciding[..], &decided, &given_up, &asked] {
        let messages = session(&[("a", Sent::Queued, steps)]);
        assert!(!left_unsent(&messages, "a"), "{steps:?}");
    }
}

#[test]
fn spec_embed_019_a_message_a_person_stopped_or_the_agent_may_have_was_not_left_unsent() {
    let ran = [Step::Dispatched, Step::Ended(Cause::Restart)];
    let stopped = [Step::Ended(Cause::Stopped)];
    let withdrawn = [Step::Ended(Cause::Final)];
    for steps in [&ran[..], &stopped, &withdrawn] {
        let messages = session(&[("a", Sent::Queued, steps)]);
        assert!(!left_unsent(&messages, "a"), "{steps:?}");
    }
    let unsure = [Step::Ended(Cause::Restart)];
    let steered = session(&[("a", Sent::IntoRunningTurn, &unsure)]);
    assert!(!left_unsent(&steered, "a"));
}

#[test]
fn spec_embed_019_a_message_an_earlier_try_gave_was_not_left_unsent() {
    let ran = [Step::Dispatched, Step::Ended(Cause::Restart)];
    let mut messages = session(&[("a", Sent::Queued, &ran)]);
    messages.resume(&"a", true).unwrap();
    run(&mut messages, "a", &[Step::Ended(Cause::Restart)]);
    assert!(!left_unsent(&messages, "a"));
}

#[test]
fn spec_embed_033_what_waited_behind_a_limit_when_the_process_died_is_held() {
    let limited = session(&[
        ("limited", Sent::Queued, &ran_into(LIMIT)),
        ("behind", Sent::Queued, &[]),
    ]);
    let left = limited.owed(|_| false);
    let left: Vec<_> = left.iter().map(|owed| (*owed.id, owed.owing)).collect();
    assert_eq!(left, [("behind", Owing::Finish)]);
    assert_eq!(limited.owed(|id| *id == "behind"), []);

    let mut held = limited;
    run(&mut held, "behind", &BEHIND);
    assert_eq!(owed(&held, &[]), [""; 0]);
    let alone = held.fate(&"behind").unwrap().stands(false);
    assert!(matches!(alone, Stands::Owed(Owing::Resume { .. })));
}

#[test]
fn spec_embed_033_a_start_that_failed_gets_its_ending() {
    for (fault, owing) in [
        (REFUSED, Owing::Finish),
        (
            RETRYABLE,
            Owing::Resume {
                behind_a_failure: false,
            },
        ),
    ] {
        let failed = session(&[("sent", Sent::Queued, &[failed(&[fault])])]);
        let fate = failed.fate(&"sent").unwrap();
        assert_eq!(fate.stands(false), Stands::Owed(owing));
        assert_eq!(fate.stands(true), Stands::Held);
    }
}
