//! The poller's cadence: each wait after a cycle, from its pace, its
//! failures in a row, and one draw of entropy. And the status answer a stop
//! does not drop once the worker has committed an ending, which the audit
//! then records instead of continuing into a read.
use super::super::audit::DurablePeerAudit;
use super::*;
use crate::application::{
    CacheState, PeerAudit, PeerAuditFuture, PeerAuditRecord, PeerAuditUnavailable,
    PeerConnectFuture, PeerConnector, PeerState,
};
use crate::infrastructure::{PeerRecords, AUDIT_DEADLINE};
use futures_util::FutureExt;
use nessa_auth::application::pairing::{GatewayKeyStore, PrivateKeyMaterial, PrivateStateError};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{
    pairing::{
        AttemptId, AttemptOutcome, ConsentClass, ConsentIntentId, DisclosedConsent, InvitationId,
        PublicIntent, TerminalCause,
    },
    AudienceId, OrganizationId, Resource, ResourceId,
};
use nessa_auth::domain::{CredentialId, PrincipalId};
use nessa_protocol::pairing::wire::NativePairingStatus;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

const POLICY: PollPolicy = PollPolicy {
    interval: Duration::from_secs(30),
    backoff_cap: Duration::from_secs(15 * 60),
    read_budget: Duration::from_secs(60),
    reads_at_once: 4,
};
/// The draws that give the shortest, the middle and the longest spread.
const LOW: u32 = 0;
const MIDDLE: u32 = 200;
const HIGH: u32 = 400;

#[test]
fn only_a_synced_focused_follow_gets_one_short_retry_on_transport_loss() {
    let focus = || Some(public_intent());
    let lost = Unread::Read(ReadFailure::Unreachable);
    let first = lost.retry_pace(Some(SyncState::Synced), focus);
    assert_eq!(first, Pace::Reconnect(public_intent()));
    assert_eq!(
        next_wait(&POLICY, first, 8, MIDDLE, false),
        (Duration::from_millis(250), 0)
    );
    for state in [Some(SyncState::Unreachable), None] {
        assert_eq!(lost.retry_pace(state, focus), Pace::Unreachable);
    }
    assert_eq!(
        lost.retry_pace(Some(SyncState::Synced), || None),
        Pace::Failed
    );
    for why in [
        Unread::Read(ReadFailure::Refused),
        Unread::Read(ReadFailure::Quota),
        Unread::Read(ReadFailure::CacheUncertain),
        Unread::Status(NativeClientError::Refused),
        Unread::Status(NativeClientError::Handshake(
            PairingCryptoError::InvalidContext,
        )),
    ] {
        for state in [Some(SyncState::Synced), Some(SyncState::Unreachable)] {
            assert_eq!(why.retry_pace(state, focus), Pace::Failed);
        }
    }
    for failed_status in [
        NativeClientError::Io(ErrorKind::ConnectionRefused),
        NativeClientError::Handshake(PairingCryptoError::InvalidProof),
    ] {
        assert_eq!(
            Unread::Status(failed_status).retry_pace(Some(SyncState::Unreachable), focus),
            Pace::StatusUnreachable
        );
    }
}

#[test]
fn a_focused_peer_retries_early_without_spending_its_original_retry() {
    let dropped_at = 10_000;
    for (draw, early_wait, original_wait) in
        [(LOW, 200, 3_000), (MIDDLE, 250, 3_750), (HIGH, 300, 4_500)]
    {
        let mut due = Due::new(dropped_at);
        let original_at = dropped_at + original_wait;
        due.reschedule(
            &POLICY,
            dropped_at,
            Pace::Reconnect(public_intent()),
            || draw,
        );
        let attempt_at = due.at;
        assert_eq!(attempt_at, dropped_at + early_wait);
        let early = due.start(attempt_at).unwrap();
        assert_eq!(early.original_at, original_at);

        for (miss, finished_at) in [
            (Pace::Unreachable, attempt_at + 100),
            (Pace::ProbeDeferred, original_at),
        ] {
            let mut due = Due::new(dropped_at);
            due.reschedule(
                &POLICY,
                dropped_at,
                Pace::Reconnect(public_intent()),
                || draw,
            );
            assert!(due.start(attempt_at).is_some());
            due.reschedule(&POLICY, finished_at, miss, || {
                panic!("keeps the original jitter")
            });
            assert_eq!((due.at, due.failures), (original_at, 0));
            assert!(due.start(original_at).is_none());

            due.reschedule(&POLICY, original_at, Pace::Unreachable, || MIDDLE);
            assert_eq!((due.at, due.failures), (original_at + 60_000, 1));
            due.reschedule(&POLICY, due.at, Pace::Unreachable, || MIDDLE);
            assert_eq!((due.at, due.failures), (original_at + 180_000, 2));
        }
    }
}

#[test]
fn a_pinned_status_miss_spreads_bounded_probes_until_the_original_retry() {
    let unreachable = Some(SyncState::Unreachable);
    let missed_probe = Unread::Status(NativeClientError::Handshake(
        PairingCryptoError::InvalidProof,
    ))
    .retry_pace(unreachable, || None);

    for (draw, first, spacing, original) in [
        (LOW, 200, 500, 3_000),
        (MIDDLE, 250, 625, 3_750),
        (HIGH, 300, 750, 4_500),
    ] {
        let dropped_at = 10_000;
        let mut due = Due::new(dropped_at);
        due.reschedule(
            &POLICY,
            dropped_at,
            Pace::Reconnect(public_intent()),
            || draw,
        );
        for attempt in 0..6 {
            let at = dropped_at + first + attempt * spacing;
            assert_eq!(due.at, at, "pinned status attempt {}", attempt + 1);
            let early = due.start(at).unwrap();
            assert_eq!(early.original_at, dropped_at + original);
            assert_eq!(early.intent, public_intent());
            due.reschedule(&POLICY, at, missed_probe, || {
                panic!("reuses the original jitter")
            });
            assert_eq!(due.failures, 0);
        }
        assert_eq!(due.at, dropped_at + original);
        assert!(due.start(due.at).is_none());
        due.reschedule(&POLICY, due.at, missed_probe, || MIDDLE);
        assert_eq!((due.at, due.failures), (dropped_at + original + 60_000, 1));
    }
}

#[test]
fn a_slow_miss_gets_spacing_from_completion_and_cannot_push_out_the_original_retry() {
    let missed_probe = Unread::Status(NativeClientError::Io(ErrorKind::ConnectionRefused))
        .retry_pace(Some(SyncState::Unreachable), || None);
    let mut due = Due::new(0);
    due.reschedule(&POLICY, 0, Pace::Reconnect(public_intent()), || MIDDLE);
    assert_eq!(due.start(250).unwrap().original_at, 3_750);
    due.reschedule(&POLICY, 1_100, missed_probe, || {
        panic!("reuses the original jitter")
    });
    assert_eq!(due.at, 1_725);
    assert_eq!(due.start(due.at).unwrap().original_at, 3_750);
    due.reschedule(&POLICY, 3_300, missed_probe, || {
        panic!("keeps the original jitter")
    });
    assert_eq!(due.at, 3_750);
    assert!(due.start(due.at).is_none());
}

#[test]
fn closing_focus_during_a_retry_series_keeps_only_the_original_retry() {
    let mut due = Due::new(0);
    due.reschedule(&POLICY, 0, Pace::Reconnect(public_intent()), || MIDDLE);
    assert!(due.start(250).is_some());
    due.reschedule(&POLICY, 250, Pace::StatusUnreachable, || MIDDLE);
    assert_eq!(due.at, 875);
    assert!(due.start(due.at).is_some());
    due.reschedule(&POLICY, 875, Pace::ProbeDeferred, || {
        panic!("keeps the original jitter")
    });
    assert_eq!((due.at, due.failures), (3_750, 0));
    assert!(due.start(due.at).is_none());
}

#[test]
fn a_finished_early_attempt_uses_the_regular_cadence() {
    for (outcome, wait, failures) in [
        (Pace::Settled, 30_000, 0),
        (Pace::Waiting, 3_750, 0),
        (Pace::Failed, 60_000, 1),
        (Pace::Replaced, 0, 0),
    ] {
        let mut due = Due::new(0);
        due.reschedule(&POLICY, 0, Pace::Reconnect(public_intent()), || MIDDLE);
        assert!(due.start(250).is_some());
        due.reschedule(&POLICY, 500, outcome, || MIDDLE);
        assert_eq!((due.at, due.failures), (500 + wait, failures));
        assert!(due.start(due.at).is_none());
    }
}

#[test]
fn a_peer_first_admitted_at_the_original_due_time_gets_the_regular_attempt() {
    let mut due = Due::new(0);
    due.reschedule(&POLICY, 0, Pace::Reconnect(public_intent()), || MIDDLE);
    assert!(due.start(3_750).is_none());
    due.reschedule(&POLICY, 3_750, Pace::Unreachable, || MIDDLE);
    assert_eq!((due.at, due.failures), (63_750, 1));

    let capped = PollPolicy {
        backoff_cap: Duration::from_millis(100),
        ..POLICY
    };
    let mut due = Due::new(0);
    due.reschedule(&capped, 0, Pace::Reconnect(public_intent()), || MIDDLE);
    assert_eq!(due.at, 100);
    assert!(due.start(100).is_none());
}

#[tokio::test]
async fn an_early_status_handshake_can_close_or_stall_without_spending_the_original_retry() {
    for reply in [ProbeReply::Closed, ProbeReply::Stalled] {
        early_status_reply(reply).await;
    }
}

#[tokio::test]
async fn a_later_retry_time_does_not_interrupt_pinned_status_on_an_earlier_probe() {
    early_status_reply(ProbeReply::SlowStatus).await;
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ProbeReply {
    Closed,
    Stalled,
    SlowStatus,
}

async fn early_status_reply(reply: ProbeReply) {
    use nessa_auth::adapters::pairing::NativeTransport;
    use nessa_protocol::pairing::{
        wire::{decode_request, encode_status, NativePairingRequest},
        DevicePairingStatus, EnrollmentChannel,
    };
    use tokio::io::AsyncReadExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let clock = Arc::new(Manual(AtomicU64::new(250)));
    let root = tempfile::tempdir().unwrap();
    let storage = root.path().join("gateway");
    let peers = std::path::Path::new("peers");
    nessa_local_storage::create_directory(&storage).unwrap();
    nessa_local_storage::create_directory_beneath(&storage, peers).unwrap();
    let wall = Arc::new(Ticks(AtomicU64::new(1)));
    let records = Arc::new(
        PeerRecords::open(
            &storage,
            peers,
            Arc::new(SavedKey),
            AudienceId::new("gateway").unwrap(),
            wall.clone(),
        )
        .unwrap(),
    );
    let peer =
        NativeIdentity::restore(PrivateKeyMaterial::new(zeroize::Zeroizing::new([8; 32]))).unwrap();
    let slot = records.enrolling(address, None);
    let intent = public_intent();
    slot.save_pending(&saved_key(), &peer.public_spki(), intent, None)
        .unwrap();
    slot.save_credential(
        &CredentialId::new("credential").unwrap(),
        &ResourceId::new("receiver").unwrap(),
        intent,
    )
    .unwrap();
    let [PeerEntry::Readable(record)] = <[PeerEntry; 1]>::try_from(records.list().unwrap())
        .ok()
        .unwrap()
    else {
        panic!("expected a readable active peer");
    };
    let entropy: EnrollmentEntropySource =
        Arc::new(|| Box::new(nessa_auth::adapters::pairing::OsEntropy));
    let (_stop, stopped) = watch::channel(false);
    let shared = Shared {
        commands: Arc::new(PeerCommands::new(
            records,
            clock.clone(),
            Arc::new(FollowEvidence::default()),
            Arc::new(crate::infrastructure::TcpPeerConnector),
            entropy.clone(),
        )),
        inputs: PollInputs {
            policy: POLICY,
            wall,
            entropy,
            transcript_advanced: None,
        },
        stopped,
    };
    let mut due = Due::new(0);
    due.reschedule(&POLICY, 0, Pace::Reconnect(intent), || MIDDLE);
    let early = due.start(clock.0.load(Ordering::SeqCst)).unwrap();
    let cycle = CycleStop::new();

    let (advance, advanced) = tokio::sync::oneshot::channel();
    let server = async {
        let (mut socket, _) = listener.accept().await.unwrap();
        match reply {
            ProbeReply::Closed => {}
            ProbeReply::Stalled => {
                socket.read_u8().await.unwrap();
                clock.0.store(early.original_at, Ordering::SeqCst);
                let _ = advanced.await;
            }
            ProbeReply::SlowStatus => {
                let socket = socket.into_std().unwrap();
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let (entered, entered_status) = tokio::sync::oneshot::channel();
                let (resume, send_status) = std::sync::mpsc::channel();
                let worker = tokio::task::spawn_blocking(move || {
                    let mut channel =
                        EnrollmentChannel::new(NativeTransport::accept(socket, &peer).unwrap());
                    let request = decode_request(&channel.receive_envelope().unwrap()).unwrap();
                    assert!(
                        matches!(request, NativePairingRequest::Status(found) if found == intent)
                    );
                    entered.send(()).unwrap();
                    send_status.recv_timeout(Duration::from_secs(3)).unwrap();
                    channel
                        .send_envelope(
                            &encode_status(intent, &DevicePairingStatus::Pending).unwrap(),
                        )
                        .unwrap();
                });
                entered_status.await.unwrap();
                clock.0.store(1_500, Ordering::SeqCst);
                tokio::time::sleep(WAKE_TICK * 2).await;
                resume.send(()).unwrap();
                worker.await.unwrap();
            }
        }
    };
    let status = async {
        let mut changes = Vec::new();
        let result = shared
            .status(&record, &cycle, &mut changes, Some(early))
            .await;
        let _ = advance.send(());
        assert!(changes.is_empty());
        result
    };
    let (_, status) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(server, status)
    })
    .await
    .expect("early status and its worker close");
    let pace = match (reply, status) {
        (ProbeReply::Stalled, Some(Err(Unread::ProbeExpired))) => Pace::ProbeDeferred,
        (
            ProbeReply::Closed,
            Some(Err(
                why
                @ Unread::Status(NativeClientError::Handshake(PairingCryptoError::InvalidProof)),
            )),
        ) => why.retry_pace(Some(SyncState::Unreachable), || None),
        (ProbeReply::SlowStatus, Some(Ok(Status::Waiting))) => return,
        _ => panic!("expected the scripted status outcome"),
    };
    due.reschedule(&POLICY, clock.0.load(Ordering::SeqCst), pace, || {
        panic!("keeps the original jitter")
    });
    if reply == ProbeReply::Closed {
        assert_eq!(due.at, 875);
        assert_eq!(due.start(due.at).unwrap().original_at, early.original_at);
    } else {
        assert_eq!(due.at, early.original_at);
        assert!(due.start(early.original_at).is_none());
    }
}

fn saved_key() -> PrivateKeyMaterial {
    PrivateKeyMaterial::new(zeroize::Zeroizing::new([9; 32]))
}

struct SavedKey;
impl GatewayKeyStore for SavedKey {
    fn restore_gateway_key(
        &self,
        _: &AudienceId,
        _: &dyn Clock,
    ) -> Result<Option<PrivateKeyMaterial>, PrivateStateError> {
        Ok(Some(saved_key()))
    }
    fn save_gateway_key(
        &self,
        _: &PrivateKeyMaterial,
        _: &AudienceId,
        _: &dyn Clock,
    ) -> Result<(), PrivateStateError> {
        Err(PrivateStateError::Unavailable)
    }
}

#[test]
fn a_settled_or_waiting_peer_waits_the_interval_and_clears_its_failures() {
    assert_eq!(
        next_wait(&POLICY, Pace::Settled, 5, MIDDLE, false),
        (POLICY.interval, 0)
    );
    assert_eq!(
        next_wait(&POLICY, Pace::Waiting, 5, MIDDLE, true),
        (POLICY.interval, 0)
    );
}

/// A read in flight lists a new peer before its owner has approved it.
/// That first pending status is read again soon, so the approval is not
/// stuck behind the interval. A peer that is still pending then waits it.
#[test]
fn a_peer_seen_pending_is_read_again_soon_and_then_waits_the_interval() {
    assert_eq!(
        next_wait(&POLICY, Pace::Waiting, 5, MIDDLE, false),
        (POLICY.interval / 8, 0)
    );
    assert_eq!(
        next_wait(&POLICY, Pace::Waiting, 0, MIDDLE, true),
        (POLICY.interval, 0)
    );
}

#[test]
fn an_incomplete_read_continues_soon_and_a_stopped_one_keeps_its_failures() {
    assert_eq!(
        next_wait(&POLICY, Pace::Continue, 3, MIDDLE, false),
        (POLICY.interval / 8, 0)
    );
    assert_eq!(
        next_wait(&POLICY, Pace::Stopped, 3, MIDDLE, false),
        (POLICY.interval / 8, 3)
    );
}

#[test]
fn failures_double_the_wait_up_to_the_cap() {
    let mut failures = 0;
    let mut waits = Vec::new();
    for _ in 0..8 {
        let (wait, after) = next_wait(&POLICY, Pace::Failed, failures, MIDDLE, false);
        assert_eq!(after, failures + 1);
        failures = after;
        waits.push(wait.as_secs());
    }
    assert_eq!(waits, [60, 120, 240, 480, 900, 900, 900, 900]);
    // Failures saturate rather than overflow the shift.
    assert_eq!(
        next_wait(&POLICY, Pace::Failed, u32::MAX, MIDDLE, false),
        (POLICY.backoff_cap, u32::MAX)
    );
}

#[test]
fn jitter_spreads_a_wait_over_80_to_120_percent_and_the_cap_still_holds() {
    let low = next_wait(&POLICY, Pace::Settled, 0, LOW, false).0;
    let high = next_wait(&POLICY, Pace::Settled, 0, HIGH, false).0;
    assert_eq!(low, Duration::from_secs(24));
    assert_eq!(high, Duration::from_secs(36));
    // Draws wrap rather than leave the range.
    assert_eq!(
        next_wait(&POLICY, Pace::Settled, 0, HIGH + 401, false).0,
        high
    );
    for draw in [LOW, MIDDLE, HIGH, u32::MAX] {
        for failures in 0..12 {
            let (wait, _) = next_wait(&POLICY, Pace::Failed, failures, draw, false);
            assert!(wait <= POLICY.backoff_cap, "{wait:?} after {failures}");
        }
    }
    // At the cap, the longest spread is held to it.
    assert_eq!(
        next_wait(&POLICY, Pace::Failed, 10, HIGH, false).0,
        POLICY.backoff_cap
    );
    assert_eq!(
        next_wait(&POLICY, Pace::Failed, 10, LOW, false).0,
        POLICY.backoff_cap.mul_f64(0.8)
    );
}

#[test]
fn the_poller_wakes_for_the_soonest_peer_due_and_within_the_interval() {
    let interval = POLICY.interval.as_millis() as u64;
    assert_eq!(
        next_wake(true, [5_000, 3_000].into_iter(), 1_000, POLICY.interval),
        3_000
    );
    assert_eq!(
        next_wake(true, std::iter::empty(), 1_000, POLICY.interval),
        1_000 + interval
    );
    // A peer already past due is read at once.
    assert_eq!(
        next_wake(true, [500].into_iter(), 1_000, POLICY.interval),
        500
    );
}

#[test]
fn records_that_cannot_be_listed_wait_the_interval_not_a_due_already_past() {
    let interval = POLICY.interval.as_millis() as u64;
    assert_eq!(
        next_wake(false, [500].into_iter(), 1_000, POLICY.interval),
        1_000 + interval
    );
}

#[test]
fn a_read_in_flight_wakes_within_a_tick_and_an_idle_poller_waits_its_schedule() {
    assert!(look_again_soon(true, true, 0));
    assert!(look_again_soon(true, true, 30_000));
    // Due, and not started: look again, rather than spin on the same listing.
    assert!(look_again_soon(true, false, 0));
    // Nothing running, and the next peer is in the future: wait that out.
    assert!(!look_again_soon(true, false, 30_000));
    // A list that failed waits the interval, whether or not a read is in flight.
    assert!(!look_again_soon(false, true, 0));
    assert!(!look_again_soon(false, false, 30_000));
}

/// A wake while a read runs is every tick. The directory is scanned when the
/// records change, or once an interval has passed.
#[test]
fn a_schedule_of_no_places_still_reads_one() {
    assert_eq!(read_places(0), 1);
    assert_eq!(read_places(1), 1);
    assert_eq!(read_places(READS_AT_ONCE), READS_AT_ONCE);
}

/// One more cycle than the queue was sized for does not fit beside the
/// owner headroom. A schedule that asks for it runs [`READS_AT_ONCE`].
#[test]
fn a_schedule_past_the_audit_bound_reads_only_that_many() {
    let asked = READS_AT_ONCE + 1;
    assert!(
        asked * RECORDS_PER_CYCLE + AUDIT_HEADROOM > AUDIT_QUEUE,
        "one more cycle no longer overflows the audit queue"
    );
    assert_eq!(read_places(asked), READS_AT_ONCE);
    assert!(read_places(asked) * RECORDS_PER_CYCLE + AUDIT_HEADROOM <= AUDIT_QUEUE);
}

#[test]
fn a_running_read_lists_when_the_records_change_or_the_interval_passes() {
    let interval = POLICY.interval.as_millis() as u64;
    assert!(!list_peers(false, 0, interval));
    assert!(!list_peers(false, interval - 1, interval));
    assert!(list_peers(false, interval, interval));
    assert!(list_peers(true, 0, interval));
}

#[test]
fn a_failing_entropy_source_draws_the_middle() {
    struct Failing;
    impl nessa_auth::adapters::pairing::RngCore for Failing {
        fn next_u32(&mut self) -> u32 {
            0
        }
        fn next_u64(&mut self) -> u64 {
            0
        }
        fn fill_bytes(&mut self, _: &mut [u8]) {}
        fn try_fill_bytes(
            &mut self,
            _: &mut [u8],
        ) -> Result<(), nessa_auth::adapters::pairing::rand::Error> {
            Err(nessa_auth::adapters::pairing::rand::Error::from(
                std::num::NonZeroU32::new(nessa_auth::adapters::pairing::rand::Error::CUSTOM_START)
                    .unwrap(),
            ))
        }
    }
    impl nessa_auth::adapters::pairing::CryptoRng for Failing {}
    let failing: EnrollmentEntropySource =
        Arc::new(|| Box::new(Failing) as Box<dyn super::super::commands::EnrollmentEntropy>);
    assert_eq!(draw(&failing), MIDDLE);
}

#[test]
fn a_status_change_is_named_by_the_transition_its_store_began() {
    let failed: Result<(Status, String), NativeClientError> =
        Err(NativeClientError::Io(std::io::ErrorKind::BrokenPipe));
    let ended: Result<(Status, String), NativeClientError> =
        Ok((Status::Ended, "terminal: denied".to_owned()));
    // The enrollment ended and its write then failed, whatever it left.
    assert_eq!(
        status_cause(Some(SlotTransition::Ended), Some(&failed)),
        Some(PollerCause::Ended { detail: None })
    );
    // The credential's save failed: still the approval it was.
    assert_eq!(
        status_cause(Some(SlotTransition::Approved), Some(&failed)),
        Some(PollerCause::Approved)
    );
    // No answer came back: an ending begun with nothing that names it.
    assert_eq!(
        status_cause(Some(SlotTransition::Ended), None),
        Some(PollerCause::Ended { detail: None })
    );
    assert_eq!(
        status_cause(Some(SlotTransition::Ended), Some(&ended)),
        Some(PollerCause::Ended {
            detail: Some("terminal: denied".to_owned())
        })
    );
    // A status that began no transition changed nothing.
    assert_eq!(status_cause(None, Some(&ended)), None);
    assert_eq!(status_cause(None, Some(&failed)), None);
}

#[test]
fn a_full_cache_is_listed_quota_and_a_read_that_saved_nothing_unreachable() {
    assert_eq!(
        sync_state(&Unread::Read(ReadFailure::Quota)),
        SyncState::Quota
    );
    assert_eq!(
        sync_state(&Unread::Read(ReadFailure::Unreachable)),
        SyncState::Unreachable
    );
    assert_eq!(
        sync_state(&Unread::Read(ReadFailure::Cache)),
        SyncState::Failed
    );
}

/// Issue #266, R3: a peer is `away` only when its relay said it is not
/// registered there, on the status dial or on the read; a relay's
/// `NoAnswer`, a busy peer, stays `unreachable`.
#[test]
fn a_peer_whose_relay_says_it_is_offline_is_listed_away() {
    assert_eq!(sync_state(&Unread::Away), SyncState::Away);
    assert_eq!(
        sync_state(&Unread::Read(ReadFailure::Away)),
        SyncState::Away
    );
    for (refusal, away) in [
        (RelayRefusal::Offline, true),
        (RelayRefusal::NoAnswer, false),
    ] {
        let asked = AskedStatus::dial_failed(refusal.into());
        assert_eq!(asked.away, away, "{refusal:?}");
        assert!(matches!(
            asked.status,
            Some(Err(NativeClientError::Io(
                std::io::ErrorKind::ConnectionRefused
            )))
        ));
    }
    assert!(!AskedStatus::dial_failed(std::io::ErrorKind::TimedOut.into()).away);
}

/// A stop that wins after the status worker has passed its commit point, and
/// before the reply is taken, still keeps that reply's cause on
/// [`AskedStatus`]. The worker blocks until [`asked_status`] has chosen the
/// stop and runs its settle, so the stop wins by the handshake, with no timer
/// deciding the order. Both stops the wait races — the poller's own, and the
/// cycle an owner command stops — take that path, for a denial, a revocation,
/// and an unclaimed attempt.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_after_an_ended_transition_commits_keeps_the_status_cause() {
    let cases = [
        (
            NativePairingStatus::Terminal {
                consent: Box::new(disclosed()),
                cause: TerminalCause::Denied,
            },
            "terminal: denied",
        ),
        (
            NativePairingStatus::Terminal {
                consent: Box::new(disclosed()),
                cause: TerminalCause::CredentialRevoked,
            },
            "terminal: credential_revoked",
        ),
        (
            NativePairingStatus::Unclaimed {
                public: public_intent(),
                outcome: AttemptOutcome::Superseded,
                terminal: None,
            },
            "unclaimed: superseded",
        ),
    ];
    for (pairing, detail) in cases {
        for stop_via_poller in [true, false] {
            let asked = stop_during_status(pairing.clone(), stop_via_poller).await;
            assert!(
                asked.stopped,
                "the stop won while the reply was still pending ({detail}, poller={stop_via_poller})"
            );
            assert_eq!(
                status_cause(asked.transition, asked.status.as_ref()),
                Some(PollerCause::Ended {
                    detail: Some(detail.to_owned())
                }),
                "{detail}, poller={stop_via_poller}"
            );
        }
    }
}

/// The same handshake as the cause test: the stand-in is the status call
/// [`asked_status`] waits on, and it returns only after the stop has won.
async fn stop_during_status(pairing: NativePairingStatus, stop_via_poller: bool) -> AskedStatus {
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker = tokio::task::spawn_blocking(move || {
        entered_tx
            .send(())
            .expect("the wait is still observing the commit");
        // Long enough that a missed settle fails the test instead of
        // hanging the blocking pool. The success path is released at once.
        release_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("settle releases the reply");
        Ok(pairing)
    });
    let (stop_tx, mut stopped) = watch::channel(false);
    let (cycle_tx, cycle_rx) = tokio::sync::oneshot::channel();
    let settle = async move {
        release_tx
            .send(())
            .expect("the worker is waiting for the reply to be released");
    };
    let waiting = tokio::spawn(async move {
        asked_status(
            async move { worker.await.expect("the status worker finishes") },
            async move {
                let _ = cycle_rx.await;
            },
            &mut stopped,
            settle,
            || (Some(SlotTransition::Ended), Some(SlotOutcome::Landed)),
        )
        .await
    });
    entered_rx
        .await
        .expect("the worker commits before it returns the reply");
    // Hold the stop this iteration does not fire. Dropping the cycle's
    // sender would complete that wait, and the two stops would no longer
    // be distinct.
    let other_stop = if stop_via_poller {
        stop_tx.send(true).expect("the poller stop is signaled");
        Some(cycle_tx)
    } else {
        cycle_tx.send(()).expect("the cycle stop is signaled");
        None
    };
    let asked = tokio::time::timeout(Duration::from_secs(5), waiting)
        .await
        .expect("the stop settles the reply")
        .expect("the wait task finishes");
    drop(other_stop);
    asked
}

/// A stop after an ending has landed still records that ending's cause, and
/// the cycle's result is `None`, so it does not continue into a read.
#[test]
fn a_stopped_status_records_its_cause_and_does_not_read() {
    let address = "127.0.0.1:9".parse().unwrap();
    let before = PeerHolding {
        record: PeerState::Pending {
            address,
            relay: None,
        },
        cache: CacheState::Absent,
    };
    let after = PeerHolding {
        record: PeerState::Revoked {
            address,
            relay: None,
        },
        cache: CacheState::Absent,
    };
    let recorded = status_record(
        AskedStatus {
            status: Some(Ok((Status::Ended, "terminal: denied".to_owned()))),
            transition: Some(SlotTransition::Ended),
            landed: Some(SlotOutcome::Landed),
            stopped: true,
            away: false,
        },
        &before,
        &after,
    );
    assert_eq!(
        recorded.cause,
        Some(PollerCause::Ended {
            detail: Some("terminal: denied".to_owned())
        })
    );
    assert_eq!(recorded.outcome, Ok(()));
    assert!(recorded.answer.is_none());
}

fn public_intent() -> PublicIntent {
    PublicIntent::new(
        InvitationId::new([1; InvitationId::LENGTH]),
        AttemptId::new([2; AttemptId::LENGTH]),
        ConsentIntentId::new([3; ConsentIntentId::LENGTH]),
        1,
        600_000,
        ConsentClass::PeerRead,
    )
    .unwrap()
}

fn disclosed() -> DisclosedConsent {
    let public = public_intent();
    DisclosedConsent::with_grants(
        public,
        AudienceId::new("gateway").unwrap(),
        public
            .class()
            .grants(Resource::new(
                OrganizationId::new("org").unwrap(),
                ResourceId::new("gateway").unwrap(),
            ))
            .unwrap(),
    )
    .unwrap()
}

/// A status step's outcome is the record's store's: a transition whose write
/// failed is refused whatever the status read said, and one that landed
/// succeeded though the status then failed.
#[test]
fn a_status_change_outcome_is_what_its_store_did() {
    assert_eq!(status_outcome(Some(SlotOutcome::Landed)), Ok(()));
    assert_eq!(
        status_outcome(Some(SlotOutcome::NotLanded)),
        Err("peer_unavailable")
    );
    // Begun and never returned: not confirmed.
    assert_eq!(status_outcome(None), Err("peer_unavailable"));
}

/// A read whose worker panics after it withdrew a conversation still reports
/// that conversation, so its withdrawal is audited; the read itself is a
/// cache failure.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_that_panics_still_reports_what_it_withdrew() {
    let (work, withdrawn) = spawn_read(|withdrawn| {
        withdrawn.push("withdrawn".to_owned());
        std::panic::resume_unwind(Box::new("the read failed part way"))
    });
    let joined = work.await;
    assert!(joined.as_ref().is_err_and(JoinError::is_panic));
    assert_eq!(
        read_ended(joined, &withdrawn),
        (Err(ReadFailure::Cache), vec!["withdrawn".to_owned()], false)
    );
}

/// Two cycles on the reset path each hand over [`RECORDS_PER_CYCLE`] records.
/// A queue of 64, the old depth, refuses that burst while the writer is
/// stalled on the first record. The queue the gateway builds holds every
/// cycle that can run at once plus the owner headroom, and keeps them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_queue_of_64_refuses_two_full_cycles_and_the_sized_queue_keeps_every_cycle_and_an_owner_record(
) {
    let two_cycles = 2 * RECORDS_PER_CYCLE;
    assert!(
        two_cycles > 64,
        "two full cycles no longer overflow the old queue of 64"
    );
    let burst = READS_AT_ONCE * RECORDS_PER_CYCLE + AUDIT_HEADROOM;
    assert!(burst <= AUDIT_QUEUE);
    assert!(
        refused_while_stalled(64, two_cycles).await > 0,
        "a queue of 64 accepted two full cycles"
    );
    assert_eq!(
        refused_while_stalled(AUDIT_QUEUE, burst).await,
        0,
        "a cycle or the owner record was refused while the writer was stalled"
    );
}

/// The writer has kept the first record and is stalled on the second, so
/// the rest of the cycle is still queued. Past [`AUDIT_DEADLINE`] the read
/// slot stays held, so a replacement cycle cannot enqueue another wave, and
/// the owner headroom still accepts a record. What is still queued plus
/// that wave is more than the queue. The first record's answer was already
/// taken, and waiting on it again would panic. A stop releases the slot
/// while the writer is still stalled, so shutdown can drain it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_slot_stays_until_queued_records_leave() {
    // The stalled record has been taken out of the queue, and the one
    // before it has been written.
    let still_queued = RECORDS_PER_CYCLE - 2;
    assert!(
        still_queued + READS_AT_ONCE * RECORDS_PER_CYCLE + AUDIT_HEADROOM > AUDIT_QUEUE,
        "a replacement wave no longer passes the owner headroom"
    );

    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("audit");
    nessa_local_storage::create_directory(&directory).unwrap();
    let stall = Stall::at(2);
    let release = Release(stall.clone());
    let clock = Arc::new(Manual(AtomicU64::new(0)));
    let audit = Arc::new(DurablePeerAudit::with_writer_hook(
        directory,
        Arc::new(Ticks(AtomicU64::new(1))),
        clock.clone(),
        AUDIT_QUEUE,
        stall.hook(),
    ));
    let commands = slot_commands(&root.path().join("gateway"), clock.clone(), audit.clone());
    let holding = PeerHolding {
        record: PeerState::Unknown,
        cache: CacheState::Unknown,
    };
    let mut records = Vec::new();
    for _ in 0..RECORDS_PER_CYCLE {
        records.push(commands.poller_changed(
            DeviceKey::new([7; 32]),
            PollerCause::Approved,
            holding.clone(),
            holding.clone(),
            Ok(()),
        ));
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        while !stall.reached.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the writer did not take the first record");

    let reads = Arc::new(Semaphore::new(1));
    let permit = reads.clone().try_acquire_owned().unwrap();
    let (stop, mut stopped) = watch::channel(false);
    let mut held = std::pin::pin!(async {
        commands.poller_kept(records, &mut stopped, None).await;
        drop(permit);
    });
    // The deadline is captured on the first poll, while the clock still
    // stands. The sleep is only so that poll happens before the jump.
    tokio::select! {
        biased;
        _ = &mut held => panic!("the cycle finished before the audit deadline"),
        () = tokio::time::sleep(WAKE_TICK / 2) => {}
    }
    clock
        .0
        .fetch_add(AUDIT_DEADLINE.as_millis() as u64, Ordering::SeqCst);
    tokio::select! {
        biased;
        _ = &mut held => panic!(
            "the read slot was freed at the audit deadline while records were still queued"
        ),
        () = tokio::time::sleep(2 * WAKE_TICK) => {}
    }
    assert!(
        reads.try_acquire().is_err(),
        "a replacement cycle could take the read slot"
    );
    for index in 0..AUDIT_HEADROOM {
        assert!(
            audit.record(owner_record()).now_or_never().is_none(),
            "owner record {index} was refused while the cycle still held its slot"
        );
    }

    stop.send_replace(true);
    tokio::time::timeout(Duration::from_secs(2), held)
        .await
        .expect("a stop left the read slot held");
    assert_eq!(
        reads.available_permits(),
        1,
        "a stop did not release the slot"
    );

    drop(release);
    assert!(
        tokio::time::timeout(
            Duration::from_secs(30),
            audit.drained(Duration::from_secs(20))
        )
        .await
        .is_ok(),
        "the writer did not finish"
    );
}

/// Past the audit deadline a stalled writer is still holding the queued
/// records. Stopping this peer's cycle hands those records back at once,
/// so the turn can be given up while the place stays reserved for them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_stop_hands_the_audit_wait_back() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("audit");
    nessa_local_storage::create_directory(&directory).unwrap();
    let stall = Stall::at(1);
    let release = Release(stall.clone());
    let clock = Arc::new(Manual(AtomicU64::new(0)));
    let audit = Arc::new(DurablePeerAudit::with_writer_hook(
        directory,
        Arc::new(Ticks(AtomicU64::new(1))),
        clock.clone(),
        AUDIT_QUEUE,
        stall.hook(),
    ));
    let commands = slot_commands(&root.path().join("gateway"), clock.clone(), audit);
    let holding = PeerHolding {
        record: PeerState::Unknown,
        cache: CacheState::Unknown,
    };
    let mut records = Vec::new();
    for _ in 0..2 {
        records.push(commands.poller_changed(
            DeviceKey::new([7; 32]),
            PollerCause::Approved,
            holding.clone(),
            holding.clone(),
            Ok(()),
        ));
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        while !stall.reached.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the writer did not stall");
    let cycle = super::super::commands::CycleStop::new();
    let (_stop, mut stopped) = watch::channel(false);
    let pending = {
        let mut kept =
            std::pin::pin!(commands.poller_kept(records, &mut stopped, Some(cycle.as_ref())));
        tokio::select! {
            biased;
            _ = &mut kept => panic!("the audit wait finished before the deadline"),
            () = tokio::time::sleep(WAKE_TICK / 2) => {}
        }
        clock
            .0
            .fetch_add(AUDIT_DEADLINE.as_millis() as u64, Ordering::SeqCst);
        cycle.stop();
        tokio::time::timeout(Duration::from_secs(2), kept)
            .await
            .expect("stopping the peer left its turn held for the audit")
    };
    assert!(
        !pending.is_empty(),
        "the stalled records were not handed back"
    );
    drop(release);
    assert!(
        tokio::time::timeout(
            Duration::from_secs(5),
            commands.poller_kept(pending, &mut stopped, None)
        )
        .await
        .is_ok(),
        "the handed-back records did not leave the queue"
    );
}

/// The first record is refused before the deadline. The second never
/// answers. The refusal has already completed its future; waiting on it
/// again panics and the cycle is rescheduled as a failure. The slot stays
/// for the record that is still unanswered, and a stop releases it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_audit_error_before_the_deadline_is_not_waited_on_again() {
    let root = tempfile::tempdir().unwrap();
    let clock = Arc::new(Manual(AtomicU64::new(0)));
    let commands = slot_commands(
        &root.path().join("gateway"),
        clock.clone(),
        Arc::new(RefusedThenPending::default()),
    );
    let holding = PeerHolding {
        record: PeerState::Unknown,
        cache: CacheState::Unknown,
    };
    let mut records = Vec::new();
    for _ in 0..2 {
        records.push(commands.poller_changed(
            DeviceKey::new([7; 32]),
            PollerCause::Approved,
            holding.clone(),
            holding.clone(),
            Ok(()),
        ));
    }
    let reads = Arc::new(Semaphore::new(1));
    let permit = reads.clone().try_acquire_owned().unwrap();
    let (stop, mut stopped) = watch::channel(false);
    let mut held = std::pin::pin!(async {
        commands.poller_kept(records, &mut stopped, None).await;
        drop(permit);
    });
    tokio::select! {
        biased;
        _ = &mut held => panic!("the cycle finished while a record was still unanswered"),
        () = tokio::time::sleep(WAKE_TICK / 2) => {}
    }
    clock
        .0
        .fetch_add(AUDIT_DEADLINE.as_millis() as u64, Ordering::SeqCst);
    tokio::select! {
        biased;
        _ = &mut held => panic!("the read slot was freed while a record was still unanswered"),
        () = tokio::time::sleep(2 * WAKE_TICK) => {}
    }
    assert!(
        reads.try_acquire().is_err(),
        "a replacement cycle could take the read slot"
    );
    stop.send_replace(true);
    tokio::time::timeout(Duration::from_secs(2), held)
        .await
        .expect("a stop left the read slot held");
    assert_eq!(
        reads.available_permits(),
        1,
        "a stop did not release the slot"
    );
}

/// The first poller record is refused at once. Later records never answer.
#[derive(Default)]
struct RefusedThenPending {
    calls: AtomicUsize,
}
impl PeerAudit for RefusedThenPending {
    fn record(&self, _: PeerAuditRecord) -> PeerAuditFuture<'static> {
        let first = self.calls.fetch_add(1, Ordering::SeqCst) == 0;
        Box::pin(async move {
            if first {
                Err(PeerAuditUnavailable)
            } else {
                std::future::pending().await
            }
        })
    }
}

/// How many of `count` records a stalled writer of `capacity` refuses.
/// The writer blocks on the first record, so the queue cannot drain.
async fn refused_while_stalled(capacity: usize, count: usize) -> usize {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("audit");
    nessa_local_storage::create_directory(&directory).unwrap();
    let stall = Stall::new();
    let release = Release(stall.clone());
    let audit = DurablePeerAudit::with_writer_hook(
        directory,
        Arc::new(Ticks(AtomicU64::new(1))),
        Arc::new(Manual(AtomicU64::new(0))),
        capacity,
        stall.hook(),
    );
    let queued: Vec<_> = (0..count).map(|_| audit.record(owner_record())).collect();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !stall.reached.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the writer did not take the first record");
    let mut refused = 0;
    for record in queued {
        if matches!(record.now_or_never(), Some(Err(PeerAuditUnavailable))) {
            refused += 1;
        }
    }
    drop(release);
    assert!(
        tokio::time::timeout(
            Duration::from_secs(30),
            audit.drained(Duration::from_secs(20))
        )
        .await
        .is_ok(),
        "the writer did not finish"
    );
    refused
}

/// Blocks the writer on one record's sequence until dropped.
struct Stall {
    at: u64,
    reached: AtomicBool,
    open: Mutex<bool>,
    opened: Condvar,
}
impl Stall {
    /// Block on the first record.
    fn new() -> Arc<Self> {
        Self::at(1)
    }
    fn at(sequence: u64) -> Arc<Self> {
        Arc::new(Self {
            at: sequence,
            reached: AtomicBool::new(false),
            open: Mutex::new(false),
            opened: Condvar::new(),
        })
    }
    fn hook(self: &Arc<Self>) -> Arc<dyn Fn(u64) + Send + Sync> {
        let stall = Arc::clone(self);
        Arc::new(move |sequence| {
            if sequence != stall.at {
                return;
            }
            stall.reached.store(true, Ordering::SeqCst);
            let mut open = stall.open.lock().unwrap();
            while !*open {
                open = stall.opened.wait(open).unwrap();
            }
        })
    }
}
struct Release(Arc<Stall>);
impl Drop for Release {
    fn drop(&mut self) {
        *self.0.open.lock().unwrap() = true;
        self.0.opened.notify_all();
    }
}
struct Ticks(AtomicU64);
impl Clock for Ticks {
    fn unix_milliseconds(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}
struct Manual(AtomicU64);
impl nessa_protocol::clock::Clock for Manual {
    fn elapsed_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
fn slot_commands(
    root: &std::path::Path,
    clock: Arc<dyn nessa_protocol::clock::Clock>,
    audit: Arc<dyn PeerAudit>,
) -> Arc<PeerCommands> {
    nessa_local_storage::create_directory(root).unwrap();
    nessa_local_storage::create_directory_beneath(root, std::path::Path::new("peers")).unwrap();
    let records = PeerRecords::open(
        root,
        std::path::Path::new("peers"),
        Arc::new(NoKey),
        AudienceId::new("gateway").unwrap(),
        Arc::new(Ticks(AtomicU64::new(1))),
    )
    .unwrap();
    Arc::new(PeerCommands::new(
        Arc::new(records),
        clock,
        audit,
        Arc::new(Refuses),
        Arc::new(|| {
            Box::new(nessa_auth::adapters::pairing::OsEntropy)
                as Box<dyn crate::infrastructure::EnrollmentEntropy>
        }),
    ))
}

struct NoKey;
impl GatewayKeyStore for NoKey {
    fn restore_gateway_key(
        &self,
        _: &AudienceId,
        _: &dyn Clock,
    ) -> Result<Option<PrivateKeyMaterial>, PrivateStateError> {
        Ok(None)
    }
    fn save_gateway_key(
        &self,
        _: &PrivateKeyMaterial,
        _: &AudienceId,
        _: &dyn Clock,
    ) -> Result<(), PrivateStateError> {
        Err(PrivateStateError::Unavailable)
    }
}

struct Refuses;
impl PeerConnector for Refuses {
    fn connect(&self, _: std::net::SocketAddr) -> PeerConnectFuture<'_> {
        Box::pin(async { Err(std::io::ErrorKind::ConnectionRefused.into()) })
    }
    fn relay<'a>(
        &'a self,
        _: &'a nessa_protocol::relay::RelayAddress,
        _: nessa_protocol::relay::GatewayKey,
    ) -> PeerConnectFuture<'a> {
        Box::pin(async { Err(std::io::ErrorKind::ConnectionRefused.into()) })
    }
}

fn owner_record() -> PeerAuditRecord {
    PeerAuditRecord::ForgetRequested {
        operation: uuid::Uuid::new_v4(),
        initiator: PrincipalId::new("owner").unwrap(),
        peer: DeviceKey::new([7; 32]),
    }
}

#[derive(Default)]
struct FollowEvidence(Mutex<Vec<PeerAuditRecord>>);
impl PeerAudit for FollowEvidence {
    fn record(&self, record: PeerAuditRecord) -> PeerAuditFuture<'static> {
        self.0.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn local_follow_recovery_audits_deletion_even_when_directory_sync_fails() {
    let root = tempfile::tempdir().unwrap();
    let audit = Arc::new(FollowEvidence::default());
    let clock = Arc::new(Manual(AtomicU64::new(0)));
    let commands = slot_commands(&root.path().join("gateway"), clock.clone(), audit.clone());
    let key = DeviceKey::new([7; 32]);
    let records = commands.records();
    drop(
        nessa_client_core::retained::RetainedCache::open(
            &records.cache_path(&key),
            Arc::new(Ticks(AtomicU64::new(1))),
            clock,
        )
        .unwrap(),
    );
    records.fail_next_cache_sync();
    let (_stop, stopped) = watch::channel(false);
    let shared = Shared {
        commands: commands.clone(),
        inputs: PollInputs {
            transcript_advanced: None,
            policy: POLICY,
            wall: Arc::new(Ticks(AtomicU64::new(1))),
            entropy: Arc::new(|| {
                Box::new(nessa_auth::adapters::pairing::OsEntropy)
                    as Box<dyn crate::infrastructure::EnrollmentEntropy>
            }),
        },
        stopped,
    };
    let mut changes = Vec::new();
    assert!(!shared.reconcile_follow(key, &mut changes).await);
    assert!(!records.cache_path(&key).exists());
    assert!(matches!(
        audit.0.lock().unwrap().last(),
        Some(PeerAuditRecord::PollerChanged {
            cause: PollerCause::FollowReset {
                default: true,
                replica_reset: true,
                replica_reset_durable: false,
                ..
            },
            outcome: Err("peer_unavailable"),
            ..
        })
    ));
}
