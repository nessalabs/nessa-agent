use crate::world::{by, content, signed_in, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{ChangeProblem, Copies, CopiesStatus, CopyKeys, Turn};
use nessa_copies::domain::Place;
use nessa_copies::stand_ins::{Fault, Faults};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::time::timeout;

const STUCK: Duration = Duration::from_secs(3600);
const SEVEN_HOURS: u64 = 7 * 60 * 60 * 1000;
const FAULTS: [Fault; 6] = [
    Fault::Refuse,
    Fault::LoseAnswer,
    Fault::ArriveLate,
    Fault::Malformed,
    Fault::HangBefore,
    Fault::HangAfter,
];

struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005) + 1;
        ((self.0 >> 33) % sides as u64) as usize
    }
}

#[derive(Default)]
struct Written {
    versions: Vec<Vec<u8>>,
    is_given_away: bool,
    is_left_out: bool,
}

struct Day {
    seed: u64,
    dice: Dice,
    desk: World,
    laptop: World,
    copies: Copies,
    artifacts: BTreeMap<String, Written>,
    deleted: Vec<String>,
    requests: usize,
    is_on: bool,
    is_signed_in: bool,
}

impl Day {
    fn new(seed: u64) -> Self {
        let desk = World::new();
        let laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
        Self {
            seed,
            dice: Dice(seed),
            copies: desk.copies(),
            desk,
            laptop,
            artifacts: BTreeMap::new(),
            deleted: vec![],
            requests: 0,
            is_on: false,
            is_signed_in: true,
        }
    }

    fn restarts(&mut self) {
        self.copies = self.desk.copies();
    }

    fn faults(&self) -> [&Faults; 3] {
        let desk = &self.desk;
        [&desk.cloud.faults, &desk.store.faults, &desk.source.faults]
    }

    fn heals(&self) {
        self.faults().into_iter().for_each(Faults::heal);
    }

    fn some_name(&mut self) -> Option<String> {
        let at = self.dice.below(self.artifacts.len().max(1));
        self.artifacts.keys().nth(at).cloned()
    }

    fn writes(&mut self, step: usize) {
        let name = match self.some_name() {
            Some(name) if self.artifacts.len() == 4 || self.dice.below(2) == 0 => name,
            _ => format!("a{step}"),
        };
        let size = match self.dice.below(60) {
            0 => 9 * 1024 * 1024,
            other => [30, 5_000, 40_000][other % 3],
        };
        let mut bytes = format!("{} {step} {name} ", self.seed).into_bytes();
        bytes.resize(size, step as u8);
        self.desk.source.write(PERSON, &name, bytes.clone());
        let written = self.artifacts.entry(name).or_default();
        written.versions.push(bytes);
    }

    fn deletes(&mut self) {
        if let Some(name) = self.some_name() {
            self.desk.source.delete(&name);
            self.artifacts.remove(&name);
            self.deleted.push(name);
        }
    }

    fn gives_away(&mut self) {
        let Some(name) = self.some_name() else { return };
        let written = self.artifacts.get_mut(&name).unwrap();
        written.is_given_away = !written.is_given_away;
        let to = if written.is_given_away { "you" } else { PERSON };
        self.desk.source.give(&name, to);
    }

    async fn asks<F>(&mut self, ask: F)
    where
        F: AsyncFn(&Copies, &str) -> Result<CopiesStatus, ChangeProblem>,
    {
        self.requests += 1;
        let request = format!("request {}", self.requests);
        for _ in 0..200 {
            match timeout(STUCK, ask(&self.copies, &request)).await {
                Ok(Ok(_)) => return,
                Ok(Err(_)) => self.heals(),
                Err(_) => self.restarts(),
            }
        }
        panic!("seed {}: {request} was never taken", self.seed);
    }

    async fn leaves_out(&mut self) {
        let Some(name) = self.some_name() else { return };
        let written = &self.artifacts[&name];
        if written.is_given_away {
            return;
        }
        let copy = written.is_left_out;
        self.asks(async |copies, request| copies.set_artifact(by(), request, &name, copy).await)
            .await;
        self.artifacts.get_mut(&name).unwrap().is_left_out = !copy;
    }

    async fn turns(&mut self) {
        let on = !self.is_on;
        self.asks(async |copies, request| copies.set(by(), request, on).await)
            .await;
        self.is_on = on;
    }

    async fn signs_in_or_out(&mut self) {
        if self.is_signed_in {
            let _hung = timeout(STUCK, self.desk.signs_out(&self.copies)).await;
            self.desk.sign_ins.set(Ok(None));
            self.copies.sign_in_changed();
            self.is_on = false;
        } else {
            self.desk.signs_in(&self.copies, Some(signed_in(ME, DESK)));
        }
        self.is_signed_in = !self.is_signed_in;
    }

    async fn is_locked_again(&mut self) {
        self.heals();
        let other = self.laptop.copies();
        for locked in other.locked_copies().await.unwrap() {
            let Ok(from) = self.desk.keys.key_for(&locked.key).await else {
                continue;
            };
            let to = self.desk.keys.new_version(&locked.key);
            let place = Place {
                owner: ME.into(),
                gateway: DESK.into(),
                artifact: locked.place.artifact,
            };
            let _outdated = other.seal_again(&place, &from, &to).await;
        }
    }

    fn breaks(&mut self) {
        let (on, later) = (self.dice.below(3), self.dice.below(12));
        let fault = FAULTS[self.dice.below(FAULTS.len())];
        let faults = self.faults()[on];
        faults.break_call(faults.calls() + later, fault);
    }

    async fn is_read_elsewhere(&mut self) {
        let Some(name) = self.some_name() else { return };
        let reader = self.laptop.reader();
        for (at, bytes) in self.artifacts[&name].versions.iter().enumerate() {
            let read = reader.read(DESK, &name, at as u32 + 1, 0);
            if let Ok(Ok(piece)) = timeout(STUCK, read).await {
                assert!(bytes.starts_with(&piece), "seed {}: {name}", self.seed);
            }
        }
    }

    async fn works(&mut self, turns: usize) -> bool {
        let mut rests = 0;
        for _ in 0..turns {
            match timeout(STUCK, self.copies.work()).await {
                Err(_) => self.restarts(),
                Ok(Turn::Rest(rest)) if rest > Duration::ZERO => rests += 1,
                Ok(_) => rests = 0,
            }
            if rests == 2 {
                return true;
            }
        }
        false
    }

    async fn passes(&mut self) {
        for step in 0..60 {
            match self.dice.below(20) {
                0..=4 => self.writes(step),
                5 => {
                    let name = self.some_name().unwrap_or_default();
                    self.desk
                        .source
                        .comment(&name, format!("[{step}]").as_bytes());
                }
                6 => self.deletes(),
                7 => self.gives_away(),
                8 if self.is_signed_in => self.leaves_out().await,
                9 if self.is_signed_in && (!self.is_on || self.dice.below(6) == 0) => {
                    self.turns().await;
                }
                10 if !self.is_signed_in || self.dice.below(5) == 0 => {
                    self.signs_in_or_out().await;
                }
                11 => self.is_locked_again().await,
                12 => self.restarts(),
                13..=14 => self.breaks(),
                15 => self.desk.cloud.late_requests_arrive(),
                16 => self.is_read_elsewhere().await,
                _ => {
                    let turns = 1 + self.dice.below(12);
                    self.works(turns).await;
                    self.desk.clock.advance(self.dice.below(400_000) as u64);
                }
            }
        }
    }

    async fn ends(&mut self) {
        self.heals();
        self.desk.cloud.late_requests_arrive();
        if !self.is_signed_in {
            self.signs_in_or_out().await;
        }
        for _ in 0..3 {
            self.desk.clock.advance(SEVEN_HOURS);
            assert!(self.works(200).await, "seed {} never rests", self.seed);
            self.desk.cloud.late_requests_arrive();
        }
    }

    async fn is_complete(&self) -> usize {
        let mut read = 0;
        for name in &self.deleted {
            assert_eq!(self.desk.says(DESK, name), None, "seed {}", self.seed);
        }
        for (name, written) in &self.artifacts {
            let label = format!("seed {}: {name}", self.seed);
            let is_copied = self.is_on && !written.is_given_away && !written.is_left_out;
            let there = self.desk.says(DESK, name).is_some();
            assert_eq!(there, is_copied, "{label}");
            for (at, bytes) in written.versions.iter().enumerate().filter(|_| there) {
                let got = content(&self.laptop.reader(), DESK, name, at as u32 + 1).await;
                assert!(got == *bytes, "{label} version {}", at + 1);
                read += 1;
            }
        }
        read
    }
}

#[tokio::test(start_paused = true)]
async fn spec_copy_003_random_days() {
    let mut read = 0;
    for seed in 1..=40 {
        let mut day = Day::new(seed);
        day.passes().await;
        day.ends().await;
        read += day.is_complete().await;
    }
    assert!(read > 40, "{read}");
}
