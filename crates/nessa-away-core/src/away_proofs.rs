use crate::{has_room, Away, Event, Machine, Quiet, Seen, Site, SiteEvent, Stands, Step, Work};

fn away() -> Away {
    let work = match kani::any::<u8>() {
        0 => Work::Home,
        1 => Work::Going,
        2 => Work::There,
        _ => Work::Returning,
    };
    let machine = match kani::any::<u8>() {
        0 => Machine::NotHeld,
        1 => Machine::Held,
        _ => Machine::Theirs,
    };
    let restored = Away::restored(work, machine, kani::any());
    kani::assume(restored.is_some());
    restored.unwrap()
}

fn seen() -> Seen {
    Seen {
        turn: kani::any(),
        done: kani::any(),
        waits: kani::any(),
        quiet: match kani::any::<u8>() {
            0 => Quiet::Fresh,
            1 => Quiet::Idle,
            _ => Quiet::Forgotten,
        },
        machine: match kani::any::<u8>() {
            0 => Stands::MayRun,
            1 => Stands::Rests,
            _ => Stands::Gone,
        },
    }
}

fn event() -> Event {
    match kani::any::<u8>() {
        0 => Event::TookMachine,
        1 => Event::Leaves,
        2 => Event::Arrived,
        3 => Event::TurnsBack,
        4 => Event::CameHome,
        5 => Event::StaysThere,
        6 => Event::GaveUp,
        _ => Event::LetGo,
    }
}

#[kani::proof]
fn proof_away_006() {
    let away = away();
    let seen = seen();
    let step = away.next(seen);
    let home = away.work() == Work::Home;
    let own = away.machine() == Machine::Held;

    if step == Step::DeleteMachine {
        assert!(home && own && !seen.turn && !seen.waits);
        assert!(seen.done || seen.quiet == Quiet::Forgotten);
        assert!(seen.machine != Stands::Gone);
        kani::cover!();
    }
    if step == Step::StopMachine {
        assert!(own && !seen.turn);
        assert!(seen.waits || (home && !seen.done));
        assert!(seen.machine == Stands::MayRun);
        kani::cover!();
    }
    if step == Step::RunTurn {
        assert!(away.work() == Work::There && seen.turn && seen.machine != Stands::Gone);
        kani::cover!();
    }
    if step == Step::GiveUpFiles {
        assert!(!home && seen.machine == Stands::Gone);
        kani::cover!();
    }
    if step == Step::TakeMachine {
        assert!(seen.turn && away.machine() == Machine::NotHeld);
        kani::cover!();
    }
    if step == Step::LetGo {
        assert!(home && own && seen.machine == Stands::Gone);
        kani::cover!();
    }
    if step == Step::MachineIsGone {
        assert!(seen.turn && away.machine() == Machine::Theirs && seen.machine == Stands::Gone);
        kani::cover!();
    }
    if step == Step::SendFiles && home {
        assert!(seen.turn);
        kani::cover!();
    }
    if away.machine() == Machine::Theirs {
        assert!(!matches!(
            step,
            Step::TakeMachine | Step::StopMachine | Step::DeleteMachine | Step::LetGo
        ));
    }
    if !seen.turn && !home && !seen.waits {
        assert!(matches!(
            step,
            Step::SendFiles | Step::BringFiles | Step::GiveUpFiles
        ));
        kani::cover!();
    }
    if step == Step::Rest {
        assert!(!seen.turn && (home || seen.waits));
        kani::cover!();
    }

    let event = event();
    if let Ok(after) = away.after(event) {
        assert!(Away::restored(after.work(), after.machine(), after.trips()) == Some(after));
        assert!(after.trips() >= away.trips());
        assert!((away.machine() == Machine::Theirs) == (after.machine() == Machine::Theirs));
        if after.machine() == Machine::NotHeld && away.machine() != Machine::NotHeld {
            assert!(event == Event::LetGo && home);
            kani::cover!();
        }
        if matches!(event, Event::Leaves | Event::TurnsBack) {
            assert!(after.trips() == away.trips() + 1);
            kani::cover!();
        }
        kani::cover!(after.work() == Work::Home && !home);
    }

    let (held, most): (usize, usize) = (kani::any(), kani::any());
    if has_room(held, most) {
        assert!(held + 1 <= most);
        kani::cover!();
    }
}

#[kani::proof]
fn proof_away_016() {
    let site = match kani::any::<u8>() {
        0 => Site::Making,
        1 => Site::Ready,
        2 => Site::Leaving,
        _ => Site::Gone,
    };
    let event = match kani::any::<u8>() {
        0 => SiteEvent::Made,
        1 => SiteEvent::TakenBack,
        _ => SiteEvent::Cleared,
    };
    if let Ok(after) = site.after(event) {
        assert!(after != site);
        assert!(site.is_kept() || !after.is_kept());
        assert!(after != Site::Gone || site == Site::Leaving);
        assert!(after != Site::Ready || site == Site::Making);
        kani::cover!(after == Site::Gone);
        kani::cover!(after == Site::Ready);
    }
}
