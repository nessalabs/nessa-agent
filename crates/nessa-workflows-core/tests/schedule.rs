use std::collections::{HashSet, VecDeque};

use nessa_workflows_core::{
    life::End,
    schedule::{Came, Found, Off, Schedule, MOST_FAILED},
};

const LAST: u64 = 6;
const EVERY: u64 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    now: u64,
    kept: Schedule,
    every: bool,
    going: bool,
    started: Vec<u64>,
    failed: u8,
}

fn after(every: bool, now: u64) -> Option<u64> {
    every.then(|| (now / EVERY + 1) * EVERY)
}

fn next(world: &World) -> Vec<World> {
    let mut seen = Vec::new();
    if world.now < LAST {
        seen.push(World {
            now: world.now + 1,
            ..world.clone()
        });
    }
    for (every, time) in [
        (true, after(true, world.now)),
        (false, Some(world.now + 1)),
        (false, None),
    ] {
        for same in [true, false] {
            if same && every != world.every {
                continue;
            }
            let kept = world.kept.saved(same, time);
            if same && world.kept.off().is_none() {
                assert_eq!(kept, world.kept, "other parts were saved: {world:?}");
            }
            let failed = if kept == world.kept { world.failed } else { 0 };
            seen.push(World {
                kept,
                every,
                failed,
                ..world.clone()
            });
        }
    }
    for refused in [
        None,
        Some(Off::NotAllowed),
        Some(Off::Unfinished),
        Some(Off::DailyLimit),
    ] {
        let found = Found {
            refused,
            is_going: world.going,
        };
        let (kept, came) = world
            .kept
            .came(world.now, found, after(world.every, world.now));
        let mut then = World {
            kept,
            ..world.clone()
        };
        if world.kept.next().is_some_and(|due| due <= world.now) && !world.going {
            assert!(refused.is_some() || matches!(came, Came::Start { .. }));
        }
        if let Came::PassedOver { .. } = came {
            assert!(kept.next().is_some(), "the last time was lost: {world:?}");
        }
        if let Came::Start { due } = came {
            assert!(!world.going, "two runs at once: {world:?}");
            assert!(world.kept.next() == Some(due) && due <= world.now);
            assert!(
                world.started.last().is_none_or(|last| *last < due),
                "{due} started twice: {world:?}"
            );
            then.started.push(due);
            then.going = true;
        }
        seen.push(then);
    }
    if world.going {
        for end in [End::Done, End::Failed, End::Stopped] {
            let kept = world.kept.ended(end);
            let failed = match end {
                End::Done => 0,
                End::Failed => world.failed + 1,
                End::Stopped => world.failed,
            };
            if world.kept.next().is_some() {
                assert_eq!(
                    kept.off() == Some(Off::Failing),
                    failed >= MOST_FAILED,
                    "{world:?}"
                );
            }
            seen.push(World {
                kept,
                failed,
                going: false,
                ..world.clone()
            });
        }
    }
    seen
}

#[test]
fn spec_workflow_028_every_order_starts_a_due_time_once() {
    let first = World {
        now: 0,
        kept: Schedule::Idle,
        every: false,
        going: false,
        started: Vec::new(),
        failed: 0,
    };
    let mut seen = HashSet::from([first.clone()]);
    let mut open = VecDeque::from([(first, 0)]);
    let (mut most_started, mut failing) = (0, 0);
    while let Some((world, steps)) = open.pop_front() {
        most_started = most_started.max(world.started.len());
        failing += usize::from(world.kept.off() == Some(Off::Failing));
        if steps == 12 {
            continue;
        }
        for world in next(&world) {
            if seen.insert(world.clone()) {
                open.push_back((world, steps + 1));
            }
        }
    }
    assert!(seen.len() > 1_000 && most_started >= 3 && failing > 0);
}
