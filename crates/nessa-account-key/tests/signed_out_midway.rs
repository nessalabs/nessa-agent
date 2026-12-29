mod support;

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use nessa_account_key::application::Outcome;
use nessa_account_key::infrastructure::halfway::{signs_out_at, SignedOut};
use support::{by_person, key_id, lets_in, Cloud, Device};

const ONE_WAY: Duration = Duration::from_millis(400);
const MOST_STEPS: usize = 200;

type Works<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

struct Computer {
    here: Device,
    next: Device,
}

async fn leaves_at_every_step(
    is_in: bool,
    works: impl for<'a> Fn(&'a Computer) -> Works<'a>,
) -> usize {
    for step in 0..MOST_STEPS {
        let cloud = Cloud::new();
        let first = cloud.first_device(1, 1, 1).await;
        let here = cloud.device(1, 2, Some(2));
        if is_in {
            lets_in(&first, &here).await;
        }
        let next = cloud.device(2, 2, None);
        let computer = Computer { here, next };
        let here = &computer.here;
        here.directory.each_way_takes(ONE_WAY);
        let calls = std::cell::Cell::new(None);
        let run = signs_out_at(step, works(&computer), async {
            here.leaves_to(&computer.next).await;
            calls.set(Some(here.directory.calls()));
        })
        .await;
        if run.signed_out == SignedOut::NotReached {
            return step;
        }
        assert_eq!(calls.get(), Some(here.directory.calls()), "step {step}");
        let next = &computer.next.account;
        assert!(!here.vault.keeps_for(next), "step {step}");
        let outcomes = here.audit.outcomes();
        let asked = outcomes.iter().filter(|one| **one == Outcome::Requested);
        assert_eq!(asked.count() * 2, outcomes.len(), "step {step}");
    }
    panic!("the work never finished within {MOST_STEPS} steps");
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_leaving_at_any_step_of_making_a_key_ends_it() {
    let left = leaves_at_every_step(false, |computer| {
        Box::pin(async {
            let keys = computer.here.keys();
            if let Ok(order) = keys.admits(by_person()).await {
                let _ = keys.create(order, false).await;
            }
        })
    })
    .await;
    assert!(left > 1);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_leaving_at_any_step_of_upkeep_ends_it() {
    let left = leaves_at_every_step(true, |computer| {
        Box::pin(async {
            let _ = computer.here.keys().keep_up().await;
        })
    })
    .await;
    assert!(left > 1);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_leaving_at_any_step_of_asking_to_be_let_in_ends_it() {
    let left = leaves_at_every_step(false, |computer| {
        Box::pin(async {
            let keys = computer.here.keys();
            if let Ok(order) = keys.admits(by_person()).await {
                let _ = keys.ask_to_be_let_in(order).await;
            }
        })
    })
    .await;
    assert!(left > 1);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_leaving_at_any_step_of_a_new_key_ends_it() {
    let left = leaves_at_every_step(true, |computer| {
        Box::pin(async {
            let _ = computer.here.key(&key_id()).await;
        })
    })
    .await;
    assert!(left > 1);
}
