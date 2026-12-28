use crate::{Answer, Event, Found, Gone, Life, Phase, Refusal, RefusedFor, Why};

fn why() -> Why {
    if kani::any() {
        Why::PersonAsked
    } else {
        Why::NeverGood
    }
}

fn refused_for() -> RefusedFor {
    match kani::any::<u8>() {
        0 => RefusedFor::Gone,
        1 => RefusedFor::AnotherMachine,
        2 => RefusedFor::NotAsAgreed,
        _ => RefusedFor::LostItsLabel,
    }
}

fn life() -> Life<u8> {
    let phase = match kani::any::<u8>() {
        0 => Phase::Asking,
        1 => Phase::SettingUp(kani::any()),
        2 => Phase::Ready(kani::any()),
        3 => Phase::Refused(kani::any(), refused_for()),
        4 => Phase::Removing {
            machine: kani::any(),
            why: why(),
        },
        5 => Phase::Failed,
        _ => Phase::Removed,
    };
    let attempt = kani::any();
    kani::assume(attempt > 0);
    Life::restored(attempt, phase).unwrap()
}

fn event() -> Event<u8> {
    match kani::any::<u8>() {
        0 => Event::Answered(match kani::any::<u8>() {
            0 => Answer::Good(kani::any()),
            1 => Answer::NotYet,
            2 => Answer::Unclear,
            3 => Answer::RefusedForGood,
            _ => Answer::Several,
        }),
        1 => Event::Woke(match kani::any::<u8>() {
            0 => Found::Machine(kani::any()),
            _ => Found::Refused(refused_for()),
        }),
        2 => Event::PersonRemoves,
        3 => Event::RemovalAnswered(match kani::any::<u8>() {
            0 => Gone::Nothing,
            1 => Gone::Deleted,
            2 => Gone::NotYet,
            _ => Gone::LostItsLabel,
        }),
        4 => Event::TriedAgain,
        5 => Event::SeenAgain {
            set_up: kani::any(),
        },
        _ => Event::TakenOff,
    }
}

#[kani::proof]
fn proof_boxmachine_001_a_new_key_is_taken_only_after_the_old_one_is_gone() {
    let (before, event) = (life(), event());
    let after = before.after(event.clone());
    kani::cover!(after == Err(Refusal::NoTriesLeft));
    if let Ok(after) = after {
        let fresh = after.attempt() != before.attempt();
        kani::cover!(fresh);
        kani::cover!(!fresh);
        assert!(!fresh || after.attempt() == before.attempt() + 1);
        assert!(fresh == (event == Event::TriedAgain));
        assert!(!fresh || *before.phase() == Phase::Failed);
    }
}

#[kani::proof]
fn proof_boxmachine_002_only_the_saved_machine_is_the_box_and_only_a_person_gives_it_up() {
    let (before, event) = (life(), event());
    if let Ok(after) = before.after(event.clone()) {
        if let Phase::Ready(machine) = after.phase() {
            kani::cover!(true);
            assert!(before.machine() == Some(machine));
            let seen_again = event == Event::SeenAgain { set_up: true };
            kani::cover!(seen_again);
            assert!(seen_again || event == Event::Woke(Found::Machine(*machine)));
            assert!(
                !seen_again
                    || !matches!(before.phase(), Phase::Refused(_, RefusedFor::NotAsAgreed))
            );
        }
        if let Phase::Removing { why, machine } = after.phase() {
            let begins = !matches!(before.phase(), Phase::Removing { .. });
            kani::cover!(begins && *why == Why::NeverGood);
            kani::cover!(begins && *why == Why::PersonAsked);
            if begins {
                assert!((*why == Why::PersonAsked) == (event == Event::PersonRemoves));
                assert!(*why == Why::PersonAsked || *before.phase() == Phase::Asking);
                assert!(machine.as_ref() == before.machine());
            }
        }
        if matches!(
            before.phase(),
            Phase::SettingUp(_) | Phase::Ready(_) | Phase::Refused(..)
        ) && event != Event::TakenOff
        {
            assert!(before.machine() == after.machine());
        }
    }
}

#[kani::proof]
fn proof_boxmachine_003_a_removal_ends_only_when_nothing_has_the_key() {
    let (before, event) = (life(), event());
    if let Ok(after) = before.after(event.clone()) {
        let ended = matches!(after.phase(), Phase::Removed | Phase::Failed);
        kani::cover!(*after.phase() == Phase::Removed);
        kani::cover!(*after.phase() == Phase::Failed);
        if ended {
            let taken_off = event == Event::TakenOff && *after.phase() == Phase::Removed;
            kani::cover!(taken_off);
            kani::cover!(!taken_off);
            assert!(taken_off || event == Event::RemovalAnswered(Gone::Nothing));
            assert!(taken_off || matches!(before.phase(), Phase::Removing { .. }));
        }
        if matches!(before.phase(), Phase::Removing { .. }) && !ended {
            let asked_too = event == Event::PersonRemoves;
            kani::cover!(asked_too);
            kani::cover!(!asked_too);
            assert!(asked_too || after == before);
            assert!(after.machine() == before.machine());
        }
        assert!(*before.phase() != Phase::Removed);
    }
}
