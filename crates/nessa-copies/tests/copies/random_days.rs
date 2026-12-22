use crate::world::{by, content, signed_in, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{ChangeProblem, Copies, CopiesState, Turn};
use nessa_copies::stand_ins::Fault;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

const STUCK: Duration = Duration::from_secs(3600);
const SEVEN_HOURS: u64 = 7 * 60 * 60 * 1000;
const FAULTS: [Fault; 7] = [
    Fault::Refuse,
    Fault::LoseAnswer,
    Fault::ArriveLate,
    Fault::Malformed,
    Fault::HangBefore,
    Fault::HangAfter,
    Fault::Slow(Duration::from_secs(20)),
];
const NAMES: [&str; 5] = ["a", "b", "c", "d", "e"];

struct Dice(u64);
impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % most as u64) as usize
    }
}

struct Computer {
    name: &'static str,
    world: World,
    copies: Copies,
    in_as_me: bool,
    is_surely_off: bool,
    held: BTreeMap<&'static str, Vec<Vec<u8>>>,
    deleted: BTreeSet<&'static str>,
    left_out: BTreeMap<&'static str, BTreeSet<bool>>,
}

impl Computer {
    fn new(world: World, name: &'static str) -> Self {
        Self {
            name,
            copies: world.copies(),
            world,
            in_as_me: true,
            is_surely_off: true,
            held: BTreeMap::new(),
            deleted: BTreeSet::new(),
            left_out: BTreeMap::new(),
        }
    }

    fn starts_again(&mut self) {
        self.copies = self.world.copies();
    }

    async fn works(&mut self) -> bool {
        match tokio::time::timeout(STUCK, self.copies.work()).await {
            Err(_) => {
                self.starts_again();
                false
            }
            Ok(turn) => matches!(turn, Turn::Rest(rest) if rest > Duration::ZERO),
        }
    }

    async fn settles(&mut self, said: &str) {
        let mut rests = 0;
        for _ in 0..200 {
            rests = if self.works().await { rests + 1 } else { 0 };
            if rests == 2 {
                return;
            }
        }
        panic!("{said}: {} did not settle", self.name);
    }

    async fn turns(&mut self, request: &str, on: bool) {
        let asked = tokio::time::timeout(STUCK, self.copies.set(by(), request, on)).await;
        match asked {
            Ok(Ok(_)) => self.is_surely_off = !on,
            Ok(Err(ChangeProblem::NotConnected)) => {}
            Ok(Err(_)) => self.is_surely_off &= !on,
            Err(_) => {
                self.is_surely_off &= !on;
                self.starts_again();
            }
        }
    }

    async fn signs_out(&mut self) {
        let me = signed_in(ME, self.name);
        if self.in_as_me {
            let left = tokio::time::timeout(STUCK, self.copies.departing(&me, by())).await;
            assert!(left.is_ok(), "signing out always ends");
        }
        self.world.sign_ins.set(Ok(None));
        self.copies.sign_in_changed();
        self.in_as_me = false;
        self.is_surely_off = true;
    }

    fn signs_in(&mut self, account: &str) {
        self.world
            .sign_ins
            .set(Ok(Some(signed_in(account, self.name))));
        self.copies.sign_in_changed();
        self.in_as_me = account == ME;
    }

    async fn leaves_out(&mut self, request: &str, artifact: &'static str, copy: bool) {
        let asked = self.copies.set_artifact(by(), request, artifact, copy);
        let asked = tokio::time::timeout(STUCK, asked).await;
        if !self.in_as_me {
            if asked.is_err() {
                self.starts_again();
            }
            return;
        }
        let known = self.left_out.entry(artifact).or_insert([false].into());
        match asked {
            Ok(Ok(_)) => *known = [!copy].into(),
            Ok(Err(_)) => {
                known.insert(!copy);
            }
            Err(_) => {
                known.insert(!copy);
                self.starts_again();
            }
        }
    }

    fn heals(&self) {
        self.world.store.faults.heal();
        self.world.source.faults.heal();
        self.world.sign_ins.faults.heal();
    }

    async fn is_right(&mut self, said: &str, other: &World) {
        let state = self.copies.status().await.unwrap().state;
        let held = |name: &str| self.world.cloud.copy_at(self.name, name).is_some();
        if self.is_surely_off || state == CopiesState::Off {
            assert_eq!(state, CopiesState::Off, "{said}: {} is off", self.name);
            assert!(
                !self.world.cloud.is_open(self.name),
                "{said}: {}",
                self.name
            );
            for name in NAMES {
                assert!(!held(name), "{said}: {} still has {name}", self.name);
            }
            return;
        }
        assert_eq!(state, CopiesState::UpToDate, "{said}: {}", self.name);
        for name in NAMES {
            let left_out = self.left_out.get(name).cloned().unwrap_or([false].into());
            let Some(versions) = self.held.get(name) else {
                assert!(!held(name), "{said}: {} still has {name}", self.name);
                continue;
            };
            if left_out.len() == 1 {
                let wanted = !left_out.contains(&true);
                assert_eq!(held(name), wanted, "{said}: {} {name}", self.name);
            }
            if held(name) {
                let newest = versions.len() as u32;
                let read = content(&other.reader(), self.name, name, newest).await;
                assert_eq!(&read, versions.last().unwrap(), "{said}: {name}");
            }
        }
    }
}

async fn days(seed: u64, steps: usize) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let desk = World::new();
    let laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
    let mut computers = [Computer::new(desk, DESK), Computer::new(laptop, LAPTOP)];
    let mut said = format!("seed {seed}");
    for step in 0..steps {
        let which = dice.below(2);
        let name = NAMES[dice.below(5)];
        let one = &mut computers[which];
        let request = format!("request-{step}");
        let what = dice.below(17);
        said += &format!(" {}{what}", &one.name[7..8]);
        match what {
            0 | 1 => one.turns(&request, true).await,
            2 => one.turns(&request, false).await,
            3 => one.signs_out().await,
            4 | 5 => one.signs_in(ME),
            6 => {
                if one.in_as_me {
                    one.signs_out().await;
                }
                one.signs_in("account_other");
            }
            7 | 8 if !one.deleted.contains(name) => {
                let versions = one.held.entry(name).or_default();
                versions.push(format!("{name} {step}").into_bytes());
                let bytes = versions.last().unwrap().clone();
                one.world.source.write(PERSON, name, bytes);
                one.copies.artifacts_changed();
            }
            9 => {
                one.held.remove(name);
                one.deleted.insert(name);
                one.world.source.delete(name);
            }
            10 => {
                let copy = dice.below(2) == 0;
                one.leaves_out(&request, name, copy).await;
            }
            11 => one.starts_again(),
            12 => one.world.cloud.late_requests_arrive(),
            13 => one
                .world
                .clock
                .advance(dice.below(SEVEN_HOURS as usize) as u64),
            _ => {
                let fault = FAULTS[dice.below(7)];
                let after = 1 + dice.below(3);
                match dice.below(4) {
                    0 | 1 => one.world.cloud.faults.break_next(after, fault),
                    2 => one.world.store.faults.break_next(after, fault),
                    _ => one.world.source.faults.break_next(after, fault),
                }
            }
        }
        for _ in 0..dice.below(4) {
            one.works().await;
        }
    }
    computers[0].world.cloud.faults.heal();
    for one in &mut computers {
        one.heals();
        if !one.in_as_me {
            one.signs_in(ME);
        }
        one.settles(&said).await;
    }
    computers[0].world.cloud.late_requests_arrive();
    for one in &mut computers {
        one.world.clock.advance(SEVEN_HOURS);
        one.settles(&said).await;
    }
    let [desk, laptop] = &mut computers;
    desk.is_right(&said, &laptop.world).await;
    laptop.is_right(&said, &desk.world).await;
}

#[tokio::test(start_paused = true)]
async fn copies_are_right_after_any_days() {
    let number = |name: &str, otherwise: u64| {
        std::env::var(name).map_or(otherwise, |text| text.parse().unwrap())
    };
    let from = number("NESSA_RUN_FROM", 1);
    for seed in from..from + number("NESSA_RUNS", 60) {
        days(seed, 40).await;
    }
}
