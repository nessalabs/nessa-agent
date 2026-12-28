use crate::{
    life::End,
    schedule::{Came, Found, Off, Schedule, MOST_FAILED},
};

fn any_off() -> Off {
    match kani::any::<u8>() % 4 {
        0 => Off::NotAllowed,
        1 => Off::Unfinished,
        2 => Off::Failing,
        _ => Off::DailyLimit,
    }
}

fn any_schedule() -> Schedule {
    match kani::any::<u8>() % 3 {
        0 => Schedule::Idle,
        1 => Schedule::Off(any_off()),
        _ => {
            let failed = kani::any();
            kani::assume(failed < MOST_FAILED);
            Schedule::Armed {
                next: kani::any(),
                failed,
            }
        }
    }
}

fn any_found() -> Found {
    Found {
        refused: kani::any::<bool>().then(any_off),
        is_going: kani::any(),
    }
}

#[kani::proof]
fn proof_workflow_028_only_an_armed_time_that_is_due_starts_and_the_next_is_later() {
    let before = any_schedule();
    let (now, found) = (kani::any(), any_found());
    let (after, came) = before.came(now, found, kani::any());
    kani::cover!(matches!(came, Came::Start { .. }));
    kani::cover!(matches!(came, Came::PassedOver { .. }));
    match came {
        Came::NotDue => assert!(after == before),
        Came::Waits => assert!(after == before && found.is_going),
        Came::Start { due } | Came::PassedOver { due } => {
            assert!(before.next() == Some(due) && due <= now);
            assert!(found.refused.is_none() && after.off().is_none());
            assert!(after.next().is_none_or(|next| next > now));
            assert!(found.is_going == matches!(came, Came::PassedOver { .. }));
        }
        Came::SwitchedOff(off) => {
            assert!(found.refused == Some(off) && after == Schedule::Off(off));
        }
    }
}

#[kani::proof]
fn proof_workflow_028_an_end_never_moves_a_due_time_and_never_arms_one() {
    let before = any_schedule();
    let end = match kani::any::<u8>() % 3 {
        0 => End::Done,
        1 => End::Failed,
        _ => End::Stopped,
    };
    let after = before.ended(end);
    kani::cover!(after.off() == Some(Off::Failing) && before.off().is_none());
    match after.next() {
        Some(next) => assert!(before.next() == Some(next)),
        None => assert!(before == after || (end == End::Failed && after.off().is_some())),
    }
    if let Schedule::Armed { failed, .. } = after {
        assert!(failed < MOST_FAILED);
    }
}
