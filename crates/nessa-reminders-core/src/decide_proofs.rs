use crate::decide::{decide, Ask, Before, Full, Outcome, Reminder, MAX_REMINDERS};

fn any_before() -> Before {
    let revision: u64 = kani::any();
    kani::assume(revision < u64::MAX);
    let reminder = if kani::any() {
        let set_at: u64 = kani::any();
        kani::assume(set_at <= revision);
        Some(Reminder {
            until_ms: kani::any(),
            set_at,
        })
    } else {
        None
    };
    let kept: usize = kani::any();
    kani::assume(kept <= MAX_REMINDERS && (reminder.is_none() || kept > 0));
    Before {
        revision,
        kept,
        reminder,
    }
}

#[kani::proof]
fn proof_reminders_002_a_set_is_kept_and_never_goes_over_the_most() {
    let before = any_before();
    let until_ms: Option<u64> = kani::any();
    match decide(before, Ask::Set { until_ms }) {
        Ok(Outcome::Kept(now)) => {
            assert!(now.until_ms == until_ms && now.set_at > before.revision);
            assert!(before.reminder.is_some() || before.kept < MAX_REMINDERS);
            kani::cover!(before.kept == MAX_REMINDERS);
            kani::cover!(before.reminder.is_none());
        }
        Ok(_) => panic!("a set is kept or refused"),
        Err(Full) => {
            assert!(before.reminder.is_none() && before.kept == MAX_REMINDERS);
            kani::cover!(true);
        }
    }
    let cleared = decide(before, Ask::Clear);
    let expected = match before.reminder {
        Some(_) => Outcome::Gone,
        None => Outcome::Same,
    };
    assert!(cleared == Ok(expected));
}

#[kani::proof]
fn proof_reminders_003_a_message_never_clears_one_set_after_it_came() {
    let before = any_before();
    let came_at: u64 = kani::any();
    match decide(before, Ask::Answered { came_at }) {
        Ok(Outcome::Gone) => {
            assert!(before.reminder.is_some_and(|there| there.set_at <= came_at));
            kani::cover!(true);
        }
        Ok(Outcome::Same) => {
            assert!(before.reminder.is_none_or(|there| there.set_at > came_at));
            kani::cover!(before.reminder.is_some());
            kani::cover!(before.reminder.is_none());
        }
        Ok(Outcome::Kept(_)) | Err(Full) => panic!("a message sets nothing and is never refused"),
    }
}
