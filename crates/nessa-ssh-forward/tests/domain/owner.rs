use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proc {
    Starting,
    Up,
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    None,
    AnyReady,
    NoWaitForExit,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[derive(Default)]
struct World {
    procs: BTreeMap<u64, Proc>,
    stop_asked: Vec<u64>,
    inbox: Vec<Event>,
    timers: Vec<Event>,
    bound: bool,
    removed: bool,
    stopped_since: bool,
}

fn live(world: &World) -> usize {
    world
        .procs
        .values()
        .filter(|proc| **proc != Proc::Gone)
        .count()
}

fn apply(
    owner: &mut Owner,
    world: &mut World,
    event: Event,
    control: Control,
) -> Result<(), String> {
    let event = match (control, event) {
        (Control::AnyReady, Event::Ready { .. }) => Event::Ready {
            generation: owner.generation(),
        },
        _ => event,
    };
    let before = owner.phase();
    let mut effects = owner.step(event);
    if control == Control::NoWaitForExit
        && owner.phase() == Phase::Lost
        && before == Phase::Starting
    {
        effects.extend(owner_force_spawn(owner));
    }
    for effect in effects {
        match effect {
            Effect::Spawn { generation } => {
                if world.removed {
                    return Err("RemoveEndsAll: a spawn after Remove".into());
                }
                if world.stopped_since {
                    return Err("NoRetryWhileStopped: a spawn while stopped".into());
                }
                world.procs.insert(generation, Proc::Starting);
            }
            Effect::StopMaster { generation } => world.stop_asked.push(generation),
            Effect::TimeStart { generation, .. } => {
                world.timers.push(Event::StartTimedOut { generation })
            }
            Effect::Wait { generation, .. } => {
                if world.removed {
                    return Err("RemoveEndsAll: a wait after Remove".into());
                }
                world.timers.push(Event::WaitEnded { generation })
            }
            Effect::Unbind => world.bound = false,
        }
    }
    if matches!(owner.phase(), Phase::NeedsAuth | Phase::Unreachable) {
        world.stopped_since = true;
    }
    if event == Event::Retry && owner.phase() == Phase::Idle {
        world.stopped_since = false;
    }
    if event == Event::Remove {
        world.removed = true;
    }
    Ok(())
}

fn owner_force_spawn(owner: &mut Owner) -> Vec<Effect> {
    *owner = Owner {
        phase: Phase::Backoff,
        ..*owner
    };
    owner.step(Event::WaitEnded {
        generation: owner.generation(),
    })
}

fn check(owner: &Owner, world: &World) -> Result<(), String> {
    if live(world) > 1 {
        return Err(format!("OneMaster: {:?}", world.procs));
    }
    let down = matches!(
        owner.phase(),
        Phase::Idle | Phase::Backoff | Phase::Removed | Phase::NeedsAuth | Phase::Unreachable
    );
    if down && live(world) > 0 {
        return Err(format!(
            "DownMeansDown: {:?} with {:?}",
            owner.phase(),
            world.procs
        ));
    }
    if owner.phase() == Phase::Up {
        let generation = owner.generation();
        match world.procs.get(&generation) {
            Some(Proc::Up) => {}
            Some(Proc::Gone)
                if world.inbox.iter().any(|event| {
                    matches!(event, Event::Exited { generation: g, .. } if *g == generation)
                }) => {}
            other => return Err(format!("UpIsCurrent: Up with generation {generation} {other:?}")),
        }
    }
    if world.removed && world.bound {
        return Err("RemoveEndsAll: the listener is still bound".into());
    }
    if world.stopped_since
        && !matches!(
            owner.phase(),
            Phase::NeedsAuth | Phase::Unreachable | Phase::Removed | Phase::Removing
        )
    {
        return Err(format!("NoRetryWhileStopped: {:?}", owner.phase()));
    }
    Ok(())
}

fn run(seed: u64, steps: usize, control: Control, seen: &mut Vec<Phase>) -> Result<(), String> {
    let mut rng = Rng(seed | 1);
    let mut owner = Owner::default();
    let mut world = World {
        bound: true,
        ..World::default()
    };
    for _ in 0..steps {
        let choice = rng.below(10);
        let event = match choice {
            0 => Some(Event::Start),
            1 if rng.below(8) == 0 => Some(Event::Retry),
            2 if rng.below(40) == 0 => Some(Event::Remove),
            3 | 4 if !world.inbox.is_empty() => {
                let at = rng.below(world.inbox.len());
                Some(world.inbox.remove(at))
            }
            5 if !world.timers.is_empty() => {
                let at = rng.below(world.timers.len());
                Some(world.timers.remove(at))
            }
            _ => {
                let alive: Vec<u64> = world
                    .procs
                    .iter()
                    .filter(|(_, proc)| **proc != Proc::Gone)
                    .map(|(generation, _)| *generation)
                    .collect();
                if let Some(&generation) = alive.get(rng.below(alive.len().max(1))) {
                    let proc = world.procs[&generation];
                    let asked = world.stop_asked.contains(&generation);
                    if proc == Proc::Starting && !asked && rng.below(2) == 0 {
                        world.procs.insert(generation, Proc::Up);
                        world.inbox.push(Event::Ready { generation });
                    } else {
                        let kind = if proc == Proc::Starting && rng.below(4) == 0 {
                            ExitKind::NeedsInteractiveAuth
                        } else {
                            ExitKind::Other
                        };
                        world.procs.insert(generation, Proc::Gone);
                        world.inbox.push(Event::Exited { generation, kind });
                    }
                }
                None
            }
        };
        if let Some(event) = event {
            apply(&mut owner, &mut world, event, control)?;
        }
        check(&owner, &world)?;
        if !seen.contains(&owner.phase()) {
            seen.push(owner.phase());
        }
    }
    Ok(())
}

#[test]
fn every_rule_of_the_model_holds_in_random_runs() {
    let mut seen = Vec::new();
    for seed in 1..=4000u64 {
        if let Err(broken) = run(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            300,
            Control::None,
            &mut seen,
        ) {
            panic!("seed {seed}: {broken}");
        }
    }
    for phase in [
        Phase::Idle,
        Phase::Starting,
        Phase::Up,
        Phase::Lost,
        Phase::Backoff,
        Phase::NeedsAuth,
        Phase::Unreachable,
        Phase::Removing,
        Phase::Removed,
    ] {
        assert!(seen.contains(&phase), "{phase:?} was never reached");
    }
}

#[test]
fn counting_any_ready_breaks_up_is_current() {
    let found = (1..=4000u64).find_map(|seed| {
        run(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            300,
            Control::AnyReady,
            &mut Vec::new(),
        )
        .err()
    });
    let broken = found.expect("the control broke nothing");
    assert!(
        broken.starts_with("UpIsCurrent")
            || broken.starts_with("OneMaster")
            || broken.starts_with("DownMeansDown"),
        "{broken}"
    );
}

#[test]
fn spawning_before_the_exit_breaks_one_master() {
    let found = (1..=4000u64).find_map(|seed| {
        run(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            300,
            Control::NoWaitForExit,
            &mut Vec::new(),
        )
        .err()
    });
    let broken = found.expect("the control broke nothing");
    assert!(
        broken.starts_with("OneMaster") || broken.starts_with("DownMeansDown"),
        "{broken}"
    );
}

#[test]
fn backoff_doubles_to_a_minute_and_an_up_resets_it() {
    let mut owner = Owner::default();
    let mut waits = Vec::new();
    let mut generation = match owner.step(Event::Start)[0] {
        Effect::Spawn { generation } => generation,
        other => panic!("{other:?}"),
    };
    for _ in 0..3 {
        owner.step(Event::Ready { generation });
        for effect in owner.step(Event::Exited {
            generation,
            kind: ExitKind::Other,
        }) {
            if let Effect::Wait { after, .. } = effect {
                waits.push(after);
            }
        }
        generation = match owner.step(Event::WaitEnded { generation })[0] {
            Effect::Spawn { generation } => generation,
            other => panic!("{other:?}"),
        };
    }
    assert_eq!(waits, vec![FIRST_BACKOFF; 3]);
    let mut fast = Vec::new();
    for _ in 0..FAST_FAILURES {
        for effect in owner.step(Event::Exited {
            generation,
            kind: ExitKind::Other,
        }) {
            if let Effect::Wait { after, .. } = effect {
                fast.push(after);
            }
        }
        if owner.phase() == Phase::Unreachable {
            break;
        }
        generation = match owner.step(Event::WaitEnded { generation })[0] {
            Effect::Spawn { generation } => generation,
            other => panic!("{other:?}"),
        };
    }
    assert_eq!(owner.phase(), Phase::Unreachable);
    assert_eq!(
        fast,
        vec![
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
            Duration::from_secs(16)
        ]
    );
}
