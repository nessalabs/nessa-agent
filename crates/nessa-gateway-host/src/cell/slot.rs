use nessa_deployment::application::Revision;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Generation(u64);

impl Generation {
    pub const FIRST: Self = Self(1);

    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Slot {
    Idle,
    Starting(Generation),
    Running(Generation),
    Closing {
        generation: Generation,
        flight: bool,
        runtime: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Event {
    Serving { next: Generation },
    NotServing,
    Started(Generation),
    StartFailed(Generation),
    Stopped(Generation),
    Lost(Generation),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Effect {
    Nothing,
    Start(Generation),
    Hand(Generation),
    Wait(Generation),
    Keep(Generation),
    Close(Generation),
    Failed(Generation),
}

pub fn fresh(seen: Option<Revision>, read: Option<Revision>) -> bool {
    read >= seen
}

pub fn step(slot: Slot, event: Event) -> (Slot, Effect) {
    match (slot, event) {
        (Slot::Idle, Event::Serving { next }) => (Slot::Starting(next), Effect::Start(next)),
        (Slot::Running(generation), Event::Serving { .. }) => (slot, Effect::Hand(generation)),
        (Slot::Starting(generation), Event::Serving { .. })
        | (Slot::Closing { generation, .. }, Event::Serving { .. }) => {
            (slot, Effect::Wait(generation))
        }
        (Slot::Running(generation), Event::NotServing) => (
            Slot::Closing {
                generation,
                flight: false,
                runtime: true,
            },
            Effect::Close(generation),
        ),
        (Slot::Starting(generation), Event::NotServing) => (
            Slot::Closing {
                generation,
                flight: true,
                runtime: false,
            },
            Effect::Nothing,
        ),
        (Slot::Starting(generation), Event::Started(started)) if generation == started => {
            (Slot::Running(generation), Effect::Keep(generation))
        }
        (
            Slot::Closing {
                generation,
                flight: true,
                runtime: false,
            },
            Event::Started(started),
        ) if generation == started => (
            Slot::Closing {
                generation,
                flight: false,
                runtime: true,
            },
            Effect::Close(generation),
        ),
        (_, Event::Started(started)) => (slot, Effect::Close(started)),
        (Slot::Starting(generation), Event::StartFailed(failed)) if generation == failed => {
            (Slot::Idle, Effect::Failed(generation))
        }
        (
            Slot::Closing {
                generation,
                flight: true,
                runtime: false,
            },
            Event::StartFailed(failed),
        ) if generation == failed => (Slot::Idle, Effect::Nothing),
        (
            Slot::Closing {
                generation,
                flight: false,
                runtime: true,
            },
            Event::Stopped(stopped),
        ) if generation == stopped => (Slot::Idle, Effect::Nothing),
        (Slot::Running(generation), Event::Lost(lost)) if generation == lost => (
            Slot::Closing {
                generation,
                flight: false,
                runtime: true,
            },
            Effect::Close(generation),
        ),
        (_, Event::NotServing | Event::StartFailed(_) | Event::Stopped(_) | Event::Lost(_)) => {
            (slot, Effect::Nothing)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    #[derive(Clone, Debug, Eq, Hash, PartialEq)]
    struct World {
        slot: Slot,
        serving: bool,
        known: bool,
        flights: BTreeSet<u64>,
        open: BTreeSet<u64>,
        closing: BTreeSet<u64>,
        next: u64,
        puts: u8,
    }

    const GENERATIONS: u64 = 3;
    const PUTS: u8 = 4;

    fn generation(number: u64) -> Generation {
        Generation(number)
    }

    fn apply(world: &World, event: Event) -> World {
        let mut after = world.clone();
        let (slot, effect) = step(world.slot, event);
        after.slot = slot;
        match effect {
            Effect::Start(started) => {
                after.flights.insert(started.get());
                after.next += 1;
            }
            Effect::Hand(handed) => {
                assert!(world.serving, "handed only on a row read as Serving");
                assert!(world.open.contains(&handed.get()), "handed an open runtime");
            }
            Effect::Keep(kept) => {
                after.open.insert(kept.get());
            }
            Effect::Close(closed) => {
                after.open.remove(&closed.get());
                after.closing.insert(closed.get());
            }
            Effect::Nothing | Effect::Wait(_) | Effect::Failed(_) => {}
        }
        after
    }

    fn successors(world: &World) -> Vec<World> {
        let mut out = Vec::new();
        if world.puts < PUTS {
            let mut put = world.clone();
            put.serving = !world.serving;
            put.puts += 1;
            out.push(put);
        }
        let read = if world.serving {
            Event::Serving {
                next: generation(world.next),
            }
        } else {
            Event::NotServing
        };
        if world.serving && world.slot == Slot::Idle && world.next > GENERATIONS {
            let mut known = world.clone();
            known.known = true;
            out.push(known);
        } else {
            let mut after = apply(world, read);
            after.known = world.serving;
            out.push(after);
        }
        for flight in &world.flights {
            let mut started = apply(world, Event::Started(generation(*flight)));
            started.flights.remove(flight);
            out.push(started);
            let mut failed = apply(world, Event::StartFailed(generation(*flight)));
            failed.flights.remove(flight);
            out.push(failed);
        }
        for open in &world.open {
            out.push(apply(world, Event::Lost(generation(*open))));
        }
        for stopping in &world.closing {
            let mut stopped = apply(world, Event::Stopped(generation(*stopping)));
            stopped.closing.remove(stopping);
            out.push(stopped);
        }
        out
    }

    fn holds(world: &World) {
        let existing = world.flights.len() + world.open.len() + world.closing.len();
        assert!(existing <= 1, "one start or runtime at most: {world:?}");
        assert!(
            world.known || world.open.is_empty(),
            "closed once known: {world:?}"
        );
        match world.slot {
            Slot::Idle => assert_eq!(existing, 0, "{world:?}"),
            Slot::Starting(started) => {
                assert_eq!(world.flights, BTreeSet::from([started.get()]), "{world:?}")
            }
            Slot::Running(running) => {
                assert_eq!(world.open, BTreeSet::from([running.get()]), "{world:?}")
            }
            Slot::Closing {
                generation,
                flight,
                runtime,
            } => {
                assert_ne!(flight, runtime, "{world:?}");
                assert_eq!(
                    world.flights.contains(&generation.get()),
                    flight,
                    "{world:?}"
                );
                assert_eq!(
                    world.closing.contains(&generation.get()),
                    runtime,
                    "{world:?}"
                );
            }
        }
    }

    #[test]
    fn spec_cellhost_002_every_reachable_slot_keeps_the_model_rules() {
        let first = World {
            slot: Slot::Idle,
            serving: false,
            known: false,
            flights: BTreeSet::new(),
            open: BTreeSet::new(),
            closing: BTreeSet::new(),
            next: 1,
            puts: 0,
        };
        let mut seen = HashSet::from([first.clone()]);
        let mut queue = vec![first];
        let mut resumed = false;
        let mut cut = false;
        while let Some(world) = queue.pop() {
            holds(&world);
            resumed |= matches!(world.slot, Slot::Running(running) if running.get() > 1);
            cut |= matches!(
                world.slot,
                Slot::Closing {
                    flight: false,
                    runtime: true,
                    ..
                }
            ) && world.open.is_empty()
                && !world.known;
            for next in successors(&world) {
                if seen.insert(next.clone()) {
                    queue.push(next);
                }
            }
        }
        assert!(seen.len() > 50, "{}", seen.len());
        assert!(resumed);
        assert!(cut);
    }

    #[test]
    fn spec_cellhost_002_a_result_for_another_generation_changes_no_slot() {
        let one = generation(1);
        let two = generation(2);
        let slots = [
            Slot::Idle,
            Slot::Starting(two),
            Slot::Running(two),
            Slot::Closing {
                generation: two,
                flight: true,
                runtime: false,
            },
            Slot::Closing {
                generation: two,
                flight: false,
                runtime: true,
            },
        ];
        for slot in slots {
            assert_eq!(step(slot, Event::Started(one)), (slot, Effect::Close(one)));
            assert_eq!(step(slot, Event::StartFailed(one)), (slot, Effect::Nothing));
            assert_eq!(step(slot, Event::Stopped(one)), (slot, Effect::Nothing));
        }
    }

    #[test]
    fn spec_cellhost_002_each_slot_answers_a_read_and_a_result_as_the_page_says() {
        let one = generation(1);
        let two = generation(2);
        let serving = Event::Serving { next: two };
        let unwanted = Slot::Closing {
            generation: one,
            flight: true,
            runtime: false,
        };
        let stopping = Slot::Closing {
            generation: one,
            flight: false,
            runtime: true,
        };
        assert_eq!(
            step(Slot::Idle, serving),
            (Slot::Starting(two), Effect::Start(two))
        );
        assert_eq!(
            step(Slot::Starting(one), serving),
            (Slot::Starting(one), Effect::Wait(one))
        );
        assert_eq!(
            step(Slot::Running(one), serving),
            (Slot::Running(one), Effect::Hand(one))
        );
        assert_eq!(step(unwanted, serving), (unwanted, Effect::Wait(one)));
        assert_eq!(step(stopping, serving), (stopping, Effect::Wait(one)));
        assert_eq!(
            step(Slot::Idle, Event::NotServing),
            (Slot::Idle, Effect::Nothing)
        );
        assert_eq!(
            step(Slot::Starting(one), Event::NotServing),
            (unwanted, Effect::Nothing)
        );
        assert_eq!(
            step(Slot::Running(one), Event::NotServing),
            (stopping, Effect::Close(one))
        );
        assert_eq!(
            step(Slot::Starting(one), Event::Started(one)),
            (Slot::Running(one), Effect::Keep(one))
        );
        assert_eq!(
            step(unwanted, Event::Started(one)),
            (stopping, Effect::Close(one))
        );
        assert_eq!(
            step(Slot::Starting(one), Event::StartFailed(one)),
            (Slot::Idle, Effect::Failed(one))
        );
        assert_eq!(
            step(unwanted, Event::StartFailed(one)),
            (Slot::Idle, Effect::Nothing)
        );
        assert_eq!(
            step(stopping, Event::Stopped(one)),
            (Slot::Idle, Effect::Nothing)
        );
        assert_eq!(
            step(unwanted, Event::Stopped(one)),
            (unwanted, Effect::Nothing)
        );
    }

    #[test]
    fn spec_cellhost_003_an_older_read_is_not_fresh() {
        let revision = |number| Some(Revision::new(number));
        assert!(fresh(None, None));
        assert!(fresh(None, revision(1)));
        assert!(fresh(revision(2), revision(2)));
        assert!(fresh(revision(2), revision(3)));
        assert!(!fresh(revision(2), revision(1)));
        assert!(!fresh(revision(1), None));
    }
}
