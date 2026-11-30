use super::*;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use tokio::sync::Semaphore;

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
}

struct World {
    disk: AtomicU64,
    running: AtomicUsize,
    most_running: AtomicUsize,
    runs: AtomicUsize,
    finish: Semaphore,
}

async fn replay(seed: u32) {
    let world = Arc::new(World {
        disk: AtomicU64::new(0),
        running: AtomicUsize::new(0),
        most_running: AtomicUsize::new(0),
        runs: AtomicUsize::new(0),
        finish: Semaphore::new(0),
    });
    let listings: Arc<Listings<&'static str, u64>> = Arc::new(Listings::default());
    let mut rng = Rng(seed);
    let mut joined = Vec::new();
    for _ in 0..60 {
        match rng.next() % 4 {
            0 => {
                world.disk.fetch_add(1, Ordering::SeqCst);
            }
            1 => {
                let (listings, world) = (listings.clone(), world.clone());
                joined.push(tokio::spawn(async move {
                    let run = {
                        let world = world.clone();
                        move || {
                            let world = world.clone();
                            async move {
                                let snap = world.disk.load(Ordering::SeqCst);
                                let now = world.running.fetch_add(1, Ordering::SeqCst) + 1;
                                world.most_running.fetch_max(now, Ordering::SeqCst);
                                world.runs.fetch_add(1, Ordering::SeqCst);
                                world.finish.acquire().await.unwrap().forget();
                                world.running.fetch_sub(1, Ordering::SeqCst);
                                snap
                            }
                        }
                    };
                    let arrival = world.disk.load(Ordering::SeqCst);
                    (arrival, listings.join("root", run).await)
                }));
            }
            2 => world.finish.add_permits(1),
            _ => {}
        }
        for _ in 0..(rng.next() % 3) {
            tokio::task::yield_now().await;
        }
    }
    world.finish.add_permits(10_000);
    let requests = joined.len();
    for task in joined {
        let (arrival, answer) = task.await.unwrap();
        let snap = answer.expect("every request is answered");
        assert!(
            snap >= arrival,
            "seed {seed}: answered from a listing older than its arrival"
        );
    }
    assert!(
        world.most_running.load(Ordering::SeqCst) <= 1,
        "seed {seed}: two listings at once"
    );
    assert!(world.runs.load(Ordering::SeqCst) <= requests.max(1));
    assert!(
        listings.roots.lock().unwrap().is_empty(),
        "seed {seed}: a root left busy"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn random_orders_keep_the_listing_rules_of_the_model() {
    for seed in 1..=300 {
        replay(seed).await;
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_listing_that_panics_frees_its_root_and_answers_none() {
    let listings: Listings<&'static str, u64> = Listings::default();
    let answer = listings
        .join("root", || async {
            panic!("the run failed");
        })
        .await;
    assert_eq!(answer, None);
    tokio::task::yield_now().await;
    assert!(listings.roots.lock().unwrap().is_empty());
    assert_eq!(listings.join("root", || async { 7 }).await, Some(7));
}

#[tokio::test(flavor = "current_thread")]
async fn a_request_during_a_run_waits_for_the_next_one() {
    let listings: Arc<Listings<&'static str, u64>> = Arc::new(Listings::default());
    let gate = Arc::new(Semaphore::new(0));
    let count = Arc::new(AtomicU64::new(0));
    let run = {
        let (gate, count) = (gate.clone(), count.clone());
        move || {
            let (gate, count) = (gate.clone(), count.clone());
            async move {
                let mine = count.fetch_add(1, Ordering::SeqCst) + 1;
                gate.acquire().await.unwrap().forget();
                mine
            }
        }
    };
    let first = tokio::spawn({
        let (listings, run) = (listings.clone(), run.clone());
        async move { listings.join("root", run).await }
    });
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;
    let second = tokio::spawn({
        let (listings, run) = (listings.clone(), run.clone());
        async move { listings.join("root", run).await }
    });
    let third = tokio::spawn({
        let (listings, run) = (listings.clone(), run.clone());
        async move { listings.join("root", run).await }
    });
    tokio::task::yield_now().await;
    gate.add_permits(2);
    assert_eq!(first.await.unwrap(), Some(1));
    assert_eq!(second.await.unwrap(), Some(2));
    assert_eq!(third.await.unwrap(), Some(2));
}
