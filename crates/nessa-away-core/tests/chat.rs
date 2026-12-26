use nessa_away_core::{
    ChatCopy, ChatEvent, ChatPlace, ChatStep, CopyStands, NotNow, OnTheBox, Work,
};

fn moved(place: ChatPlace, event: ChatEvent) -> ChatPlace {
    place.after(event).expect("the step is allowed")
}

#[test]
fn spec_chatmove_003_a_chat_goes_there_and_back() {
    let mut here = ChatPlace::at_home();
    assert_eq!(here.next(OnTheBox::NoCopy), ChatStep::Rest);
    assert!(here.may_run_here());
    here = moved(here, ChatEvent::Leaves);
    assert!(!here.may_run_here());
    assert_eq!(here.next(OnTheBox::NoCopy), ChatStep::SendCopy);
    let there = ChatCopy::takes(None, here.trips()).unwrap();
    assert!(!there.may_run());
    assert_eq!(here.next(OnTheBox::Copy(there)), ChatStep::SaveThere);
    here = moved(here, ChatEvent::Arrived);
    assert_eq!(here.next(OnTheBox::Copy(there)), ChatStep::OpenThere);
    let there = there.opens(here.trips()).unwrap();
    assert_eq!(here.next(OnTheBox::Copy(there)), ChatStep::Rest);
    here = moved(here, ChatEvent::TurnsBack);
    assert_eq!(here.next(OnTheBox::Copy(there)), ChatStep::HoldThere);
    assert_eq!(there.holds(here.trips(), true), Err(NotNow));
    let there = there.holds(here.trips(), false).unwrap();
    assert_eq!(here.next(OnTheBox::Copy(there)), ChatStep::SaveHere);
    here = moved(here, ChatEvent::CameHome);
    assert_eq!((here.work(), here.trips()), (Work::Home, 2));
}

#[test]
fn spec_chatmove_003_a_late_order_changes_nothing() {
    let held = ChatCopy::restored(CopyStands::Held, 2).unwrap();
    assert_eq!(ChatCopy::takes(Some(held), 1), Err(NotNow));
    assert_eq!(ChatCopy::takes(Some(held), 2), Err(NotNow));
    assert_eq!(held.opens(1), Err(NotNow));
    assert_eq!(held.holds(2, false), Err(NotNow));
}

#[test]
fn spec_chatmove_003_a_return_called_off_before_the_box_heard_opens_the_chat_again() {
    let there = ChatCopy::takes(None, 1).unwrap();
    let mut here = ChatPlace::restored(Work::There, 1).unwrap();
    here = moved(here, ChatEvent::TurnsBack);
    here = moved(here, ChatEvent::StaysThere);
    assert_eq!(here.next(OnTheBox::Copy(there)), ChatStep::OpenThere);
    assert!(there.opens(here.trips()).unwrap().may_run());
}

#[test]
fn spec_chatmove_002_a_box_that_is_gone_gives_the_chat_back() {
    for work in [Work::Going, Work::There, Work::Returning] {
        let place = ChatPlace::restored(work, 1).unwrap();
        assert_eq!(place.next(OnTheBox::BoxIsGone), ChatStep::GiveUp);
        assert!(moved(place, ChatEvent::GaveUp).may_run_here());
    }
    assert_eq!(ChatPlace::restored(Work::There, 0), None);
}
