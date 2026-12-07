use super::*;
use nessa_sync::replication::domain::Id;

fn worker(accepted: bool) -> GrantLiveWorker {
    let (requests, _) = mpsc::sync_channel(1);
    let (_, replies) = mpsc::sync_channel(1);
    GrantLiveWorker {
        stop: ReadStop::new(),
        requests,
        replies,
        armed: false,
        accepted,
    }
}

#[test]
fn transport_outage_releases_product_until_new_live_acceptance() {
    let id = |value: &str| Id::new(value).unwrap();
    let mut schedule = GrantLiveSchedule {
        selection: GrantLiveSelection {
            scope: Scope::new(
                id("receiver"),
                id("origin"),
                id("chat"),
                id("incarnation"),
                id("schema"),
                id("epoch"),
            ),
            lifetime: ReadStop::new(),
        },
        worker: Some(worker(true)),
        retry_at_ms: None,
        blocked: None,
    };
    assert!(schedule.owns("chat"));
    schedule.finish_attempt(ReadFailure::Unreachable, 100);
    assert!(!schedule.owns("chat"));
    assert_eq!(schedule.retry_at_ms, Some(600));

    schedule.worker = Some(worker(false));
    assert!(!schedule.owns("chat"));
    schedule.worker = Some(worker(true));
    assert!(schedule.owns("chat"));
    schedule.finish_attempt(ReadFailure::Refused, 600);
    assert!(schedule.owns("chat"));
    assert_eq!(schedule.blocked, Some(ReadFailure::Refused));
    assert_eq!(schedule.retry_at_ms, None);
}
