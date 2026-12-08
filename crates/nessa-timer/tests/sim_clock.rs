#![cfg(feature = "sim-clock")]

use nessa_timer::clock::{
    self,
    sim::{self, Jitter, Offsets},
    MissedTickBehavior,
};
use std::{
    sync::LazyLock,
    time::{Duration, SystemTime},
};
use tokio::sync::Mutex;

static ONE_AT_A_TIME: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

const HOUR: Duration = Duration::from_secs(3600);
const SOON: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(300);

fn warp(monotonic: Duration, wall: Duration) {
    let before = sim::offsets();
    sim::apply(Offsets {
        monotonic: before.monotonic + monotonic,
        wall: before.wall + wall,
    });
}

fn wall_gap(earlier: SystemTime) -> Duration {
    clock::wall_now()
        .duration_since(earlier)
        .expect("wall clock went back")
}

#[tokio::test]
async fn spec_evalworld_004_warp_ends_passed_sleep() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let asked = clock::now() + HOUR;
    let wall = clock::wall_now();
    let real = clock::os::now();
    let sleeping = tokio::spawn(clock::sleep_until(asked));
    tokio::task::yield_now().await;
    warp(HOUR, Duration::ZERO);
    tokio::time::timeout(SOON, sleeping)
        .await
        .expect("the warped sleep never woke")
        .expect("sleep task");
    assert!(clock::now() >= asked);
    assert!(real.elapsed() < SOON);
    assert!(wall_gap(wall) < SOON);
}

#[tokio::test]
async fn spec_evalworld_004_warp_leaves_later_sleep() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let sleeping = tokio::spawn(clock::sleep(2 * HOUR));
    tokio::task::yield_now().await;
    warp(HOUR, Duration::ZERO);
    tokio::time::sleep(QUIET).await;
    assert!(!sleeping.is_finished());
    warp(HOUR, Duration::ZERO);
    tokio::time::timeout(SOON, sleeping)
        .await
        .expect("the second warp never woke it")
        .expect("sleep task");
}

#[tokio::test]
async fn spec_evalworld_004_warp_ends_timeout() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let bounded = tokio::spawn(clock::timeout(HOUR, std::future::pending::<()>()));
    tokio::task::yield_now().await;
    warp(HOUR, Duration::ZERO);
    let answer = tokio::time::timeout(SOON, bounded)
        .await
        .expect("the warped timeout never ended")
        .expect("timeout task");
    assert!(answer.is_err());
}

#[tokio::test]
async fn spec_evalworld_004_interval_skips_warped_ticks() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let mut ticks = clock::interval(HOUR);
    assert_eq!(ticks.missed_tick_behavior(), MissedTickBehavior::Burst);
    let first = ticks.tick().await;
    warp(HOUR * 7 / 2, Duration::ZERO);
    let second = tokio::time::timeout(SOON, ticks.tick())
        .await
        .expect("the warped interval never ticked");
    assert_eq!(second, first + HOUR);
    let view = clock::now();
    let third = tokio::time::timeout(QUIET, ticks.tick()).await;
    assert!(third.is_err(), "an interval burst after a warp");
    warp(HOUR, Duration::ZERO);
    let third = tokio::time::timeout(SOON, ticks.tick())
        .await
        .expect("the next tick never came");
    assert!(third > view);
}

#[tokio::test]
async fn spec_evalworld_005_wall_warp_moves_both() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let now = clock::now();
    let wall = clock::wall_now();
    warp(HOUR, HOUR);
    assert!(clock::now() - now >= HOUR);
    assert!(wall_gap(wall) >= HOUR);
    let raised = sim::offsets();
    sim::apply(Offsets::default());
    assert_eq!(sim::offsets(), raised);
    let wall = clock::wall_now();
    let now = clock::now();
    sim::apply(Offsets {
        monotonic: raised.monotonic,
        wall: raised.wall.saturating_sub(HOUR),
    });
    assert!(clock::now() >= now);
    assert!(clock::wall_now() >= wall);
}

#[tokio::test]
async fn spec_evalworld_004_no_warp_is_real_time() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let real = clock::os::now();
    let started = clock::now();
    clock::sleep(Duration::from_millis(80)).await;
    let waited = real.elapsed();
    assert!(waited >= Duration::from_millis(80));
    assert!(waited < SOON);
    let measured = clock::now() - started;
    assert!(measured >= Duration::from_millis(80) && measured < SOON);
}

#[tokio::test]
async fn spec_evalworld_006_jitter_never_early() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let jitter = Jitter {
        seed: 7,
        max: Duration::from_millis(40),
    };
    sim::set_jitter(Some(jitter));
    for _ in 0..5 {
        let asked = clock::now() + Duration::from_millis(15);
        let waiting = clock::sleep_until(asked);
        assert_eq!(waiting.deadline(), asked);
        waiting.await;
        let late = clock::now() - asked;
        assert!(clock::now() >= asked);
        assert!(late < jitter.max + SOON);
    }
    sim::set_jitter(None);
}

#[test]
fn spec_evalworld_006_jitter_same_seed_same_stretches() {
    let jitter = Jitter {
        seed: 11,
        max: Duration::from_millis(40),
    };
    let first: Vec<_> = (0..64).map(|draw| sim::stretch(jitter, draw)).collect();
    let again: Vec<_> = (0..64).map(|draw| sim::stretch(jitter, draw)).collect();
    assert_eq!(first, again);
    assert!(first.iter().all(|stretch| *stretch <= jitter.max));
    assert!(first.iter().any(|stretch| *stretch > Duration::ZERO));
    let other = Jitter { seed: 12, ..jitter };
    let others: Vec<_> = (0..64).map(|draw| sim::stretch(other, draw)).collect();
    assert_ne!(first, others);
    let none = Jitter {
        seed: 11,
        max: Duration::ZERO,
    };
    assert_eq!(sim::stretch(none, 3), Duration::ZERO);
}
