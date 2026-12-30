use super::*;
use std::collections::{HashSet, VecDeque};

const STEP: u64 = 5 * 60 * 1_000;
const LENGTH: u64 = 2 * STEP;
const LAST: u64 = 7 * STEP;
const CONTROLS: [Control; 7] = Control::ALL;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct World {
    now: u64,
    timer: Timer,
    whole: u64,
    stopped: u64,
    rings: u8,
    closed_at: Option<u64>,
    message_since: bool,
}

fn started() -> World {
    World {
        now: 0,
        timer: Timer::start(Length::new(LENGTH).unwrap(), 0),
        whole: LENGTH,
        stopped: 0,
        rings: 0,
        closed_at: None,
        message_since: false,
    }
}

fn holds(world: &World) {
    match world.timer.standing() {
        Standing::Running { ends_at } => {
            assert_eq!(
                ends_at,
                world.whole + world.stopped,
                "whole length: {world:?}"
            );
            assert_eq!(world.timer.alarm(), Some(ends_at));
            assert_eq!(world.rings, 0);
        }
        Standing::Paused { left } | Standing::Cancelled { left, .. } => {
            assert!(left > 0 && left <= LENGTH, "keeps its time: {world:?}");
            assert_eq!(world.timer.alarm(), None);
            assert_eq!(world.rings, 0);
        }
        Standing::Finished { due, rang_at } => {
            assert!(rang_at >= due, "never early: {world:?}");
            assert_eq!(due, world.whole + world.stopped, "whole length: {world:?}");
            assert_eq!(world.timer.alarm(), None);
            assert_eq!(world.rings, 1, "rings once: {world:?}");
        }
    }
    let read = Timer::read(
        world.timer.length(),
        world.timer.revision(),
        world.timer.standing(),
        world.timer.is_closed(),
    );
    assert_eq!(read, Some(world.timer), "what is saved can be read");
}

fn next(world: World) -> Vec<World> {
    let mut all = Vec::new();
    if world.now < LAST {
        let stands_still = matches!(
            world.timer.standing(),
            Standing::Paused { .. } | Standing::Cancelled { .. }
        );
        all.push(World {
            now: world.now + STEP,
            stopped: world.stopped + if stands_still { STEP } else { 0 },
            ..world
        });
    }
    all.push(World {
        timer: world.timer.close(),
        message_since: true,
        ..world
    });
    if let Some((timer, rung)) = world.timer.came_due(world.now) {
        assert_eq!(rung.at, world.now);
        all.push(World {
            timer,
            message_since: false,
            rings: world.rings + 1,
            ..world
        });
    }
    if world.timer.revision() >= 6 {
        return all;
    }
    for control in CONTROLS {
        let old = world.timer.revision() - 1;
        assert_eq!(
            world.timer.pressed(control, old, world.now),
            Err(Changed {
                revision: world.timer.revision()
            }),
            "only what the person saw"
        );
        let Ok(timer) = world
            .timer
            .pressed(control, world.timer.revision(), world.now)
        else {
            continue;
        };
        assert_eq!(timer.revision(), world.timer.revision() + 1);
        if control == Control::Undo {
            let closed = world.closed_at.unwrap();
            assert!(!world.message_since, "undo after a message: {world:?}");
            assert!(
                world.now - closed <= UNDO_WINDOW_MS,
                "undo too late: {world:?}"
            );
        }
        if control == Control::More || control == Control::Restart {
            let runs = if control == Control::More {
                assert!(!world.message_since, "more after a message: {world:?}");
                MORE_MS
            } else {
                LENGTH
            };
            all.push(World {
                timer,
                whole: world.now + runs,
                stopped: 0,
                rings: 0,
                closed_at: None,
                message_since: false,
                ..world
            });
            continue;
        }
        let cancels = control == Control::Cancel;
        let done = control == Control::Done;
        all.push(World {
            timer,
            closed_at: cancels.then_some(world.now).or(world.closed_at),
            message_since: done || (world.message_since && !cancels),
            ..world
        });
    }
    all
}

#[test]
fn spec_chatview_005_every_reachable_timer_keeps_the_rules_of_the_model() {
    let mut seen = HashSet::from([started()]);
    let mut left = VecDeque::from([started()]);
    let mut undone = false;
    let mut late = false;
    while let Some(world) = left.pop_front() {
        holds(&world);
        undone |=
            matches!(world.timer.standing(), Standing::Running { .. }) && world.closed_at.is_some();
        late |=
            matches!(world.timer.standing(), Standing::Finished { due, rang_at } if rang_at > due);
        for world in next(world) {
            if seen.insert(world) {
                left.push_back(world);
            }
        }
    }
    assert!(undone, "an undone timer is reached");
    assert!(late, "a late ring is reached");
    assert!(seen.len() > 500, "{} worlds", seen.len());
}

#[test]
fn spec_chatview_006_a_press_at_the_end_is_refused_and_the_timer_rings() {
    let timer = started().timer;
    assert_eq!(timer.came_due(LENGTH - 1), None);
    for control in CONTROLS {
        assert_eq!(
            timer.pressed(control, 1, LENGTH),
            Err(Changed { revision: 1 })
        );
    }
    let (finished, rung) = timer.came_due(LENGTH + 7).unwrap();
    assert_eq!(
        rung,
        Rung {
            due: LENGTH,
            at: LENGTH + 7
        }
    );
    assert_eq!(finished.came_due(LENGTH + 8), None);
    assert_eq!(finished.ring_until(), Some(LENGTH + RING_UP_MS));
    assert_eq!(finished.close().ring_until(), None);
    assert_eq!(timer.close(), timer);
}

#[test]
fn spec_chatview_006_undo_ends_with_its_window() {
    let cancelled = started().timer.pressed(Control::Cancel, 1, 1_000).unwrap();
    let last = 1_000 + UNDO_WINDOW_MS;
    assert_eq!(cancelled.undo_until(), Some(last));
    assert!(cancelled.pressed(Control::Undo, 2, last).is_ok());
    assert!(cancelled.pressed(Control::Undo, 2, last + 1).is_err());
    let went_on = cancelled.close();
    assert_eq!(went_on.undo_until(), None);
    assert!(went_on.pressed(Control::Undo, 2, 1_001).is_err());
}

#[test]
fn spec_chatview_006_a_message_puts_away_only_what_stood_when_it_was_sent() {
    let cancelled = started().timer.pressed(Control::Cancel, 1, 1_000).unwrap();
    assert_eq!(cancelled.chat_went_on(999), cancelled);
    let put_away = cancelled.chat_went_on(1_000);
    assert_eq!(put_away.standing(), cancelled.standing());
    assert_eq!(put_away.undo_until(), None);
    let (rang, _) = started().timer.came_due(LENGTH + 7).unwrap();
    assert_eq!(rang.chat_went_on(LENGTH + 6), rang);
    assert_eq!(rang.chat_went_on(LENGTH + 7).ring_until(), None);
}

#[test]
fn spec_chatview_006_putting_a_timer_away_is_a_change_a_late_press_is_told_of() {
    let (rang, _) = started().timer.came_due(LENGTH).unwrap();
    let put_away = rang.chat_went_on(LENGTH);
    assert_eq!(put_away.revision(), rang.revision() + 1);
    let late = put_away.pressed(Control::Done, rang.revision(), LENGTH);
    assert_eq!(late.unwrap_err().revision, put_away.revision());
    assert_eq!(put_away.chat_went_on(LENGTH + 1), put_away);
    let restarted = put_away.pressed(Control::Restart, put_away.revision(), LENGTH);
    assert!(restarted.is_ok());
}

#[test]
fn spec_chatview_006_more_and_done_end_with_the_ring() {
    let (rang, _) = started().timer.came_due(LENGTH).unwrap();
    let last = LENGTH + RING_UP_MS;
    assert_eq!(rang.ring_until(), Some(last));
    for control in [Control::More, Control::Done] {
        assert!(rang.pressed(control, 2, last).is_ok());
        assert!(rang.pressed(control, 2, last + 1).is_err());
    }
    assert!(rang.pressed(Control::Restart, 2, last + 1).is_ok());
}

#[test]
fn a_clock_set_back_never_gives_more_than_the_whole_length() {
    let timer = Timer::start(Length::new(LENGTH).unwrap(), LAST);
    let paused = timer.pressed(Control::Pause, 1, 0).unwrap();
    assert_eq!(paused.standing(), Standing::Paused { left: LENGTH });
}

#[test]
fn a_saved_timer_that_breaks_its_rules_is_not_read() {
    let length = Length::new(LENGTH).unwrap();
    for standing in [
        Standing::Paused { left: 0 },
        Standing::Paused { left: LENGTH + 1 },
        Standing::Cancelled { left: 0, at: 0 },
        Standing::Finished { due: 2, rang_at: 1 },
    ] {
        assert_eq!(Timer::read(length, 1, standing, false), None);
    }
    let paused = Standing::Paused { left: 1 };
    assert_eq!(Timer::read(length, 0, paused, false), None);
    assert_eq!(Length::new(999), None);
    assert_eq!(Length::new(Length::MOST_MS + 1), None);
}

#[test]
fn spec_chatview_006_done_takes_the_ring_down_and_more_starts_a_new_run() {
    let (finished, _) = started().timer.came_due(LENGTH).unwrap();
    let seen = finished.revision();
    let done = finished.pressed(Control::Done, seen, LENGTH).unwrap();
    assert_eq!(done.ring_until(), None);
    assert_eq!(done.standing(), finished.standing());
    assert!(done.pressed(Control::Done, seen + 1, LENGTH).is_err());
    assert!(done.pressed(Control::More, seen + 1, LENGTH).is_err());

    let more = finished.pressed(Control::More, seen, LENGTH + 9).unwrap();
    assert_eq!(more.revision(), seen + 1);
    assert_eq!(more.length(), finished.length());
    let again = done.pressed(Control::Restart, seen + 1, LENGTH).unwrap();
    assert_eq!(again.alarm(), Some(2 * LENGTH));
    assert_eq!(more.alarm(), Some(LENGTH + 9 + MORE_MS));
    let (again, rung) = more.came_due(LENGTH + 9 + MORE_MS).unwrap();
    assert_eq!(rung.due, LENGTH + 9 + MORE_MS);
    assert!(again.ring_until().is_some());
}
