use nessa_copies_core::standing::{LastStart, Phase, Standing, StandingStep, REQUEST_REMEMBERED};

const OLD: u64 = REQUEST_REMEMBERED.as_millis() as u64;

fn on(run: u64) -> Standing {
    Standing::OFF.turned_on(0).unwrap().started(run)
}

#[test]
fn a_start_is_repeated_until_its_run_is_known() {
    let starting = Standing::OFF.turned_on(10).unwrap();
    assert_eq!(starting.next(true, 10), StandingStep::Start);
    assert_eq!(starting.next(true, 10 + OLD - 1), StandingStep::Start);
    assert_eq!(
        starting.started(4).next(true, 10),
        StandingStep::Follow { run: 4 }
    );
}

#[test]
fn a_start_the_cloud_may_have_forgotten_is_learned_from_the_shelf() {
    let starting = Standing::OFF.turned_on(10).unwrap();
    assert_eq!(starting.next(true, 10 + OLD), StandingStep::LearnFromShelf);
    assert_eq!(starting.next(true, 9), StandingStep::LearnFromShelf);
    assert_eq!(starting.learned(Some(2)), on(2));
    assert_eq!(starting.learned(None), Standing::OFF);
}

#[test]
fn turning_off_while_starting_learns_the_run_before_stopping() {
    let stopping = Standing::OFF.turned_on(0).unwrap().turned_off().unwrap();
    assert_eq!(stopping.next(true, 1), StandingStep::Start);
    let known = stopping.started(3);
    assert_eq!(known.phase, Phase::Stopping);
    assert_eq!(known.next(true, 1), StandingStep::Stop);
    assert_eq!(known.stopped(), Standing::OFF);
    assert_eq!(stopping.learned(None), Standing::OFF);
}

#[test]
fn another_accounts_copies_become_a_stop_that_waits_for_it() {
    let standing = on(1);
    assert_eq!(standing.next(false, 0), StandingStep::BecomeOwed);
    let owed = standing.turned_off().unwrap();
    assert_eq!(owed.next(false, 0), StandingStep::Rest);
    assert_eq!(owed.next(true, 0), StandingStep::Stop);
}

#[test]
fn a_refused_run_stops_here_only_when_the_shelf_is_closed() {
    assert_eq!(on(1).refused(None, 5), Standing::OFF);
    assert_eq!(on(1).refused(Some(1), 5), on(1));
    assert_eq!(
        on(1).refused(Some(2), 5).start,
        LastStart::Unanswered { asked_at_ms: 5 }
    );
}

#[test]
fn nothing_is_turned_on_or_off_twice() {
    assert_eq!(on(1).turned_on(9), None);
    assert_eq!(Standing::OFF.turned_off(), None);
    assert_eq!(on(1).turned_off().unwrap().turned_off(), None);
    assert_eq!(on(1).turned_off().unwrap().turned_on(9), None);
}
