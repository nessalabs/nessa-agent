use nessa_away_core::{has_room, Away, Event, Machine, NotNow, Quiet, Seen, Stands, Step, Work};

const TURN: Seen = Seen {
    turn: true,
    done: false,
    quiet: Quiet::Fresh,
    waits: false,
    machine: Stands::MayRun,
};
const CLOSED: Seen = Seen {
    turn: false,
    done: true,
    ..TURN
};

fn moved(away: Away, event: Event) -> Away {
    away.after(event).expect("the step is allowed")
}

#[test]
fn a_thread_goes_there_and_back_and_leaves_no_machine() {
    let mut away = Away::on_a_machine_of_its_own();
    assert_eq!(away.next(TURN), Step::SendFiles);
    away = moved(away, Event::Leaves);
    assert_eq!((away.next(TURN), away.trips()), (Step::SendFiles, 1));
    away = moved(away, Event::Arrived);
    assert_eq!(away.next(TURN), Step::RunTurn);
    assert_eq!(away.next(CLOSED), Step::BringFiles);
    away = moved(away, Event::TurnsBack);
    assert_eq!((away.next(CLOSED), away.trips()), (Step::BringFiles, 2));
    away = moved(away, Event::StaysThere);
    assert_eq!(away.next(CLOSED), Step::BringFiles);
    away = moved(away, Event::TurnsBack);
    assert_eq!(away.trips(), 3);
    away = moved(away, Event::CameHome);
    assert_eq!(away.next(CLOSED), Step::DeleteMachine);
    let gone = Seen {
        machine: Stands::Gone,
        ..CLOSED
    };
    assert_eq!(away.next(gone), Step::LetGo);
    away = moved(away, Event::LetGo);
    assert_eq!(away.machine(), Machine::NotHeld);
    assert_eq!(away.next(gone), Step::Rest);
    assert_eq!(away.next(Seen { turn: true, ..gone }), Step::TakeMachine);
}

#[test]
fn a_quiet_machine_rests_and_a_forgotten_one_goes() {
    let away = Away::on_a_machine_of_its_own();
    let quiet = |quiet, machine| Seen {
        turn: false,
        quiet,
        machine,
        ..TURN
    };
    assert_eq!(away.next(quiet(Quiet::Fresh, Stands::MayRun)), Step::Rest);
    assert_eq!(
        away.next(quiet(Quiet::Idle, Stands::MayRun)),
        Step::StopMachine
    );
    assert_eq!(away.next(quiet(Quiet::Idle, Stands::Rests)), Step::Rest);
    assert_eq!(
        away.next(quiet(Quiet::Forgotten, Stands::Rests)),
        Step::DeleteMachine
    );
}

#[test]
fn a_machine_rests_between_tries_that_fail() {
    let waits = |machine| Seen {
        waits: true,
        machine,
        ..CLOSED
    };
    let there = moved(
        moved(Away::on_a_machine_of_its_own(), Event::Leaves),
        Event::Arrived,
    );
    let returning = moved(there, Event::TurnsBack);
    for away in [Away::on_a_machine_of_its_own(), there, returning] {
        assert_eq!(away.next(waits(Stands::MayRun)), Step::StopMachine);
        assert_eq!(away.next(waits(Stands::Rests)), Step::Rest);
    }
    let a_new_turn = Seen {
        turn: true,
        ..waits(Stands::Rests)
    };
    assert_eq!(there.next(a_new_turn), Step::RunTurn);
    let theirs = moved(Away::on_their_machine(), Event::Leaves);
    assert_eq!(theirs.next(waits(Stands::MayRun)), Step::Rest);
}

#[test]
fn a_machine_a_person_made_is_left_alone() {
    let away = Away::on_their_machine();
    assert_eq!(away.next(CLOSED), Step::Rest);
    assert_eq!(away.after(Event::LetGo), Err(NotNow));
    let gone = Seen {
        machine: Stands::Gone,
        ..TURN
    };
    assert_eq!(away.next(gone), Step::MachineIsGone);
    let there = moved(moved(away, Event::Leaves), Event::Arrived);
    assert_eq!(there.next(gone), Step::GiveUpFiles);
    assert_eq!(moved(there, Event::GaveUp).work(), Work::Home);
}

#[test]
fn a_record_that_cannot_be_is_refused() {
    assert_eq!(Away::restored(Work::There, Machine::NotHeld, 1), None);
    assert_eq!(Away::restored(Work::Going, Machine::Held, 0), None);
    assert!(has_room(3, 4) && !has_room(4, 4) && !has_room(0, 0));
}
