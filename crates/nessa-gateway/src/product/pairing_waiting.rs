use std::future::Future;
use std::time::Duration;

use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WaitingRefusal {
    Stop,
    Retry,
}

/// The first retry after a passing failure waits this long; each failure in a
/// row doubles the wait, up to [`PAIRING_WAITING_RETRY_CAP`]. A good read
/// starts again from here.
pub(super) const PAIRING_WAITING_RETRY: Duration = Duration::from_secs(1);
pub(super) const PAIRING_WAITING_RETRY_CAP: Duration = Duration::from_secs(30);

/// How long to wait after `failures` (at least one) passing failures in a row.
pub(super) fn retry_wait(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1).min(16);
    PAIRING_WAITING_RETRY
        .saturating_mul(1 << doublings)
        .min(PAIRING_WAITING_RETRY_CAP)
}

pub(super) async fn forward_snapshots<T, Read, ReadFuture, Emit, EmitFuture>(
    mut changes: watch::Receiver<u64>,
    mut read: Read,
    mut emit: Emit,
    until_expiry: impl Fn(u64) -> Duration,
) where
    Read: FnMut() -> ReadFuture,
    ReadFuture: Future<Output = Result<(T, Option<u64>), WaitingRefusal>>,
    Emit: FnMut(T, u64) -> EmitFuture,
    EmitFuture: Future<Output = bool>,
{
    let mut failures: u32 = 0;
    loop {
        let generation = *changes.borrow_and_update();
        let wake = match read().await {
            Ok((payload, expires)) => {
                failures = 0;
                if !emit(payload, generation).await {
                    return;
                }
                expires.map(&until_expiry)
            }
            Err(WaitingRefusal::Stop) => return,
            Err(WaitingRefusal::Retry) => {
                failures = failures.saturating_add(1);
                Some(retry_wait(failures))
            }
        };
        tokio::select! {
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            () = nessa_timer::clock::sleep(wake.unwrap_or(Duration::MAX)), if wake.is_some() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use super::*;

    type Reads = Arc<Mutex<VecDeque<Result<(&'static str, Option<u64>), WaitingRefusal>>>>;

    fn reads(
        script: impl IntoIterator<Item = Result<(&'static str, Option<u64>), WaitingRefusal>>,
    ) -> Reads {
        Arc::new(Mutex::new(script.into_iter().collect()))
    }

    async fn run(script: Reads, changes: watch::Receiver<u64>) -> Vec<(&'static str, u64)> {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let emitted = Arc::clone(&sent);
        forward_snapshots(
            changes,
            move || {
                let next = script
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(Err(WaitingRefusal::Stop));
                async move { next }
            },
            move |payload, generation| {
                emitted.lock().unwrap().push((payload, generation));
                async { true }
            },
            |_| Duration::from_secs(60),
        )
        .await;
        let sent = sent.lock().unwrap().clone();
        sent
    }

    #[tokio::test(start_paused = true)]
    async fn spec_ndev_057_a_transient_read_failure_is_retried_and_the_stream_goes_on() {
        let (_tell, changes) = watch::channel(0);
        let script = reads([
            Ok(("first", Some(0))),
            Err(WaitingRefusal::Retry),
            Err(WaitingRefusal::Retry),
            Ok(("after two retries", Some(0))),
        ]);
        let started = tokio::time::Instant::now();
        let sent = run(script, changes.clone()).await;
        assert_eq!(sent, vec![("first", 0), ("after two retries", 0)]);
        assert!(started.elapsed() >= Duration::from_secs(60) + 2 * PAIRING_WAITING_RETRY);
    }

    #[test]
    fn spec_ndev_061_failures_in_a_row_wait_longer_up_to_the_cap() {
        let waits: Vec<_> = (1..=8).map(|n| retry_wait(n).as_secs()).collect();
        assert_eq!(waits, vec![1, 2, 4, 8, 16, 30, 30, 30]);
        assert_eq!(retry_wait(u32::MAX), PAIRING_WAITING_RETRY_CAP);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_ndev_061_a_good_read_starts_the_wait_again_from_one_second() {
        let (_tell, changes) = watch::channel(0);
        let script = reads([
            Err(WaitingRefusal::Retry),
            Err(WaitingRefusal::Retry),
            Err(WaitingRefusal::Retry),
            Ok(("recovered", Some(0))),
            Err(WaitingRefusal::Retry),
            Ok(("again", Some(0))),
        ]);
        let started = tokio::time::Instant::now();
        let sent = run(script, changes).await;
        assert_eq!(sent, vec![("recovered", 0), ("again", 0)]);
        // 1 + 2 + 4 seconds of retries, the 60 s expiry wake, then 1 s again
        // (the failure after the good read waits a second, not eight), and the
        // last expiry wake before the script runs out and stops the stream.
        assert_eq!(
            started.elapsed(),
            Duration::from_secs(1 + 2 + 4 + 60 + 1 + 60)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn spec_ndev_057_a_permission_refusal_stops_the_stream() {
        let (_tell, changes) = watch::channel(0);
        let script = reads([
            Ok(("first", Some(0))),
            Err(WaitingRefusal::Stop),
            Ok(("never", None)),
        ]);
        let left = Arc::clone(&script);
        let sent = run(script, changes).await;
        assert_eq!(sent, vec![("first", 0)]);
        assert_eq!(left.lock().unwrap().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_ndev_057_a_closed_connection_stops_the_stream() {
        let (_tell, changes) = watch::channel(0);
        let script = reads([Ok(("first", None)), Ok(("second", None))]);
        let left = Arc::clone(&script);
        forward_snapshots(
            changes,
            move || {
                let next = script.lock().unwrap().pop_front().unwrap();
                async move { next }
            },
            |_, _| async { false },
            |_| Duration::from_secs(60),
        )
        .await;
        assert_eq!(left.lock().unwrap().len(), 1);
    }
}
