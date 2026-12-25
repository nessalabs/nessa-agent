//! Durable peer command evidence: one private file per record, named by the
//! record's own id, published only if that name is unused, then synced with
//! its directory before the record is acknowledged. Separate files cannot
//! tear each other, and a record is never replaced.
//!
//! ```text
//! record() --(sequence, recordId, observedAtMs under one lock; try_send)--> queue (AUDIT_QUEUE)
//!   queue --> one writer thread: temp file, sync, publish, sync directory --> ack
//! close() --> nothing more is taken; drained(limit) waits for the writer on the
//!             injected monotonic clock, and past it abandons what is left
//! ```
//! Arrows are handoffs, in order. This adapter is the one authority over the
//! order of peer evidence: each record is given its `sequence` the moment
//! `record` is called, in the caller's own order, under the same lock that
//! puts it on the queue, and one writer thread writes the queue in that
//! order. The future `record` returns only reports whether the record was
//! kept: a caller that drops it, or never polls it, has still handed the
//! record over. The poller relies on that to order its records by its turn
//! (design row R18).
//!
//! The record id, `sequence` and `observedAtMs` are assigned here: the id
//! fresh, the sequence counting from 1 in each process, the time from the
//! injected wall clock when this adapter took the record. That is not claimed
//! as the time of the peer's own effect. A full queue refuses the record at
//! once, without waiting. The queue holds every poller cycle that can be
//! enqueueing at once, plus one owner command's record; the poller asserts
//! that fit, and keeps a read's slot until the cycle's answers come back.
//! A full queue means more than that was handed over before the writer
//! drained it, and an answer that waited would only hold its caller. A
//! refused record uses up
//! its sequence, and the log names it, so a gap in the files' sequences is a
//! refused record, never a lost one (`a_full_queue_refuses_the_owner_and_drops_the_poller_record`).
//! Only after `close` is nothing numbered. A process that stops between a
//! command's effect and its outcome record leaves the intent alone: the
//! intent says what was asked, and the peer record on disk says what it came
//! to. A record still queued when shutdown's drain runs out is not written
//! (logged by sequence); one the writer had begun may still land.
use crate::application::{
    CacheState, PeerAudit, PeerAuditFuture, PeerAuditRecord, PeerAuditUnavailable, PeerHolding,
    PeerState, PollerCause,
};
use nessa_auth::{
    application::ports::Clock,
    domain::{pairing::DeviceKey, PrincipalId},
};
use nessa_local_storage::{sync_directory, PrivateTempFile};
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_protocol::pairing::socket::WAKE_TICK;
use nessa_protocol::relay::RelayAddress;
use nessa_telemetry::{Fact, Run};
use nessa_timer::clock;
use serde_json::{json, Value};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
        Arc, Mutex, PoisonError,
    },
    thread::JoinHandle,
    time::Duration,
};
use tokio::sync::{oneshot, watch};
use uuid::Uuid;

/// How many owner-command records may be handed to the queue at once.
/// Enroll and forget both hand an intent over before either is written, so
/// two fit behind the poller cycles. The peer commands admit this many; a
/// further command waits, inside its own audit deadline. A command's
/// outcome is handed over only after its intent has been written.
pub const AUDIT_HEADROOM: usize = 2;
/// The most records waiting to be written. Every read running at once may
/// hand its cycle's records over before the writer drains them, and the
/// owner headroom ([`AUDIT_HEADROOM`]) still fits behind that; the poller
/// asserts the fit. Each record waits for the ones before it, so an owner
/// command's record can wait behind this many: at about 20 ms a synced
/// write, about 2.9 s, inside the command's own [`super::AUDIT_DEADLINE`]
/// (5 s).
pub const AUDIT_QUEUE: usize = 146;

/// Called by the writer with each record's sequence before it writes it; a
/// test stalls the store with it.
pub type BeforeWrite = Arc<dyn Fn(u64) + Send + Sync>;

/// Peer command evidence in one private directory, written in the order it
/// was handed over.
pub struct DurablePeerAudit {
    wall: Arc<dyn Clock>,
    clock: Arc<dyn MonotonicClock>,
    /// The next sequence and the queue's sending end, under one lock, so the
    /// order of sequences is the order of the queue. No sender: closed.
    queue: Mutex<Queue>,
    writer: Mutex<Option<JoinHandle<()>>>,
    shared: Arc<Shared>,
}
struct Queue {
    next: u64,
    sender: Option<SyncSender<Queued>>,
}
/// One record on its way to the writer.
struct Queued {
    sequence: u64,
    id: String,
    value: Value,
    fact: Fact,
    run: Run,
    kept: oneshot::Sender<Result<(), PeerAuditUnavailable>>,
}
/// What the adapter and its writer thread both see.
struct Shared {
    /// The last sequence the writer finished with, written or not.
    handled: AtomicU64,
    /// Shutdown's drain ran out: write nothing more.
    abandoned: AtomicBool,
    /// Set by the writer thread as the last thing it does.
    finished: watch::Sender<bool>,
}
impl DurablePeerAudit {
    /// Last sequence handled, kept or refused; observing it leaves the queue open.
    #[cfg(any(test, feature = "test-support"))]
    pub fn handled_sequence(&self) -> u64 {
        self.shared.handled.load(Ordering::SeqCst)
    }

    /// Records go in `directory`, which composition has already created
    /// private; an unsafe or missing one fails each write, never repaired.
    /// `wall` stamps each record's observation time; `clock` bounds
    /// shutdown's drain, the same monotonic clock the peer commands' own
    /// deadlines use.
    pub fn new(directory: PathBuf, wall: Arc<dyn Clock>, clock: Arc<dyn MonotonicClock>) -> Self {
        Self::start(directory, wall, clock, AUDIT_QUEUE, None)
    }

    /// The same adapter with a queue of `capacity`, whose writer calls
    /// `before_write` with each record's sequence before writing it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_writer_hook(
        directory: PathBuf,
        wall: Arc<dyn Clock>,
        clock: Arc<dyn MonotonicClock>,
        capacity: usize,
        before_write: BeforeWrite,
    ) -> Self {
        Self::start(directory, wall, clock, capacity, Some(before_write))
    }

    fn start(
        directory: PathBuf,
        wall: Arc<dyn Clock>,
        clock: Arc<dyn MonotonicClock>,
        capacity: usize,
        before_write: Option<BeforeWrite>,
    ) -> Self {
        let (sender, receiver) = mpsc::sync_channel(capacity);
        let shared = Arc::new(Shared {
            handled: AtomicU64::new(0),
            abandoned: AtomicBool::new(false),
            finished: watch::channel(false).0,
        });
        let spawned = std::thread::Builder::new()
            .name("peer-audit".into())
            .spawn({
                let shared = shared.clone();
                move || write_in_order(&directory, &receiver, &shared, before_write.as_ref())
            });
        let (sender, writer) = match spawned {
            Ok(writer) => (Some(sender), Some(writer)),
            Err(error) => {
                // Every record is refused: no evidence, so no owner effect.
                tracing::error!(%error, "peer gateway audit writer could not start");
                shared.finished.send_replace(true);
                (None, None)
            }
        };
        Self {
            wall,
            clock,
            queue: Mutex::new(Queue { next: 1, sender }),
            writer: Mutex::new(writer),
            shared,
        }
    }

    /// Take nothing more: every later record is refused at once. What is
    /// queued is still written, in order.
    pub fn close(&self) {
        drop(self.lock_queue().sender.take());
    }

    /// Close, and wait for the writer to write what was queued, until the
    /// injected clock has moved `limit` past now. `true` once the writer
    /// thread has ended normally; `false` when it panicked (the records it
    /// had not handled are logged by sequence). Past the limit the records still queued are not
    /// written (logged by sequence), the writer is left to finish the write
    /// it is in or end with the process, and this answers `false`.
    pub async fn drained(&self, limit: Duration) -> bool {
        self.close();
        let deadline = self
            .clock
            .elapsed_ms()
            .saturating_add(u64::try_from(limit.as_millis()).unwrap_or(u64::MAX));
        let mut finished = self.shared.finished.subscribe();
        loop {
            if *finished.borrow_and_update() {
                let writer = self.lock_writer().take();
                let Some(writer) = writer else {
                    return true;
                };
                // It has left its loop; the join reaps it and says whether
                // it ended by panicking, leaving what was queued unwritten.
                let joined = nessa_telemetry::blocking(move || writer.join()).await;
                if matches!(joined, Ok(Ok(()))) {
                    return true;
                }
                self.unwritten("peer gateway audit writer failed; records not written");
                return false;
            }
            if self.clock.elapsed_ms() >= deadline {
                self.shared.abandoned.store(true, Ordering::SeqCst);
                self.unwritten("peer gateway audit records not written before shutdown");
                drop(self.lock_writer().take());
                return false;
            }
            tokio::select! {
                _ = finished.changed() => {}
                () = clock::sleep(WAKE_TICK) => {}
            }
        }
    }

    /// Log the records numbered but not handled by the writer.
    fn unwritten(&self, message: &'static str) {
        let last = self.lock_queue().next.saturating_sub(1);
        let handled = self.shared.handled.load(Ordering::SeqCst);
        tracing::error!(first = handled.saturating_add(1), last, "{message}");
    }

    /// Whether the writer thread has ended.
    #[cfg(test)]
    pub(crate) fn writer_finished(&self) -> bool {
        *self.shared.finished.borrow()
    }

    /// Give `record` its sequence, id and observation time and queue it, all
    /// under the queue's lock. The sequence it is given, or why not.
    fn enqueue(
        &self,
        record: &PeerAuditRecord,
        kept: oneshot::Sender<Result<(), PeerAuditUnavailable>>,
    ) -> Result<u64, PeerAuditUnavailable> {
        let mut queue = self.lock_queue();
        let sequence = queue.next;
        let Some(sender) = queue.sender.clone() else {
            tracing::error!(
                sequence,
                "peer gateway audit record refused: the audit is closed"
            );
            return Err(PeerAuditUnavailable);
        };
        let id = Uuid::new_v4().to_string();
        let mut value = record_value(record);
        value["recordId"] = json!(id);
        value["sequence"] = json!(sequence);
        value["observedAtMs"] = json!(self.wall.unix_milliseconds());
        // Used up whether or not it is queued: a refusal is a visible gap.
        queue.next = sequence.saturating_add(1);
        match sender.try_send(Queued {
            sequence,
            id,
            value,
            fact: fact(record),
            run: Run::here(),
            kept,
        }) {
            Ok(()) => Ok(sequence),
            Err(TrySendError::Full(_)) => {
                tracing::error!(
                    sequence,
                    "peer gateway audit record refused: the queue is full"
                );
                Err(PeerAuditUnavailable)
            }
            Err(TrySendError::Disconnected(_)) => {
                tracing::error!(sequence, "peer gateway audit record refused: no writer");
                Err(PeerAuditUnavailable)
            }
        }
    }

    fn lock_queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn lock_writer(&self) -> std::sync::MutexGuard<'_, Option<JoinHandle<()>>> {
        self.writer.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
impl PeerAudit for DurablePeerAudit {
    /// Queued now, before the future is polled: dropping the future never
    /// drops the record.
    fn record(&self, record: PeerAuditRecord) -> PeerAuditFuture<'static> {
        let (kept, answer) = oneshot::channel();
        let queued = self.enqueue(&record, kept);
        Box::pin(async move {
            queued?;
            answer.await.map_err(|_| PeerAuditUnavailable)?
        })
    }
}

/// The writer thread: each queued record in turn, until the queue is closed
/// and empty.
fn write_in_order(
    directory: &Path,
    queue: &Receiver<Queued>,
    shared: &Shared,
    before_write: Option<&BeforeWrite>,
) {
    // Set however the loop ends, a panic included, so a drain never waits
    // on a writer that is gone.
    struct Finished<'a>(&'a Shared);
    impl Drop for Finished<'_> {
        fn drop(&mut self) {
            self.0.finished.send_replace(true);
        }
    }
    let _finished = Finished(shared);
    for queued in queue {
        if let Some(before_write) = before_write {
            before_write(queued.sequence);
        }
        let written = if shared.abandoned.load(Ordering::SeqCst) {
            tracing::error!(
                sequence = queued.sequence,
                "peer gateway audit record not written: shutdown"
            );
            Err(PeerAuditUnavailable)
        } else {
            write_one(directory, &queued).map_err(|error| {
                tracing::error!(%error, sequence = queued.sequence,
                    "peer gateway audit record was not committed");
                PeerAuditUnavailable
            })
        };
        if written.is_ok() {
            queued.run.raise(queued.fact);
        }
        shared.handled.store(queued.sequence, Ordering::SeqCst);
        // The caller may have stopped listening; the record stands either way.
        let _ = queued.kept.send(written);
    }
}

fn write_one(directory: &Path, queued: &Queued) -> std::io::Result<()> {
    let mut file = PrivateTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file_mut(), &queued.value)?;
    file.as_file_mut().write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.publish(&directory.join(format!("{}.json", queued.id)))?;
    sync_directory(directory)
}

fn hex(key: &DeviceKey) -> String {
    key.bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn person(initiator: &PrincipalId) -> Value {
    json!({"kind": "principal", "principalId": initiator.as_str()})
}

fn state(of: &PeerState) -> Value {
    phase(of)
}

/// `value` with `relay` added, when one is set: a record without a relay
/// reads as it did before relays.
fn with_relay(mut value: Value, relay: &Option<RelayAddress>) -> Value {
    if let Some(relay) = relay {
        value["relay"] = json!(relay.as_str());
    }
    value
}

fn phase(state: &PeerState) -> Value {
    match state {
        PeerState::Absent => json!({"phase": "absent"}),
        PeerState::Pending { address, relay } => with_relay(
            json!({"phase": "pending", "address": address.to_string()}),
            relay,
        ),
        PeerState::Active {
            address,
            relay,
            credential,
            receiver,
        } => with_relay(
            json!({"phase": "active", "address": address.to_string(),
                "credentialId": credential, "receiverId": receiver}),
            relay,
        ),
        PeerState::Revoked { address, relay } => with_relay(
            json!({"phase": "revoked", "address": address.to_string()}),
            relay,
        ),
        PeerState::Unreadable => json!({"phase": "unreadable"}),
        PeerState::Unknown => json!({"phase": "unknown"}),
        PeerState::NotRead => json!({"phase": "not_read"}),
        PeerState::CacheUnconfirmed { record } => {
            let mut value = phase(record);
            value["cache"] = json!("unconfirmed");
            value
        }
    }
}

fn holding(holding: &PeerHolding) -> Value {
    let mut value = state(&holding.record);
    value["cache"] = json!(match holding.cache {
        CacheState::Present => "present",
        CacheState::Absent => "absent",
        CacheState::Unknown => "unknown",
    });
    value
}

fn fact(record: &PeerAuditRecord) -> Fact {
    let ended = |done, failed, outcome: &Result<(), &'static str>, after: &PeerState| {
        let fact = match outcome {
            Ok(()) => Fact::new(done),
            Err(failure) => Fact::new(failed).word("failure", failure),
        };
        fact.word("after", phase_word(after))
    };
    match record {
        PeerAuditRecord::EnrollRequested { .. } => Fact::new("linked_gateway.add_requested"),
        PeerAuditRecord::EnrollFinished { outcome, after, .. } => ended(
            "linked_gateway.added",
            "linked_gateway.add_failed",
            outcome,
            after,
        ),
        PeerAuditRecord::ForgetRequested { .. } => Fact::new("linked_gateway.remove_requested"),
        PeerAuditRecord::ForgetFinished { outcome, after, .. } => ended(
            "linked_gateway.removed",
            "linked_gateway.remove_failed",
            outcome,
            after,
        ),
        PeerAuditRecord::RelayRequested { .. } => {
            Fact::new("linked_gateway.relay_change_requested")
        }
        PeerAuditRecord::RelayFinished { outcome, after, .. } => ended(
            "linked_gateway.relay_changed",
            "linked_gateway.relay_change_failed",
            outcome,
            after,
        ),
        PeerAuditRecord::FollowRequested { .. } => {
            Fact::new("linked_gateway.follow_change_requested")
        }
        PeerAuditRecord::FollowFinished { outcome, after, .. } => ended(
            "linked_gateway.follow_changed",
            "linked_gateway.follow_change_failed",
            outcome,
            after,
        ),
        PeerAuditRecord::PollerChanged {
            cause: why,
            after,
            outcome,
            ..
        } => ended(
            "linked_gateway.state_changed",
            "linked_gateway.state_change_failed",
            outcome,
            &after.record,
        )
        .word("cause", cause(why).0),
    }
    .id("request", &record.operation().to_string())
}

const fn phase_word(state: &PeerState) -> &'static str {
    match state {
        PeerState::Absent => "absent",
        PeerState::Pending { .. } => "pending",
        PeerState::Active { .. } => "active",
        PeerState::Revoked { .. } => "revoked",
        PeerState::Unreadable => "unreadable",
        PeerState::Unknown => "unknown",
        PeerState::NotRead => "not_read",
        PeerState::CacheUnconfirmed { .. } => "cache_unconfirmed",
    }
}

/// The cause's name, and what it names: the status's own cause or outcome.
fn cause(cause: &PollerCause) -> (&'static str, Option<&str>) {
    match cause {
        PollerCause::Approved => ("peer_approved", None),
        PollerCause::Ended { detail } => ("peer_ended", detail.as_deref()),
        PollerCause::ResetRequired => ("cache_reset_required", None),
        PollerCause::CacheDamaged => ("cache_damaged", None),
        PollerCause::FollowReset { .. } => ("local_follow_reset", None),
        PollerCause::Withdrawn { .. } => ("peer_withdrew", None),
    }
}

fn outcome(outcome: &Result<(), &'static str>) -> Value {
    match outcome {
        Ok(()) => json!({"result": "succeeded"}),
        Err(code) => json!({"result": "refused", "code": code}),
    }
}

/// Everything except the record's id, sequence and observation time.
pub(super) fn record_value(record: &PeerAuditRecord) -> Value {
    match record {
        PeerAuditRecord::EnrollRequested {
            operation,
            initiator,
            address,
            relay,
        } => json!({
            "kind": "peer_enroll_requested",
            "operationId": operation.to_string(),
            "target": with_relay(json!({"address": address.to_string()}), relay),
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::EnrollFinished {
            operation,
            initiator,
            address,
            relay,
            peer,
            before,
            after,
            outcome: result,
        } => json!({
            "kind": "peer_enroll_finished",
            "operationId": operation.to_string(),
            "target": with_relay(
                json!({"address": address.to_string(), "peerKey": peer.as_ref().map(hex)}),
                relay,
            ),
            "transition": {"before": state(before), "after": state(after)},
            "outcome": outcome(result),
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::ForgetRequested {
            operation,
            initiator,
            peer,
        } => json!({
            "kind": "peer_forget_requested",
            "operationId": operation.to_string(),
            "target": {"peerKey": hex(peer)},
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::ForgetFinished {
            operation,
            initiator,
            peer,
            before,
            after,
            outcome: result,
        } => json!({
            "kind": "peer_forget_finished",
            "operationId": operation.to_string(),
            "target": {"peerKey": hex(peer)},
            "transition": {"before": state(before), "after": state(after)},
            "outcome": outcome(result),
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::RelayRequested {
            operation,
            initiator,
            peer,
            relay,
        } => json!({
            "kind": "peer_relay_requested",
            "operationId": operation.to_string(),
            "target": {"peerKey": hex(peer), "relay": relay.as_ref().map(RelayAddress::as_str)},
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::RelayFinished {
            operation,
            initiator,
            peer,
            relay,
            before,
            after,
            outcome: result,
        } => json!({
            "kind": "peer_relay_finished",
            "operationId": operation.to_string(),
            "target": {"peerKey": hex(peer), "relay": relay.as_ref().map(RelayAddress::as_str)},
            "transition": {"before": state(before), "after": state(after)},
            "outcome": outcome(result),
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::FollowRequested {
            operation,
            initiator,
            peer,
            conversations,
            keep_bytes,
        } => json!({
            "kind": "peer_follow_requested",
            "operationId": operation.to_string(),
            "target": {
                "peerKey": hex(peer),
                "conversations": conversations,
                "keepBytes": keep_bytes,
            },
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::FollowFinished {
            operation,
            initiator,
            peer,
            before_conversations,
            before_keep_bytes,
            after_conversations,
            after_keep_bytes,
            replica_reset,
            replica_reset_durable,
            before,
            after,
            outcome: result,
        } => json!({
            "kind": "peer_follow_finished",
            "operationId": operation.to_string(),
            "target": {"peerKey": hex(peer)},
            "transition": {
                "before": {
                    "record": state(before),
                    "conversations": before_conversations,
                    "keepBytes": before_keep_bytes,
                },
                "after": {
                    "record": state(after),
                    "conversations": after_conversations,
                    "keepBytes": after_keep_bytes,
                    "replicaReset": replica_reset,
                    "replicaResetDurable": replica_reset_durable,
                },
            },
            "outcome": outcome(result),
            "cause": "owner_requested",
            "initiator": person(initiator),
        }),
        PeerAuditRecord::PollerChanged {
            operation,
            peer,
            cause: why,
            before,
            after,
            outcome: result,
        } => {
            let (name, detail) = cause(why);
            let conversations = match why {
                PollerCause::Withdrawn { conversations } => Some(conversations),
                _ => None,
            };
            json!({
                "kind": "peer_poller_changed",
                "operationId": operation.to_string(),
                "target": {"peerKey": hex(peer), "conversationIds": conversations},
                "transition": {"before": holding(before), "after": holding(after)},
                "follow": match why {
                PollerCause::FollowReset { default, conversations, keep_bytes, replica_reset, replica_reset_durable } =>
                    Some(json!({"default":default,"conversations":conversations,"keepBytes":keep_bytes,"replicaReset":replica_reset,"replicaResetDurable":replica_reset_durable})),
                _ => None,
            },
            "outcome": outcome(result),
                "cause": name,
                "causeDetail": detail,
                "initiator": {"kind": "system", "component": "peer_poller"},
            })
        }
    }
}

#[cfg(test)]
#[path = "../../tests/audit.rs"]
mod tests;
