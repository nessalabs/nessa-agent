use nessa_reminders_core::{decide, Ask, Before, Full, Outcome, Reminder, MAX_REMINDERS};

fn before(kept: usize, set_at: Option<u64>) -> Before {
    Before {
        revision: 7,
        kept,
        reminder: set_at.map(|set_at| Reminder {
            until_ms: Some(100),
            set_at,
        }),
    }
}

fn set(until_ms: Option<u64>) -> Ask {
    Ask::Set { until_ms }
}

fn kept(until_ms: Option<u64>) -> Result<Outcome, Full> {
    Ok(Outcome::Kept(Reminder {
        until_ms,
        set_at: 8,
    }))
}

#[test]
fn spec_reminders_002_every_ask_does_what_it_says() {
    for there in [before(0, None), before(1, Some(7))] {
        for until in [None, Some(0), Some(100), Some(200)] {
            assert_eq!(decide(there, set(until)), kept(until));
        }
    }
    assert_eq!(decide(before(1, Some(7)), Ask::Clear), Ok(Outcome::Gone));
    assert_eq!(decide(before(0, None), Ask::Clear), Ok(Outcome::Same));
}

#[test]
fn spec_reminders_002_one_more_than_the_most_is_refused() {
    let last = before(MAX_REMINDERS - 1, None);
    assert_eq!(decide(last, set(None)), kept(None));
    assert_eq!(decide(before(MAX_REMINDERS, None), set(None)), Err(Full));
    let again = before(MAX_REMINDERS, Some(3));
    assert_eq!(decide(again, set(None)), kept(None));
}

#[test]
fn spec_reminders_003_a_message_clears_only_what_was_there() {
    let answered = |came_at| Ask::Answered { came_at };
    let there = before(1, Some(5));
    assert_eq!(decide(there, answered(5)), Ok(Outcome::Gone));
    assert_eq!(decide(there, answered(7)), Ok(Outcome::Gone));
    assert_eq!(decide(there, answered(4)), Ok(Outcome::Same));
    assert_eq!(decide(before(0, None), answered(7)), Ok(Outcome::Same));
}
