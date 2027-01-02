use super::*;
use std::{
    panic::panic_any,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
};

type Heard<Reason> = Arc<Mutex<Vec<Failed<Reason>>>>;

fn hears<Reason>() -> (Heard<Reason>, impl FnMut(Failed<Reason>)) {
    let heard = Heard::default();
    let hearing = heard.clone();
    (heard, move |failed| hearing.lock().unwrap().push(failed))
}

fn waits<Reason>(heard: &Heard<Reason>) -> Vec<u64> {
    heard
        .lock()
        .unwrap()
        .iter()
        .map(|failed| failed.wait.as_secs())
        .collect()
}

#[test]
fn spec_keptjob_002_each_wait_is_longer_up_to_a_minute() {
    let waited: Vec<u64> = (1..=8).map(|n| wait_after(n).as_secs()).collect();
    assert_eq!(waited, [1, 2, 4, 8, 16, 32, 60, 60]);
    for failures in [0, 31, 32, 33, 34, u32::MAX] {
        let wait = wait_after(failures);
        assert!((FIRST_WAIT..=LONGEST_WAIT).contains(&wait), "{failures}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_keptjob_001_a_crashed_run_starts_again() {
    let runs = Arc::new(AtomicU32::new(0));
    let counted = runs.clone();
    let (heard, hearing) = hears();
    let started = clock::now();
    keep_running(
        move || {
            let runs = counted.clone();
            async move {
                let run = runs.fetch_add(1, Ordering::SeqCst);
                clock::sleep(Duration::from_millis(1)).await;
                match run {
                    0 => panic!("one bad row"),
                    1 => panic!("row {}", 2),
                    2 => panic_any(7_u8),
                    _ => {}
                }
            }
        },
        hearing,
    )
    .await;
    assert_eq!(runs.load(Ordering::SeqCst), 4);
    assert_eq!(waits(&heard), [1, 2, 4]);
    let heard = heard.lock().unwrap();
    let said: Vec<String> = heard.iter().map(|each| each.reason.to_string()).collect();
    assert_eq!(said, ["one bad row", "row 2", "a panic without words"]);
    assert_eq!(heard[2].in_a_row, 3);
    assert!(clock::now() - started >= Duration::from_secs(7));
}

#[tokio::test(start_paused = true)]
async fn spec_keptjob_001_a_crash_before_the_first_wait_starts_again() {
    let (heard, hearing) = hears();
    let mut runs = 0;
    keep_running(
        move || {
            runs += 1;
            assert!(runs > 1, "making it crashed");
            std::future::ready(())
        },
        hearing,
    )
    .await;
    assert_eq!(waits(&heard), [1]);
}

#[tokio::test(start_paused = true)]
async fn spec_keptjob_002_a_healthy_run_forgets_earlier_crashes() {
    let runs = Arc::new(AtomicU32::new(0));
    let (heard, hearing) = hears();
    keep_running(
        move || {
            let runs = runs.clone();
            async move {
                match runs.fetch_add(1, Ordering::SeqCst) {
                    0 | 1 => panic!("at once"),
                    2 => {
                        clock::sleep(LONGEST_WAIT).await;
                        panic!("after a healthy run");
                    }
                    _ => {}
                }
            }
        },
        hearing,
    )
    .await;
    assert_eq!(waits(&heard), [1, 2, 1]);
}

#[tokio::test(start_paused = true)]
async fn spec_keptjob_004_an_error_is_tried_again_until_it_works() {
    let (heard, hearing) = hears();
    let mut tries = 0;
    let done = until_done(
        || {
            tries += 1;
            let answer = if tries < 4 { Err(tries) } else { Ok("done") };
            async move { answer }
        },
        hearing,
    )
    .await;
    assert_eq!(done, "done");
    assert_eq!(tries, 4);
    assert_eq!(waits(&heard), [1, 2, 4]);
    assert_eq!(heard.lock().unwrap()[1].reason, 2);
}
