use std::future::Future;
use std::time::Duration;

use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WaitingRefusal {
    Stop,
    Retry,
}

pub(super) const PAIRING_WAITING_RETRY: Duration = Duration::from_secs(1);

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
    loop {
        let generation = *changes.borrow_and_update();
        let wake = match read().await {
            Ok((payload, expires)) => {
                if !emit(payload, generation).await {
                    return;
                }
                expires.map(&until_expiry)
            }
            Err(WaitingRefusal::Stop) => return,
            Err(WaitingRefusal::Retry) => Some(PAIRING_WAITING_RETRY),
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
