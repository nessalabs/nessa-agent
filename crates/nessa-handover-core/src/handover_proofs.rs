use crate::{Back, Giver, GiverStep, Seat, SeatEvent, SeatStep, Stands, TakenBy, Theirs, Wish};

fn stands() -> Stands {
    match kani::any::<u8>() {
        0 => Stands::Unknown,
        1 => Stands::Packing,
        2 => Stands::Waiting,
        3 => Stands::Accepted,
        4 => Stands::Returned(Back::Packing),
        5 => Stands::Returned(Back::Ready),
        6 => Stands::Returned(Back::Taken),
        7 => Stands::Returned(Back::Expired),
        8 => Stands::Returned(Back::Lost),
        9 => Stands::TakenBack,
        10 => Stands::Gone,
        _ => Stands::Ended,
    }
}

fn wish() -> Wish {
    match kani::any::<u8>() {
        0 => Wish::Nothing,
        1 => Wish::Cancel,
        _ => Wish::TakeBack,
    }
}

fn seat() -> Seat {
    match kani::any::<u8>() {
        0 => Seat::Held,
        1 => Seat::Open,
        2 => Seat::Returning,
        _ => Seat::Shut,
    }
}

fn taken() -> TakenBy {
    match kani::any::<u8>() {
        0 => TakenBy::Nobody,
        1 => TakenBy::ThisComputer,
        _ => TakenBy::Another,
    }
}

fn may_still_be_theirs(stands: Stands) -> bool {
    matches!(
        stands,
        Stands::Unknown
            | Stands::Packing
            | Stands::Waiting
            | Stands::Accepted
            | Stands::Returned(Back::Packing | Back::Ready | Back::Expired)
    )
}

#[kani::proof]
fn proof_handover_007_the_giver() {
    let stands = stands();
    let giver = Giver::restored(wish());
    let theirs = match kani::any::<u8>() {
        0 => Theirs::Unread,
        1 => Theirs::Saved,
        _ => Theirs::Unreadable,
    };
    let step = giver.next(stands, theirs);
    if step == GiverStep::Open {
        assert!(!may_still_be_theirs(stands));
        kani::cover!();
    }
    if step == GiverStep::Send {
        assert!(matches!(stands, Stands::Unknown | Stands::Packing));
        assert!(giver.wish() == Wish::Nothing);
        kani::cover!();
    }
    if step == GiverStep::GiveUpTheirs {
        assert!(giver.wish() == Wish::TakeBack && theirs != Theirs::Saved);
        kani::cover!();
    }
    let insists = giver.wishes(Wish::TakeBack);
    assert!(insists.next(stands, Theirs::Unreadable) != GiverStep::Wait);
}

#[kani::proof]
fn proof_handover_007_the_receiver() {
    let (seat, stands, taken) = (seat(), stands(), taken());
    let step = seat.next(stands, taken);
    let after = match step {
        SeatStep::Open => seat.after(SeatEvent::Opened),
        SeatStep::Shut => seat.after(SeatEvent::IsShut),
        _ => Ok(seat),
    };
    assert!(after.is_ok());
    let after = after.unwrap();
    if step == SeatStep::Open {
        assert!(after.next(stands, taken) == SeatStep::Rest);
    }
    if after.may_run() {
        assert!(!matches!(
            stands,
            Stands::Packing | Stands::Waiting | Stands::TakenBack | Stands::Ended
        ));
        kani::cover!();
    }
    if step == SeatStep::Open && seat == Seat::Held {
        assert!(taken == TakenBy::ThisComputer);
        kani::cover!();
    }
    if step == SeatStep::Erase {
        assert!(seat == Seat::Held);
        kani::cover!();
    }
}
