use crate::application::{
    CacheState, PeerAudit, PeerAuditFuture, PeerAuditRecord, PeerAuditUnavailable, PeerHolding,
    PeerState, PollerCause,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_ports::{application::ports::Clock, domain::PrincipalId};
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

pub const AUDIT_HEADROOM: usize = 2;
pub const AUDIT_QUEUE: usize = 146;

pub type BeforeWrite = Arc<dyn Fn(u64) + Send + Sync>;

pub struct DurablePeerAudit {
    wall: Arc<dyn Clock>,
    clock: Arc<dyn MonotonicClock>,
    queue: Mutex<Queue>,
    writer: Mutex<Option<JoinHandle<()>>>,
    shared: Arc<Shared>,
}
struct Queue {
    next: u64,
    sender: Option<SyncSender<Queued>>,
}
struct Queued {
    sequence: u64,
    id: String,
    value: Value,
    fact: Fact,
    run: Run,
    kept: oneshot::Sender<Result<(), PeerAuditUnavailable>>,
}
struct Shared {
    handled: AtomicU64,
    abandoned: AtomicBool,
    finished: watch::Sender<bool>,
}
impl DurablePeerAudit {
    #[cfg(any(test, feature = "test-support"))]
    pub fn handled_sequence(&self) -> u64 {
        self.shared.handled.load(Ordering::SeqCst)
    }

    pub fn new(directory: PathBuf, wall: Arc<dyn Clock>, clock: Arc<dyn MonotonicClock>) -> Self {
        Self::start(directory, wall, clock, AUDIT_QUEUE, None)
    }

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

    pub fn close(&self) {
        drop(self.lock_queue().sender.take());
    }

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

    fn unwritten(&self, message: &'static str) {
        let last = self.lock_queue().next.saturating_sub(1);
        let handled = self.shared.handled.load(Ordering::SeqCst);
        tracing::error!(first = handled.saturating_add(1), last, "{message}");
    }

    #[cfg(test)]
    pub(crate) fn writer_finished(&self) -> bool {
        *self.shared.finished.borrow()
    }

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
    fn record(&self, record: PeerAuditRecord) -> PeerAuditFuture<'static> {
        let (kept, answer) = oneshot::channel();
        let queued = self.enqueue(&record, kept);
        Box::pin(async move {
            queued?;
            answer.await.map_err(|_| PeerAuditUnavailable)?
        })
    }
}

fn write_in_order(
    directory: &Path,
    queue: &Receiver<Queued>,
    shared: &Shared,
    before_write: Option<&BeforeWrite>,
) {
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
