use crate::{ChatCopy, ChatEvent, ChatPlace, ChatStep, CopyStands, OnTheBox, Work};

fn place() -> ChatPlace {
    let work = match kani::any::<u8>() {
        0 => Work::Home,
        1 => Work::Going,
        2 => Work::There,
        _ => Work::Returning,
    };
    let restored = ChatPlace::restored(work, kani::any());
    kani::assume(restored.is_some());
    restored.unwrap()
}

fn copy() -> ChatCopy {
    let stands = if kani::any() {
        CopyStands::Open
    } else {
        CopyStands::Held
    };
    let restored = ChatCopy::restored(stands, kani::any());
    kani::assume(restored.is_some());
    restored.unwrap()
}

fn event() -> ChatEvent {
    match kani::any::<u8>() {
        0 => ChatEvent::Leaves,
        1 => ChatEvent::StaysHere,
        2 => ChatEvent::Arrived,
        3 => ChatEvent::TurnsBack,
        4 => ChatEvent::StaysThere,
        5 => ChatEvent::CameHome,
        _ => ChatEvent::GaveUp,
    }
}

fn agree(place: ChatPlace, copy: ChatCopy) -> bool {
    let trip = place.trips();
    let open = copy.may_run();
    match place.work() {
        Work::Home => !open && copy.trip() <= trip,
        Work::Going => !open && copy.trip() <= trip,
        Work::There => copy.trip() <= trip,
        Work::Returning => copy.trip() < trip || (!open && copy.trip() == trip),
    }
}

#[kani::proof]
fn proof_chatmove_004() {
    let place = place();
    let copy = copy();
    kani::assume(agree(place, copy));
    let turn: bool = kani::any();
    kani::assume(!turn || copy.may_run());

    let step = place.next(OnTheBox::Copy(copy));
    let (after, then) = match step {
        ChatStep::Rest => {
            assert!(place.may_run_here() != copy.may_run());
            kani::cover!();
            (place, copy)
        }
        ChatStep::SendCopy => {
            let taken = ChatCopy::takes(Some(copy), place.trips());
            assert!(place.work() == Work::Going && taken.is_ok());
            kani::cover!();
            (place, taken.unwrap())
        }
        ChatStep::SaveThere => {
            assert!(!copy.may_run() && copy.trip() == place.trips());
            kani::cover!();
            (place.after(ChatEvent::Arrived).unwrap(), copy)
        }
        ChatStep::OpenThere => {
            let opened = copy.opens(place.trips());
            assert!(place.work() == Work::There && opened.is_ok());
            kani::cover!();
            (place, opened.unwrap())
        }
        ChatStep::HoldThere => {
            let held = copy.holds(place.trips(), turn);
            assert!(place.work() == Work::Returning && held.is_ok() != turn);
            kani::cover!(turn);
            kani::cover!(!turn);
            (place, held.unwrap_or(copy))
        }
        ChatStep::SaveHere => {
            assert!(!copy.may_run() && !turn && copy.trip() == place.trips());
            kani::cover!();
            (place.after(ChatEvent::CameHome).unwrap(), copy)
        }
        ChatStep::GiveUp => unreachable!(),
    };
    assert!(agree(after, then));
    assert!(!(after.may_run_here() && then.may_run()));

    for there in [OnTheBox::BoxIsGone, OnTheBox::NoCopy] {
        let step = place.next(there);
        assert!((step == ChatStep::Rest) == place.may_run_here());
        assert!(step != ChatStep::SaveThere && step != ChatStep::SaveHere);
        if step == ChatStep::GiveUp {
            assert!(place.after(ChatEvent::GaveUp).unwrap().may_run_here());
            kani::cover!();
        }
    }

    let event = event();
    if let Ok(moved) = place.after(event) {
        assert!(ChatPlace::restored(moved.work(), moved.trips()) == Some(moved));
        assert!(moved.trips() >= place.trips());
        let begins = matches!(event, ChatEvent::Leaves | ChatEvent::TurnsBack);
        assert!((moved.trips() > place.trips()) == begins);
        assert!(moved.work() != place.work());
        kani::cover!();
    }

    let late: u32 = kani::any();
    kani::assume(late <= copy.trip());
    assert!(ChatCopy::takes(Some(copy), late).is_err());
    assert!(copy.holds(late, turn).is_err());
    if late < copy.trip() {
        assert!(copy.opens(late).is_err());
        kani::cover!();
    }
}
