use crate::world::{by, content, signed_in, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{ArtifactCopyState, ChangeProblem, Copies, CopiesState, Turn};
use nessa_copies::stand_ins::{Fault, Faults};
use std::time::Duration;

const EVERY: [Fault; 6] = [
    Fault::Refuse,
    Fault::LoseAnswer,
    Fault::ArriveLate,
    Fault::Malformed,
    Fault::HangBefore,
    Fault::HangAfter,
];
const STUCK: Duration = Duration::from_secs(3600);
const SEVEN_HOURS: u64 = 7 * 60 * 60 * 1000;

struct Story {
    world: World,
    copies: Copies,
    label: String,
}

impl Story {
    fn starts_again(&mut self) {
        self.copies = self.world.copies();
    }

    async fn asks(&mut self, request: &str, on: bool) {
        for _ in 0..4 {
            let asked = self.copies.set(by(), request, on);
            match tokio::time::timeout(STUCK, asked).await {
                Err(_) => self.starts_again(),
                Ok(Ok(_)) => return,
                Ok(Err(ChangeProblem::RequestReused)) => panic!("{}: reused", self.label),
                Ok(Err(_)) => {}
            }
        }
        panic!("{}: could not ask", self.label);
    }

    async fn settles(&mut self) {
        let mut rests = 0;
        for _ in 0..60 {
            match tokio::time::timeout(STUCK, self.copies.work()).await {
                Err(_) => self.starts_again(),
                Ok(Turn::Rest(rest)) if rest > Duration::ZERO => rests += 1,
                Ok(_) => rests = 0,
            }
            if rests == 2 {
                return;
            }
        }
        panic!("{}: did not settle", self.label);
    }

    async fn is_caught_up(&mut self, artifacts: &[(&str, bool)]) {
        self.settles().await;
        self.world.cloud.late_requests_arrive();
        self.world.clock.advance(SEVEN_HOURS);
        self.settles().await;
        for (artifact, wanted) in artifacts {
            let there = self.world.says(DESK, artifact).is_some();
            assert_eq!(there, *wanted, "{}: {artifact}", self.label);
        }
    }
}

async fn story(on: impl Fn(&World) -> &Faults, nth: usize, fault: Fault) -> bool {
    let world = World::new();
    world.source.write(PERSON, "a", b"first".to_vec());
    world.source.write(PERSON, "b", b"other".to_vec());
    on(&world).break_call(nth, fault);
    let copies = world.copies();
    let label = format!("{fault:?} at call {nth}");
    let mut story = Story {
        world,
        copies,
        label,
    };
    story.asks("on", true).await;
    story.is_caught_up(&[("a", true), ("b", true)]).await;
    story.world.source.write(PERSON, "a", b"second".to_vec());
    story.world.source.delete("b");
    story.is_caught_up(&[("a", true), ("b", false)]).await;
    story.world.source.comment("a", b"[1]");
    story.is_caught_up(&[("a", true)]).await;
    let status = tokio::time::timeout(STUCK, story.copies.status()).await;
    if let Ok(Ok(status)) = status {
        assert_eq!(status.state, CopiesState::UpToDate, "{}", story.label);
        assert_eq!((status.copied, status.waiting), (1, 0), "{}", story.label);
    }
    let laptop = World::beside(story.world.cloud.clone(), story.world.keys.clone(), LAPTOP);
    let calls = on(&story.world).calls();
    let reached = calls > nth;
    if reached {
        let read = content(&laptop.reader(), DESK, "a", 2).await;
        assert_eq!(read, b"second", "{}", story.label);
        assert_eq!(story.world.keys.count(), 1, "{}", story.label);
        let found = story.world.state(&story.copies, "a").await;
        assert_eq!(found, Some(ArtifactCopyState::Copied), "{}", story.label);
    }
    story.world.source.write(PERSON, "a", b"third".to_vec());
    story.asks("off", false).await;
    story.is_caught_up(&[("a", false)]).await;
    assert!(!story.world.cloud.is_open(DESK), "{}", story.label);
    on(&story.world).calls() > nth
}

async fn break_every_call(on: impl Fn(&World) -> &Faults) {
    for fault in EVERY {
        let mut nth = 0;
        while story(&on, nth, fault).await {
            nth += 1;
        }
        assert!(nth > 10, "only {nth} calls were broken");
    }
}

#[tokio::test(start_paused = true)]
async fn every_cloud_call_can_break() {
    break_every_call(|world| &world.cloud.faults).await;
}

#[tokio::test(start_paused = true)]
async fn every_key_call_can_break() {
    break_every_call(|world| &world.keys.faults).await;
}

#[tokio::test(start_paused = true)]
async fn every_artifact_read_can_break() {
    break_every_call(|world| &world.source.faults).await;
}

#[tokio::test(start_paused = true)]
async fn every_store_call_can_break() {
    break_every_call(|world| &world.store.faults).await;
}

#[tokio::test(start_paused = true)]
async fn signing_out_at_any_call_leaves_nothing() {
    for fault in [Fault::HangBefore, Fault::HangAfter, Fault::ArriveLate] {
        for nth in 0.. {
            let world = World::new();
            world.source.write(PERSON, "a", b"first".to_vec());
            world.source.write(PERSON, "b", b"other".to_vec());
            world.cloud.faults.break_call(nth, fault);
            let copies = world.copies();
            copies.set(by(), "on", true).await.unwrap();
            for _ in 0..3 {
                let work = tokio::time::timeout(Duration::from_secs(60), copies.work());
                if work.await.is_err() {
                    break;
                }
            }
            let reached = world.cloud.faults.calls() > nth;
            copies.departing(&signed_in(ME, DESK), by()).await;
            world.sign_ins.set(Ok(None));
            world.cloud.late_requests_arrive();
            copies.work().await;
            let label = format!("{fault:?} at call {nth}");
            assert_eq!(world.cloud.copies_held(), 0, "{label}");
            assert!(!world.cloud.is_open(DESK), "{label}");
            if !reached {
                assert!(nth > 5);
                break;
            }
        }
    }
}
