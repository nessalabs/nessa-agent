use crate::{Applied, Call, End, Heard, Next, Patience, LONGEST_WAIT_MS, SHORTEST_WAIT_MS};

fn any_heard() -> Heard {
    match kani::any::<u8>() {
        0 => Heard::NeverLeft,
        1 => Heard::NoAnswer,
        2 => Heard::Unavailable,
        3 => Heard::ClockOff,
        4 => Heard::SlowDown {
            after_ms: kani::any(),
        },
        _ => Heard::Refused,
    }
}

fn any_patience() -> Patience {
    let patience = Patience::new(kani::any(), kani::any());
    kani::assume(patience.is_some());
    patience.unwrap()
}

#[kani::proof]
fn proof_cloudcall_002_a_call_ends_after_its_tries() {
    let patience = any_patience();
    let before = Call::any(patience);
    let (after, next) = before.after(any_heard(), kani::any(), kani::any(), patience);
    assert!(after.tries() == before.tries() + 1);
    assert!(after.tries() <= patience.tries() + 1);
    if after.tries() == patience.tries() + 1 {
        assert!(matches!(next, Next::Stop(_)));
    }
    kani::cover!(matches!(next, Next::Wait { .. }));
    kani::cover!(next == Next::SetTheClock);
    kani::cover!(matches!(next, Next::Stop(_)));
}

#[kani::proof]
fn proof_cloudcall_002_every_wait_fits_and_is_bounded() {
    let patience = any_patience();
    let elapsed_ms: u64 = kani::any();
    let heard = any_heard();
    let (_, next) = Call::any(patience).after(heard, elapsed_ms, kani::any(), patience);
    if let Next::Wait { ms } = next {
        assert!(elapsed_ms <= patience.within_ms() && ms <= patience.within_ms() - elapsed_ms);
        match heard {
            Heard::SlowDown { after_ms } => assert!(ms == after_ms),
            _ => assert!((SHORTEST_WAIT_MS..=LONGEST_WAIT_MS).contains(&ms)),
        }
        kani::cover!(matches!(heard, Heard::SlowDown { .. }));
        kani::cover!(heard == Heard::NoAnswer);
    }
}

#[kani::proof]
fn proof_cloudcall_003_the_clock_is_set_once() {
    let patience = any_patience();
    let (first, next) =
        Call::any(patience).after(Heard::ClockOff, kani::any(), kani::any(), patience);
    if next == Next::SetTheClock {
        let (second, _) = first.after(any_heard(), kani::any(), kani::any(), patience);
        let (_, again) = second.after(Heard::ClockOff, kani::any(), kani::any(), patience);
        let (_, at_once) = first.after(Heard::ClockOff, kani::any(), kani::any(), patience);
        assert!(again == Next::Stop(End::ClockOff));
        assert!(at_once == Next::Stop(End::ClockOff));
    }
    kani::cover!(next == Next::SetTheClock);
    kani::cover!(next == Next::Stop(End::ClockOff));
}

#[kani::proof]
fn proof_cloudcall_004_a_lost_answer_is_never_forgotten() {
    let patience = any_patience();
    let before = Call::any(patience);
    let heard = any_heard();
    let (after, _) = before.after(heard, kani::any(), kani::any(), patience);
    let is_lost = matches!(heard, Heard::NoAnswer | Heard::Unavailable);
    assert!(
        (after.applied() == Applied::Unknown) == (is_lost || before.applied() == Applied::Unknown)
    );
    kani::cover!(after.applied() == Applied::No);
    kani::cover!(after.applied() == Applied::Unknown && !is_lost);
}

#[kani::proof]
fn proof_cloudcall_004_an_end_says_what_was_heard() {
    let patience = any_patience();
    let heard = any_heard();
    let (_, next) = Call::any(patience).after(heard, kani::any(), kani::any(), patience);
    if let Next::Stop(end) = next {
        assert!(match (heard, end) {
            (Heard::NeverLeft, End::NotReached)
            | (Heard::NoAnswer, End::NoAnswer)
            | (Heard::Unavailable, End::Unavailable)
            | (Heard::ClockOff, End::ClockOff)
            | (Heard::Refused, End::Refused) => true,
            (Heard::SlowDown { after_ms }, End::SlowDown { after_ms: said }) => after_ms == said,
            _ => false,
        });
    }
    kani::cover!(matches!(next, Next::Stop(End::SlowDown { .. })));
    kani::cover!(matches!(next, Next::Stop(End::NotReached)));
}
