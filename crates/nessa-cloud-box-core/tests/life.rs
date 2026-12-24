use nessa_cloud_box_core::{Answer, Event, Found, Gone, Life, Phase, Refusal, RefusedFor, Why};

fn after(events: &[Event<&'static str>]) -> Life<&'static str> {
    events.iter().cloned().fold(Life::begun(), |life, event| {
        life.after(event).expect("allowed")
    })
}

#[test]
fn an_unclear_answer_keeps_the_key() {
    let life = after(&[
        Event::Answered(Answer::Unclear),
        Event::Answered(Answer::NotYet),
        Event::Answered(Answer::Good("a")),
        Event::Woke(Found::Machine("a")),
    ]);
    assert_eq!((life.attempt(), life.phase()), (1, &Phase::Ready("a")));
}

#[test]
fn a_machine_that_was_never_good_makes_room_for_a_new_key() {
    let life = after(&[
        Event::Answered(Answer::Several),
        Event::RemovalAnswered(Gone::Deleted),
        Event::RemovalAnswered(Gone::Nothing),
    ]);
    assert_eq!(life.phase(), &Phase::Failed);
    let again = life.after(Event::TriedAgain).unwrap();
    assert_eq!((again.attempt(), again.phase()), (2, &Phase::Asking));
}

#[test]
fn an_extra_machine_does_not_become_the_box() {
    let life = after(&[
        Event::Answered(Answer::Good("a")),
        Event::Woke(Found::Machine("a")),
        Event::Woke(Found::Machine("b")),
    ]);
    assert_eq!(
        life.phase(),
        &Phase::Refused("a", RefusedFor::AnotherMachine)
    );
    let back = life.after(Event::Woke(Found::Machine("a"))).unwrap();
    assert_eq!(back.phase(), &Phase::Ready("a"));
}

#[test]
fn a_machine_seen_again_is_the_box_again_unless_it_is_not_as_agreed() {
    let set_up = true;
    for why in [
        RefusedFor::Gone,
        RefusedFor::AnotherMachine,
        RefusedFor::LostItsLabel,
    ] {
        let life = after(&[
            Event::Answered(Answer::Good("a")),
            Event::Woke(Found::Refused(why)),
        ]);
        let back = life.after(Event::SeenAgain { set_up }).unwrap();
        assert_eq!(back.phase(), &Phase::Ready("a"));
        let back = life.after(Event::SeenAgain { set_up: false }).unwrap();
        assert_eq!(back.phase(), &Phase::SettingUp("a"));
    }
    let refused = after(&[
        Event::Answered(Answer::Good("a")),
        Event::Woke(Found::Refused(RefusedFor::NotAsAgreed)),
    ]);
    let kept = refused.after(Event::SeenAgain { set_up });
    assert_eq!(kept, Err(Refusal::NotNow));
}

#[test]
fn a_person_can_take_over_a_removal_nobody_asked_for() {
    let life = after(&[
        Event::Answered(Answer::RefusedForGood),
        Event::PersonRemoves,
        Event::RemovalAnswered(Gone::Nothing),
    ]);
    assert_eq!(life.phase(), &Phase::Removed);
}

#[test]
fn a_machine_that_lost_its_label_stays_on_the_list() {
    let life = after(&[
        Event::Answered(Answer::Good("a")),
        Event::PersonRemoves,
        Event::RemovalAnswered(Gone::LostItsLabel),
    ]);
    assert_eq!(
        life.phase(),
        &Phase::Removing {
            machine: Some("a"),
            why: Why::PersonAsked
        }
    );
}

#[test]
fn nothing_brings_a_removed_box_back() {
    let life = after(&[Event::PersonRemoves, Event::RemovalAnswered(Gone::Nothing)]);
    for event in [
        Event::Answered(Answer::Good("a")),
        Event::Woke(Found::Machine("a")),
        Event::PersonRemoves,
        Event::RemovalAnswered(Gone::Nothing),
        Event::TriedAgain,
        Event::TakenOff,
    ] {
        assert_eq!(life.after(event), Err(Refusal::NotNow));
    }
}

#[test]
fn a_saved_life_has_a_first_key() {
    assert_eq!(Life::<u8>::restored(0, Phase::Asking), None);
}
