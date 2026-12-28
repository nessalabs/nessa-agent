use super::audit::{AUDIT_HEADROOM, AUDIT_QUEUE};
use super::commands::{
    CycleStop, CycleTurn, EnrollmentEntropySource, PeerCommands, PeerSync, PollerRecord, SyncState,
};
use super::records::{PeerEntry, PeerPhase, PeerRecord, PeerRecords, SlotOutcome, SlotTransition};
use crate::application::{PeerHolding, PollerCause, WITHDRAWN_PER_RECORD};
use nessa_auth_pairing::{
    adapters::pairing::NativeIdentity, adapters::pairing::PairingCryptoError,
    application::pairing::ClientPendingStore, domain::pairing::DeviceKey,
    domain::pairing::PublicIntent,
};
use nessa_auth_ports::application::ports::Clock as WallClock;
use nessa_client_core::pairing::{NativeClientError, NativeEnrollmentClient};
use nessa_client_core::retained::{
    FollowRule, FollowedRead, ReadFailure, ReadReport, ReadStop, ReaderAccess, ReaderRole,
    RetainedCache, TranscriptAdvanced,
};
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_protocol::pairing::socket::WAKE_TICK;
use nessa_protocol::pairing::wire::NativePairingStatus;
use nessa_protocol::relay::RelayRefusal;
use nessa_session_view::domain::ConversationId;
use nessa_telemetry::Run;
use nessa_timer::clock;
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{
    collections::HashMap,
    future::{pending, Future},
    io::ErrorKind,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::{
    sync::{watch, OwnedSemaphorePermit, Semaphore},
    task::{Id, JoinError, JoinHandle, JoinSet},
};

pub const POLL_INTERVAL: Duration = Duration::from_secs(30);
const EARLY_RECONNECT: Duration = Duration::from_millis(250);
const EARLY_RECONNECT_SPACING: Duration = Duration::from_millis(625);
const ADDITIONAL_RECONNECT_ATTEMPTS: u8 = 5;
pub const POLL_BACKOFF_CAP: Duration = Duration::from_secs(15 * 60);
pub const READ_BUDGET: Duration = Duration::from_secs(60);
pub const READS_AT_ONCE: usize = 4;
const _: () = assert!(READS_AT_ONCE >= 1);
pub const WITHDRAWN_PER_READ: usize = 16 * WITHDRAWN_PER_RECORD;
const RECORDS_PER_CYCLE: usize = 4 + 2 * WITHDRAWN_PER_READ.div_ceil(WITHDRAWN_PER_RECORD);
const _: () = assert!(READS_AT_ONCE * RECORDS_PER_CYCLE + AUDIT_HEADROOM <= AUDIT_QUEUE);
const CLIENT_ID: &str = "nessa-peer-gateway";

#[derive(Clone, Copy, Debug)]
pub struct PollPolicy {
    pub interval: Duration,
    pub backoff_cap: Duration,
    pub read_budget: Duration,
    pub reads_at_once: usize,
}
impl Default for PollPolicy {
    fn default() -> Self {
        Self {
            interval: POLL_INTERVAL,
            backoff_cap: POLL_BACKOFF_CAP,
            read_budget: READ_BUDGET,
            reads_at_once: READS_AT_ONCE,
        }
    }
}

pub struct PollInputs {
    pub policy: PollPolicy,
    pub transcript_advanced: Option<TranscriptAdvanced>,
    pub wall: Arc<dyn WallClock>,
    pub entropy: EnrollmentEntropySource,
}

struct Due {
    at: u64,
    failures: u32,
    reconnect: Option<ReconnectSchedule>,
    pending: bool,
}

struct ReconnectSchedule {
    attempt: EarlyReconnect,
    spacing_ms: u64,
    additional_left: u8,
}

#[derive(Clone, Copy)]
struct EarlyReconnect {
    intent: PublicIntent,
    original_at: u64,
}

impl EarlyReconnect {
    fn remaining(self, now: u64) -> Duration {
        Duration::from_millis(self.original_at.saturating_sub(now))
    }
}

impl Due {
    fn new(now: u64) -> Self {
        Self {
            at: now,
            failures: 0,
            pending: false,
            reconnect: None,
        }
    }

    fn start(&mut self, now: u64) -> Option<EarlyReconnect> {
        let attempt = self.reconnect.as_ref()?.attempt;
        if attempt.original_at <= now {
            self.reconnect = None;
            return None;
        }
        Some(attempt)
    }

    fn reschedule(
        &mut self,
        policy: &PollPolicy,
        now: u64,
        pace: Pace,
        draw: impl FnOnce() -> u32,
    ) {
        let reconnect = self.reconnect.take();
        if let (
            Some(mut reconnect),
            Pace::StatusUnreachable | Pace::Unreachable | Pace::ProbeDeferred,
        ) = (reconnect, pace)
        {
            self.at = reconnect.attempt.original_at;
            let next = now.saturating_add(reconnect.spacing_ms);
            if pace == Pace::StatusUnreachable && reconnect.additional_left > 0 && next < self.at {
                reconnect.additional_left -= 1;
                self.at = next;
                self.reconnect = Some(reconnect);
            }
            return;
        }
        if pace == Pace::Replaced {
            *self = Self::new(now);
            return;
        }
        let seen_pending = self.pending;
        if pace == Pace::Waiting {
            self.pending = true;
        } else if matches!(pace, Pace::Settled | Pace::Continue) {
            self.pending = false;
        }
        let draw = draw();
        let (wait, failures) = next_wait(policy, pace, self.failures, draw, seen_pending);
        self.failures = failures;
        self.at = now.saturating_add(millis(wait));
        if let Pace::Reconnect(intent) = pace {
            let (original, _) = next_wait(policy, Pace::Continue, failures, draw, seen_pending);
            let original_at = now.saturating_add(millis(original));
            if self.at < original_at {
                self.reconnect = Some(ReconnectSchedule {
                    attempt: EarlyReconnect {
                        intent,
                        original_at,
                    },
                    spacing_ms: millis(jittered(EARLY_RECONNECT_SPACING, draw)),
                    additional_left: ADDITIONAL_RECONNECT_ATTEMPTS,
                });
            }
        }
    }
}

pub struct PeerPoller {
    stop: watch::Sender<bool>,
    commands: Arc<PeerCommands>,
    task: JoinHandle<()>,
    #[cfg(any(test, feature = "test-support"))]
    lists: Arc<AtomicUsize>,
}
impl PeerPoller {
    pub fn start(commands: Arc<PeerCommands>, inputs: PollInputs) -> Self {
        let (stop, stopped) = watch::channel(false);
        let reads = Arc::new(Semaphore::new(read_places(inputs.policy.reads_at_once)));
        #[cfg(any(test, feature = "test-support"))]
        let lists = Arc::new(AtomicUsize::new(0));
        let shared = Arc::new(Shared {
            commands: commands.clone(),
            inputs,
            stopped,
        });
        let poller = Poller {
            shared,
            reads,
            due: HashMap::new(),
            running: JoinSet::new(),
            running_keys: HashMap::new(),
            known: Vec::new(),
            listed_generation: 0,
            listed_at: None,
            #[cfg(any(test, feature = "test-support"))]
            lists: Arc::clone(&lists),
        };
        Self {
            stop,
            commands,
            task: tokio::spawn(nessa_telemetry::background("linked_gateways", poller.run())),
            #[cfg(any(test, feature = "test-support"))]
            lists,
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn lists(&self) -> usize {
        self.lists.load(Ordering::Relaxed)
    }
    pub fn signal_stop(&self) {
        self.stop.send_replace(true);
        self.commands.stop_all_cycles();
    }
    pub async fn join(self) {
        self.signal_stop();
        let _ = self.task.await;
    }
}

struct Shared {
    commands: Arc<PeerCommands>,
    inputs: PollInputs,
    stopped: watch::Receiver<bool>,
}

struct Poller {
    shared: Arc<Shared>,
    reads: Arc<Semaphore>,
    due: HashMap<DeviceKey, Due>,
    running: JoinSet<Option<Pace>>,
    running_keys: HashMap<Id, DeviceKey>,
    known: Vec<DeviceKey>,
    listed_generation: u64,
    listed_at: Option<u64>,
    #[cfg(any(test, feature = "test-support"))]
    lists: Arc<AtomicUsize>,
}
impl Poller {
    fn stopping(&self) -> bool {
        self.shared.stopping()
    }
    fn now(&self) -> u64 {
        self.shared.now()
    }
    async fn run(mut self) {
        loop {
            if self.stopping() {
                break;
            }
            let now = self.now();
            let generation = self.shared.commands.records().listed_generation();
            let list_now = match self.listed_at {
                None => true,
                Some(at) => list_peers(
                    generation != self.listed_generation,
                    now.saturating_sub(at),
                    millis(self.shared.inputs.policy.interval),
                ),
            };
            let have = if list_now {
                match self.peers().await {
                    Some(live) => {
                        self.known = live;
                        self.listed_generation = generation;
                        self.listed_at = Some(self.now());
                        true
                    }
                    None => false,
                }
            } else {
                true
            };
            let known = have.then(|| self.known.clone());
            self.start_due(now, known.as_deref());
            if !self.wait(have).await {
                break;
            }
        }
        self.shared.commands.stop_all_cycles();
        self.join_running().await;
    }

    fn start_due(&mut self, now: u64, listed: Option<&[DeviceKey]>) {
        let Some(listed) = listed else {
            return;
        };
        for key in listed {
            if self.stopping() {
                return;
            }
            if self.running_keys.values().any(|running| running == key) {
                continue;
            }
            let due = self.due.entry(*key).or_insert_with(|| Due::new(now));
            if due.at > now {
                continue;
            }
            let Ok(permit) = self.reads.clone().try_acquire_owned() else {
                continue;
            };
            let shared = Arc::clone(&self.shared);
            let reads = Arc::clone(&self.reads);
            let key = *key;
            let early = due.start(now);
            let handle = self.running.spawn(
                Run::of_work("linked_gateways")
                    .carry(async move { shared.cycle(key, reads, permit, early).await }),
            );
            self.running_keys.insert(handle.id(), key);
        }
    }

    async fn wait(&mut self, listed: bool) -> bool {
        let next = next_wake(
            listed,
            self.due.values().map(|due| due.at),
            self.now(),
            self.shared.inputs.policy.interval,
        );
        let mut stopped = self.shared.stopped.clone();
        loop {
            let left = next.saturating_sub(self.now());
            let running = !self.running.is_empty();
            let soon = look_again_soon(listed, running, left);
            let pause = if left == 0 {
                WAKE_TICK
            } else {
                Duration::from_millis(left).min(WAKE_TICK)
            };
            tokio::select! {
                biased;
                () = until_stopped(&mut stopped) => return false,
                Some(finished) = self.running.join_next_with_id(), if running => {
                    self.finish(finished);
                    if soon {
                        return true;
                    }
                }
                () = clock::sleep(pause) => {
                    if soon || next.saturating_sub(self.now()) == 0 {
                        return true;
                    }
                }
            }
        }
    }

    fn finish(&mut self, finished: Result<(Id, Option<Pace>), JoinError>) {
        let (id, pace) = match finished {
            Ok((id, pace)) => (id, pace),
            Err(error) => {
                let id = error.id();
                tracing::error!(
                    peer = self.running_keys.get(&id).map(hex).as_deref().unwrap_or("unknown"),
                    %error,
                    "peer gateway read ended abruptly; that peer backs off"
                );
                (id, Some(Pace::Failed))
            }
        };
        let Some(key) = self.running_keys.remove(&id) else {
            return;
        };
        if let Some(pace) = pace {
            self.reschedule(key, pace);
        }
    }

    async fn join_running(&mut self) {
        while let Some(finished) = self.running.join_next_with_id().await {
            self.finish(finished);
        }
    }

    async fn peers(&mut self) -> Option<Vec<DeviceKey>> {
        #[cfg(any(test, feature = "test-support"))]
        self.lists.fetch_add(1, Ordering::Relaxed);
        let records = self.shared.commands.records().clone();
        let listed = nessa_telemetry::blocking(move || records.list()).await;
        let Ok(Ok(entries)) = listed else {
            tracing::warn!("peer gateway records could not be listed");
            return None;
        };
        let live: Vec<DeviceKey> = entries
            .iter()
            .filter_map(|entry| match entry {
                PeerEntry::Readable(record) if record.phase() != &PeerPhase::Revoked => {
                    Some(*record.key())
                }
                _ => None,
            })
            .collect();
        self.due.retain(|key, _| live.contains(key));
        self.shared.commands.keep_syncs(&live);
        Some(live)
    }

    fn reschedule(&mut self, key: DeviceKey, pace: Pace) {
        if pace == Pace::Gone {
            self.due.remove(&key);
            return;
        }
        let now = self.now();
        if let Some(due) = self.due.get_mut(&key) {
            due.reschedule(&self.shared.inputs.policy, now, pace, || {
                draw(&self.shared.inputs.entropy)
            });
        }
    }
}

struct ReadPlace {
    reads: Arc<Semaphore>,
    permit: Mutex<Option<OwnedSemaphorePermit>>,
}

enum ReadCycle {
    Finished(Result<ReadReport, ReadFailure>, bool),
    EarlyDeadline,
}

enum FollowSetup {
    Synced,
    EarlyDeadline,
}

impl Shared {
    fn stopping(&self) -> bool {
        *self.stopped.borrow()
    }
    async fn hold_place(
        &self,
        place: &ReadPlace,
        permit: &mut Option<OwnedSemaphorePermit>,
        stopped: &mut watch::Receiver<bool>,
        cycle: &CycleStop,
    ) -> bool {
        if permit.is_some() {
            return true;
        }
        if self.stopping() {
            return false;
        }
        let mut stopped = stopped.clone();
        tokio::select! {
            biased;
            () = until_stopped(&mut stopped) => false,
            () = cycle.stopped() => false,
            acquired = place.reads.clone().acquire_owned() => {
                match acquired {
                    Ok(held) => {
                        *permit = Some(held);
                        true
                    }
                    Err(_) => false,
                }
            }
        }
    }
    async fn release_place<'a>(
        &'a self,
        changes: &mut Vec<PollerRecord<'a>>,
        permit: &mut Option<OwnedSemaphorePermit>,
        stopped: &mut watch::Receiver<bool>,
        cycle: &CycleStop,
    ) -> bool {
        if changes.is_empty() {
            drop(permit.take());
            return true;
        }
        let pending = self
            .commands
            .poller_kept(std::mem::take(changes), stopped, Some(cycle))
            .await;
        if pending.is_empty() {
            drop(permit.take());
            true
        } else {
            changes.extend(pending);
            false
        }
    }
    fn now(&self) -> u64 {
        self.commands.clock.elapsed_ms()
    }

    async fn take_turn(&self, key: DeviceKey, cycle: &Arc<CycleStop>) -> Option<CycleTurn> {
        let mut stopped = self.stopped.clone();
        loop {
            if let Some(turn) = self.commands.try_cycle_turn(key, cycle) {
                return (!self.stopping()).then_some(turn);
            }
            tokio::select! {
                () = clock::sleep(WAKE_TICK) => {}
                () = until_stopped(&mut stopped) => return None,
            }
        }
    }

    async fn cycle(
        &self,
        key: DeviceKey,
        reads: Arc<Semaphore>,
        permit: OwnedSemaphorePermit,
        early: Option<EarlyReconnect>,
    ) -> Option<Pace> {
        let cycle = CycleStop::new();
        let turn = match self.take_turn(key, &cycle).await {
            Some(turn) => turn,
            None => return None,
        };
        let mut changes = Vec::new();
        let place = Arc::new(ReadPlace {
            reads,
            permit: Mutex::new(Some(permit)),
        });
        let pace = self
            .held(key, &cycle, &mut changes, place.clone(), early)
            .await;
        let permit = place
            .permit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        drop(turn);
        let mut stopped = self.stopped.clone();
        let _left = self.commands.poller_kept(changes, &mut stopped, None).await;
        drop(permit);
        pace
    }

    async fn held<'a>(
        &'a self,
        key: DeviceKey,
        cycle: &Arc<CycleStop>,
        changes: &mut Vec<PollerRecord<'a>>,
        place: Arc<ReadPlace>,
        early: Option<EarlyReconnect>,
    ) -> Option<Pace> {
        let records = self.commands.records().clone();
        let record = match nessa_telemetry::blocking(move || records.get(&key)).await {
            Ok(Ok(Some(PeerEntry::Readable(record)))) if record.phase() != &PeerPhase::Revoked => {
                record
            }
            Ok(Ok(_)) => {
                self.commands.set_sync(key, None);
                return Some(Pace::Gone);
            }
            _ => return Some(self.unread(key, &Unread::Storage, None)),
        };
        if let Some(early) = early {
            if record.intent() != early.intent
                || !matches!(record.phase(), PeerPhase::Active { .. })
            {
                return Some(Pace::Replaced);
            }
            if early.remaining(self.now()).is_zero()
                || self.commands.live_records.selected(key).is_none()
            {
                return Some(Pace::ProbeDeferred);
            }
        }
        if !self.reconcile_follow(key, changes).await {
            return Some(self.unread(key, &Unread::Storage, None));
        }
        let Some(status) = self.status(&record, cycle, changes, early).await else {
            return self.stopped_short();
        };
        let pace = match status {
            Err(Unread::ProbeExpired) => Pace::ProbeDeferred,
            Err(why) => self.unread(key, &why, Some(record.intent())),
            Ok(Status::Ended) => {
                self.commands.set_sync(key, None);
                Pace::Gone
            }
            Ok(Status::Waiting) => {
                self.commands.set_sync(
                    key,
                    Some(PeerSync {
                        state: SyncState::Waiting,
                        last_synced_ms: None,
                        conversations: None,
                    }),
                );
                Pace::Waiting
            }
            Ok(Status::Active {
                receiver,
                access_epoch,
            }) => {
                let mut read = self
                    .read(
                        &record,
                        &receiver,
                        access_epoch,
                        cycle,
                        changes,
                        Arc::clone(&place),
                        early,
                    )
                    .await;
                if let Some(cause) = match &read {
                    Some(ReadCycle::Finished(Err(ReadFailure::ResetRequired), _)) => {
                        Some(PollerCause::ResetRequired)
                    }
                    Some(ReadCycle::Finished(Err(ReadFailure::CacheDamaged), _)) => {
                        Some(PollerCause::CacheDamaged)
                    }
                    _ => None,
                } {
                    let mut permit = place
                        .permit
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .take();
                    let mut stopped = self.stopped.clone();
                    if !self
                        .hold_place(&place, &mut permit, &mut stopped, cycle)
                        .await
                    {
                        return self.stopped_short();
                    }
                    self.reset(key, cause, changes).await;
                    *place.permit.lock().unwrap_or_else(PoisonError::into_inner) = permit;
                    read = self
                        .read(
                            &record,
                            &receiver,
                            access_epoch,
                            cycle,
                            changes,
                            place,
                            early,
                        )
                        .await;
                }
                match read {
                    None => return self.stopped_short(),
                    Some(ReadCycle::EarlyDeadline) => Pace::ProbeDeferred,
                    Some(ReadCycle::Finished(Ok(report), _)) => self.read_done(key, report),
                    Some(ReadCycle::Finished(Err(ReadFailure::Refused), _)) => {
                        match self.status(&record, cycle, changes, None).await {
                            None => return self.stopped_short(),
                            Some(Ok(Status::Ended)) => {
                                self.commands.set_sync(key, None);
                                Pace::Gone
                            }
                            Some(_) => self.unread(
                                key,
                                &Unread::Read(ReadFailure::Refused),
                                Some(record.intent()),
                            ),
                        }
                    }
                    Some(ReadCycle::Finished(Err(ReadFailure::Stopped), _)) => {
                        return self.stopped_short()
                    }
                    Some(ReadCycle::Finished(Err(failure), retained)) => {
                        if retained {
                            self.commands.note_shared_chats();
                        }
                        self.unread(key, &Unread::Read(failure), Some(record.intent()))
                    }
                }
            }
        };
        Some(pace)
    }

    async fn reconcile_follow<'a>(
        &'a self,
        key: DeviceKey,
        changes: &mut Vec<PollerRecord<'a>>,
    ) -> bool {
        let before = self.commands.holding(key).await;
        let records = self.commands.records().clone();
        let recovered = nessa_telemetry::blocking(move || records.reconcile_follow(&key)).await;
        let Ok(Ok(recovered)) = recovered else {
            return false;
        };
        let Some(recovered) = recovered else {
            return true;
        };
        let after = self.commands.holding(key).await;
        let success = recovered.outcome.is_ok();
        changes.push(self.commands.poller_changed(
            key,
            PollerCause::FollowReset {
                default: recovered.default,
                conversations: recovered.rule.conversations().to_vec(),
                keep_bytes: recovered.rule.keep_bytes(),
                replica_reset: recovered.replica_reset,
                replica_reset_durable: recovered.replica_reset_durable,
            },
            before,
            after,
            recovered.outcome.map_err(|_| "unavailable"),
        ));
        success
    }

    fn stopped_short(&self) -> Option<Pace> {
        (!self.stopping()).then_some(Pace::Stopped)
    }

    async fn status<'a>(
        &'a self,
        record: &PeerRecord,
        cycle: &Arc<CycleStop>,
        changes: &mut Vec<PollerRecord<'a>>,
        early: Option<EarlyReconnect>,
    ) -> Option<Result<Status, Unread>> {
        let key = *record.key();
        let before = self.commands.holding(key).await;
        let (asked, expired) = self.ask_status(record, cycle, early).await;
        let away = asked.away;
        let after = self.commands.holding(key).await;
        let recorded = status_record(asked, &before, &after);
        if let Some(cause) = recorded.cause {
            changes.push(
                self.commands
                    .poller_changed(key, cause, before, after, recorded.outcome),
            );
        } else if after != before {
            tracing::warn!(peer = %hex(&key), before = ?before, after = ?after,
                "peer gateway holding read differently around a status that began no change");
        }
        if expired {
            return Some(Err(Unread::ProbeExpired));
        }
        recorded.answer.map(|answer| {
            answer.map_err(|error| {
                if away {
                    Unread::Away
                } else {
                    Unread::Status(error)
                }
            })
        })
    }

    async fn ask_status(
        &self,
        record: &PeerRecord,
        cycle: &Arc<CycleStop>,
        early: Option<EarlyReconnect>,
    ) -> (AskedStatus, bool) {
        let mut stopped = self.stopped.clone();
        let stream = tokio::select! {
            biased;
            () = cycle.stopped() => return (AskedStatus::stopped_before_dial(), false),
            () = until_stopped(&mut stopped) => return (AskedStatus::stopped_before_dial(), false),
            () = self.early_deadline(early) => return (AskedStatus::stopped_before_dial(), true),
            connected = self.commands.dial_peer(record) => match connected {
                Ok(stream) => stream,
                Err(error) => return (AskedStatus::dial_failed(error), false),
            },
        };
        let slot = Arc::new(self.commands.records().slot(*record.key()));
        let client = NativeEnrollmentClient::new(slot.clone(), self.commands.clock.clone());
        let mut expired = false;
        let interrupted = async {
            tokio::select! {
                biased;
                () = cycle.stopped() => {}
                () = self.early_deadline(early) => expired = true,
            }
        };
        let asked = asked_status(
            client.status(stream, None),
            interrupted,
            &mut stopped,
            client.shutdown(),
            || (slot.transition(), slot.outcome()),
        )
        .await;
        client.shutdown().await;
        (asked, expired)
    }

    async fn early_deadline(&self, early: Option<EarlyReconnect>) {
        let Some(early) = early else {
            return pending().await;
        };
        loop {
            let left = early.remaining(self.now());
            if left.is_zero() {
                return;
            }
            clock::sleep(left.min(WAKE_TICK)).await;
        }
    }

    async fn reset<'a>(
        &'a self,
        key: DeviceKey,
        cause: PollerCause,
        changes: &mut Vec<PollerRecord<'a>>,
    ) {
        let before = self.commands.holding(key).await;
        let records = self.commands.records().clone();
        let removed = nessa_telemetry::blocking(move || records.remove_cache(&key)).await;
        let after = self.commands.holding(key).await;
        let outcome = match removed {
            Ok(Ok(())) => Ok(()),
            _ => Err("unavailable"),
        };
        tracing::warn!(peer = %hex(&key), cause = ?cause, removed = outcome.is_ok(),
            "peer gateway cache cannot continue against what the peer serves; emptied, reading again");
        changes.push(
            self.commands
                .poller_changed(key, cause, before, after, outcome),
        );
    }

    #[allow(clippy::too_many_arguments)]
    async fn read<'a>(
        &'a self,
        record: &PeerRecord,
        receiver: &str,
        access_epoch: u64,
        cycle: &Arc<CycleStop>,
        changes: &mut Vec<PollerRecord<'a>>,
        place: Arc<ReadPlace>,
        early: Option<EarlyReconnect>,
    ) -> Option<ReadCycle> {
        let key = *record.key();
        let records = self.commands.records().clone();
        let (address, relay, receiver) = (
            record.address(),
            record.relay().cloned(),
            receiver.to_owned(),
        );
        let (wall, clock, stop, budget) = (
            self.inputs.wall.clone(),
            self.commands.clock.clone(),
            cycle.read().clone(),
            self.inputs.policy.read_budget,
        );
        let commands = self.commands.clone();
        let transcript_advanced = self.inputs.transcript_advanced.clone();
        let (live_tx, mut live_rx) = tokio::sync::mpsc::channel(1);
        let (audit_tx, mut audit_rx) = tokio::sync::mpsc::unbounded_channel();
        let (work, withdrawn) = spawn_read(move |withdrawn| {
            let fail = |failure| (Err(failure), false);
            let credential = match records.slot(key).load_credential() {
                Ok(Some(credential)) => credential,
                Ok(None) | Err(_) => return fail(ReadFailure::Cache),
            };
            let id = credential.credential().as_str().to_owned();
            let (secret, pin, _) = credential.into_enrollment().into_parts();
            let identity = match NativeIdentity::restore(secret) {
                Ok(identity) => identity,
                Err(_) => return fail(ReadFailure::Cache),
            };
            let loaded = match records.load_follow(&key) {
                Ok(loaded) => loaded,
                Err(_) => return fail(ReadFailure::Cache),
            };
            let rule = loaded
                .map(|follow| follow.rule)
                .unwrap_or_else(FollowRule::none);
            let mut cache = match RetainedCache::open_keeping(
                &records.cache_path(&key),
                rule.keep_bytes(),
                wall.clone(),
                clock,
            ) {
                Ok(cache) => cache,
                Err(failure) => return fail(failure),
            };
            if let Some(notify) = transcript_advanced {
                cache.on_transcript_advanced(notify);
            }
            if commands.live_records_enabled() {
                let commands = commands.clone();
                cache.select_live_grants(move || commands.live_records.selected(key));
            }
            let mut catalogue_withdrawn = Vec::new();
            let recovering = commands
                .sync_of(&key)
                .is_some_and(|sync| matches!(sync.state, SyncState::Unreachable | SyncState::Away));
            let (catalogued, retained) = cache.read_followed(
                ReaderAccess {
                    role: ReaderRole::GrantedPeer,
                    address: Some(address),
                    relay: relay.as_ref(),
                    identity: &identity,
                    pin,
                    credential: &id,
                    receiver: &receiver,
                    access_epoch,
                    client_id: CLIENT_ID,
                },
                FollowedRead {
                    rule: &rule,
                    recovering,
                },
                &stop,
                budget,
                WITHDRAWN_PER_READ,
                &mut catalogue_withdrawn,
            );
            if retained || catalogued.as_ref().is_ok_and(|report| report.moved) {
                commands.note_shared_chats();
            }
            if matches!(
                catalogued,
                Err(ReadFailure::ResetRequired
                    | ReadFailure::CacheDamaged
                    | ReadFailure::CacheUncertain)
            ) {
                return (catalogued, retained);
            }
            let live_tx = live_tx.clone();
            let audit_tx = audit_tx.clone();
            cache.follow_grants(
                ReaderAccess {
                    role: ReaderRole::GrantedPeer,
                    address: Some(address),
                    relay: relay.as_ref(),
                    identity: &identity,
                    pin,
                    credential: &id,
                    receiver: &receiver,
                    access_epoch,
                    client_id: CLIENT_ID,
                },
                &rule,
                &stop,
                budget,
                WITHDRAWN_PER_READ,
                withdrawn,
                move |ids| {
                    let _ = audit_tx.send(ids.to_vec());
                },
                move |count| {
                    commands.set_sync(
                        key,
                        Some(PeerSync {
                            state: SyncState::Synced,
                            last_synced_ms: Some(wall.unix_milliseconds()),
                            conversations: Some(count),
                        }),
                    );
                    commands.note_shared_chats();
                    let _ = live_tx.try_send(());
                },
            )
        });
        tokio::pin!(work);
        let mut stopped = self.stopped.clone();
        let mut permit = place
            .permit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let mut recorded = 0_usize;
        let mut synced = false;
        let mut early_elapsed = false;
        let ended = loop {
            let setup = async {
                tokio::select! {
                    biased;
                    snapshot = live_rx.recv() => snapshot.map(|()| FollowSetup::Synced),
                    () = self.early_deadline(early) => Some(FollowSetup::EarlyDeadline),
                }
            };
            tokio::select! {
                ended = &mut work => break ended,
                batch = audit_rx.recv() => {
                    let Some(batch) = batch else {
                        continue;
                    };
                    if !self
                        .keep_batch(
                            key,
                            &batch,
                            &place,
                            &mut permit,
                            &mut stopped,
                            cycle,
                            changes,
                            &mut recorded,
                        )
                        .await
                    {
                        cycle.stop();
                        break (&mut work).await;
                    }
                }
                Some(setup) = setup, if !synced => {
                    match setup {
                        FollowSetup::Synced => {
                            synced = true;
                            if !self
                                .release_place(changes, &mut permit, &mut stopped, cycle)
                                .await
                            {
                                cycle.stop();
                                break (&mut work).await;
                            }
                        }
                        FollowSetup::EarlyDeadline => {
                            early_elapsed = true;
                            cycle.read().stop();
                            break (&mut work).await;
                        }
                    }
                }
                () = until_stopped(&mut stopped) => {
                    cycle.stop();
                    break (&mut work).await;
                }
            }
        };
        while let Ok(batch) = audit_rx.try_recv() {
            let _ = self
                .keep_batch(
                    key,
                    &batch,
                    &place,
                    &mut permit,
                    &mut stopped,
                    cycle,
                    changes,
                    &mut recorded,
                )
                .await;
        }
        let (result, withdrawn, retained) = read_ended(ended, &withdrawn);
        let pending = withdrawn.get(recorded..).unwrap_or(&[]);
        if !pending.is_empty() {
            let _ = self
                .keep_batch(
                    key,
                    pending,
                    &place,
                    &mut permit,
                    &mut stopped,
                    cycle,
                    changes,
                    &mut recorded,
                )
                .await;
        }
        if let Some(held) = permit {
            *place.permit.lock().unwrap_or_else(PoisonError::into_inner) = Some(held);
        }
        if self.stopping() {
            return None;
        }
        if early_elapsed && matches!(result, Err(ReadFailure::Stopped)) {
            return Some(ReadCycle::EarlyDeadline);
        }
        Some(ReadCycle::Finished(result, retained))
    }

    #[allow(clippy::too_many_arguments)]
    async fn keep_batch<'a>(
        &'a self,
        key: DeviceKey,
        batch: &[String],
        place: &ReadPlace,
        permit: &mut Option<OwnedSemaphorePermit>,
        stopped: &mut watch::Receiver<bool>,
        cycle: &CycleStop,
        changes: &mut Vec<PollerRecord<'a>>,
        recorded: &mut usize,
    ) -> bool {
        let held = self.hold_place(place, permit, stopped, cycle).await;
        *recorded += batch.len();
        self.audit_withdrawn(key, batch, changes).await;
        if !held {
            return false;
        }
        self.release_place(changes, permit, stopped, cycle).await
    }

    async fn audit_withdrawn<'a>(
        &'a self,
        key: DeviceKey,
        conversations: &[String],
        changes: &mut Vec<PollerRecord<'a>>,
    ) {
        let held = self.commands.holding(key).await;
        for conversations in conversations.chunks(WITHDRAWN_PER_RECORD) {
            changes.push(self.commands.poller_changed(
                key,
                PollerCause::Withdrawn {
                    conversations: conversations.to_vec(),
                },
                held.clone(),
                held.clone(),
                Ok(()),
            ));
        }
    }

    fn read_done(&self, key: DeviceKey, report: ReadReport) -> Pace {
        if report.moved {
            self.commands.note_shared_chats();
        }
        self.commands.set_sync(
            key,
            Some(PeerSync {
                state: if report.complete {
                    SyncState::Synced
                } else {
                    SyncState::Syncing
                },
                last_synced_ms: Some(self.inputs.wall.unix_milliseconds()),
                conversations: u64::try_from(report.conversations).ok(),
            }),
        );
        if report.complete {
            Pace::Settled
        } else {
            Pace::Continue
        }
    }

    fn unread(&self, key: DeviceKey, why: &Unread, intent: Option<PublicIntent>) -> Pace {
        let state = sync_state(why);
        let previous = self.commands.sync_of(&key);
        self.commands.set_sync(
            key,
            Some(PeerSync {
                state,
                last_synced_ms: previous.and_then(|sync| sync.last_synced_ms),
                conversations: previous.and_then(|sync| sync.conversations),
            }),
        );
        let pace = why.retry_pace(previous.map(|sync| sync.state), || {
            intent.filter(|_| self.commands.live_records.selected(key).is_some())
        });
        let focused_reconnect = matches!(pace, Pace::Reconnect(_));
        tracing::info!(peer = %hex(&key), why = ?why, focused_reconnect, "peer gateway read failed");
        pace
    }
}

#[derive(Debug)]
enum Unread {
    Storage,
    Status(NativeClientError),
    Away,
    Read(ReadFailure),
    ProbeExpired,
}

struct AskedStatus {
    status: Option<Result<(Status, String), NativeClientError>>,
    transition: Option<SlotTransition>,
    landed: Option<SlotOutcome>,
    stopped: bool,
    away: bool,
}
impl AskedStatus {
    fn stopped_before_dial() -> Self {
        Self {
            status: None,
            transition: None,
            landed: None,
            stopped: true,
            away: false,
        }
    }

    fn dial_failed(error: std::io::Error) -> Self {
        Self {
            away: RelayRefusal::carried(&error) == Some(RelayRefusal::Offline),
            status: Some(Err(NativeClientError::Io(error.kind()))),
            transition: None,
            landed: None,
            stopped: false,
        }
    }
}

async fn asked_status<S, C, P>(
    status: S,
    cycle_stopped: C,
    poller_stopped: &mut watch::Receiver<bool>,
    settle: P,
    noted: impl FnOnce() -> (Option<SlotTransition>, Option<SlotOutcome>),
) -> AskedStatus
where
    S: Future<Output = Result<NativePairingStatus, NativeClientError>>,
    C: Future<Output = ()>,
    P: Future<Output = ()>,
{
    let (status, stopped_early) = take_status(status, cycle_stopped, poller_stopped, settle).await;
    let (transition, landed) = noted();
    AskedStatus {
        status: Some(status.map(status_text)),
        transition,
        landed,
        stopped: stopped_early,
        away: false,
    }
}

fn status_text(status: NativePairingStatus) -> (Status, String) {
    match status {
        NativePairingStatus::Active {
            receiver,
            access_epoch,
            ..
        } => (
            Status::Active {
                receiver: receiver.as_str().to_owned(),
                access_epoch,
            },
            String::new(),
        ),
        NativePairingStatus::Terminal { cause, .. } => (
            Status::Ended,
            format!("terminal: {}", snake(&format!("{cause:?}"))),
        ),
        NativePairingStatus::Unclaimed { outcome, .. } => (
            Status::Ended,
            format!("unclaimed: {}", snake(&format!("{outcome:?}"))),
        ),
        NativePairingStatus::Pending(_)
        | NativePairingStatus::Claimed(_)
        | NativePairingStatus::Approved(_)
        | NativePairingStatus::Staging(_) => (Status::Waiting, String::new()),
    }
}

async fn take_status<S, C, P>(
    status: S,
    cycle_stopped: C,
    poller_stopped: &mut watch::Receiver<bool>,
    settle: P,
) -> (S::Output, bool)
where
    S: Future,
    C: Future<Output = ()>,
    P: Future<Output = ()>,
{
    tokio::pin!(status);
    tokio::pin!(cycle_stopped);
    tokio::pin!(settle);
    tokio::select! {
        answered = &mut status => return (answered, false),
        () = &mut cycle_stopped => {}
        () = until_stopped(poller_stopped) => {}
    }
    let answered = tokio::select! {
        answered = &mut status => Some(answered),
        () = &mut settle => None,
    };
    let answered = match answered {
        Some(answered) => answered,
        None => status.await,
    };
    (answered, true)
}

struct StatusRecord {
    cause: Option<PollerCause>,
    outcome: Result<(), &'static str>,
    answer: Option<Result<Status, NativeClientError>>,
}

fn status_record(asked: AskedStatus, before: &PeerHolding, after: &PeerHolding) -> StatusRecord {
    let outcome = status_outcome(asked.landed);
    let cause = match status_cause(asked.transition, asked.status.as_ref()) {
        Some(cause) if after != before || outcome.is_err() => Some(cause),
        _ => None,
    };
    let answer = if asked.stopped {
        None
    } else {
        asked.status.map(|status| status.map(|(status, _)| status))
    };
    StatusRecord {
        cause,
        outcome,
        answer,
    }
}

fn status_cause(
    transition: Option<SlotTransition>,
    status: Option<&Result<(Status, String), NativeClientError>>,
) -> Option<PollerCause> {
    Some(match transition? {
        SlotTransition::Approved => PollerCause::Approved,
        SlotTransition::Ended => PollerCause::Ended {
            detail: match status {
                Some(Ok((Status::Ended, detail))) => Some(detail.clone()),
                _ => None,
            },
        },
    })
}

fn status_outcome(landed: Option<SlotOutcome>) -> Result<(), &'static str> {
    match landed {
        Some(SlotOutcome::Landed) => Ok(()),
        Some(SlotOutcome::NotLanded) | None => Err("unavailable"),
    }
}

type Withdrawn = Arc<Mutex<Vec<String>>>;

type FinishedRead = (Result<ReadReport, ReadFailure>, bool);

fn spawn_read(
    read: impl FnOnce(&mut Vec<String>) -> FinishedRead + Send + 'static,
) -> (JoinHandle<FinishedRead>, Withdrawn) {
    let withdrawn = Arc::new(Mutex::new(Vec::new()));
    let work = nessa_telemetry::blocking({
        let withdrawn = withdrawn.clone();
        move || read(&mut withdrawn.lock().unwrap_or_else(PoisonError::into_inner))
    });
    (work, withdrawn)
}

pub fn read_granted_artifact(
    records: &Arc<PeerRecords>,
    record: &PeerRecord,
    receiver: &str,
    file: nessa_client_core::retained::PeerArtifact<'_>,
    clock: Arc<dyn MonotonicClock>,
) -> Result<Vec<u8>, ReadFailure> {
    let key = *record.key();
    let credential = records
        .slot(key)
        .load_credential()
        .map_err(|_| ReadFailure::Cache)?
        .ok_or(ReadFailure::Cache)?;
    let id = credential.credential().as_str().to_owned();
    let (secret, pin, _) = credential.into_enrollment().into_parts();
    let identity = NativeIdentity::restore(secret).map_err(|_| ReadFailure::Cache)?;
    nessa_client_core::retained::read_peer_artifact(
        ReaderAccess {
            role: ReaderRole::GrantedPeer,
            address: Some(record.address()),
            relay: record.relay(),
            identity: &identity,
            pin,
            credential: &id,
            receiver,
            access_epoch: 0,
            client_id: CLIENT_ID,
        },
        file,
        &clock,
        Duration::from_secs(15),
    )
}

pub fn open_granted(
    records: &Arc<PeerRecords>,
    record: &PeerRecord,
    receiver: &str,
    access_epoch: u64,
    conversation: &ConversationId,
    budget: Duration,
    clocks: &(Arc<dyn WallClock>, Arc<dyn MonotonicClock>),
) -> Result<(), ReadFailure> {
    let key = *record.key();
    let credential = records
        .slot(key)
        .load_credential()
        .map_err(|_| ReadFailure::Cache)?
        .ok_or(ReadFailure::Cache)?;
    let id = credential.credential().as_str().to_owned();
    let (secret, pin, _) = credential.into_enrollment().into_parts();
    let identity = NativeIdentity::restore(secret).map_err(|_| ReadFailure::Cache)?;
    let loaded = records.load_follow(&key).map_err(|_| ReadFailure::Cache)?;
    let keep = loaded
        .as_ref()
        .map(|follow| follow.rule.keep_bytes())
        .unwrap_or(FollowRule::none().keep_bytes());
    let stop = ReadStop::new();
    RetainedCache::open_without_replicating(
        ReaderAccess {
            role: ReaderRole::GrantedPeer,
            address: Some(record.address()),
            relay: record.relay(),
            identity: &identity,
            pin,
            credential: &id,
            receiver,
            access_epoch,
            client_id: CLIENT_ID,
        },
        conversation,
        &stop,
        budget,
        keep,
        clocks,
    )
}

fn read_ended(
    joined: Result<FinishedRead, JoinError>,
    withdrawn: &Mutex<Vec<String>>,
) -> (Result<ReadReport, ReadFailure>, Vec<String>, bool) {
    let withdrawn = std::mem::take(&mut *withdrawn.lock().unwrap_or_else(PoisonError::into_inner));
    let (result, retained) = joined.unwrap_or((Err(ReadFailure::Cache), false));
    (result, withdrawn, retained)
}

fn sync_state(why: &Unread) -> SyncState {
    match why {
        Unread::Status(NativeClientError::Io(_) | NativeClientError::Handshake(_))
        | Unread::Read(ReadFailure::Unreachable) => SyncState::Unreachable,
        Unread::Away | Unread::Read(ReadFailure::Away) => SyncState::Away,
        Unread::Read(ReadFailure::Quota) => SyncState::Quota,
        _ => SyncState::Failed,
    }
}

async fn until_stopped(stopped: &mut watch::Receiver<bool>) {
    let _ = stopped.wait_for(|stop| *stop).await;
}

impl Unread {
    fn retry_pace(
        &self,
        previous: Option<SyncState>,
        focused: impl FnOnce() -> Option<PublicIntent>,
    ) -> Pace {
        if previous == Some(SyncState::Synced) {
            return match self {
                Self::Read(ReadFailure::Unreachable) => {
                    focused().map_or(Pace::Failed, Pace::Reconnect)
                }
                _ => Pace::Failed,
            };
        }
        match self {
            Self::Read(ReadFailure::Unreachable | ReadFailure::Away) => Pace::Unreachable,
            Self::Away
            | Self::Status(NativeClientError::Handshake(PairingCryptoError::InvalidProof))
            | Self::Status(NativeClientError::Io(
                ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::NotConnected
                | ErrorKind::BrokenPipe
                | ErrorKind::UnexpectedEof
                | ErrorKind::TimedOut
                | ErrorKind::HostUnreachable
                | ErrorKind::NetworkUnreachable,
            )) => Pace::StatusUnreachable,
            _ => Pace::Failed,
        }
    }
}

enum Status {
    Active { receiver: String, access_epoch: u64 },
    Ended,
    Waiting,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Pace {
    Settled,
    Continue,
    Reconnect(PublicIntent),
    ProbeDeferred,
    Replaced,
    Unreachable,
    StatusUnreachable,
    Stopped,
    Waiting,
    Failed,
    Gone,
}

fn next_wait(
    policy: &PollPolicy,
    pace: Pace,
    failures: u32,
    draw: u32,
    seen_pending: bool,
) -> (Duration, u32) {
    let (base, failures) = match pace {
        Pace::Waiting if !seen_pending => (policy.interval / 8, 0),
        Pace::Settled | Pace::Waiting | Pace::Gone => (policy.interval, 0),
        Pace::Continue => (policy.interval / 8, 0),
        Pace::Reconnect(_) => (EARLY_RECONNECT.min(policy.interval / 8), 0),
        Pace::ProbeDeferred | Pace::Replaced => (Duration::ZERO, 0),
        Pace::Stopped => (policy.interval / 8, failures),
        Pace::Failed | Pace::Unreachable | Pace::StatusUnreachable => {
            let failures = failures.saturating_add(1);
            (
                policy
                    .interval
                    .saturating_mul(1 << failures.min(16))
                    .min(policy.backoff_cap),
                failures,
            )
        }
    };
    (jittered(base, draw).min(policy.backoff_cap), failures)
}

fn jittered(base: Duration, draw: u32) -> Duration {
    base.mul_f64(0.8 + f64::from(draw % 401) / 1000.0)
}

fn draw(entropy: &EnrollmentEntropySource) -> u32 {
    let mut bytes = [0u8; 4];
    match entropy().try_fill_bytes(&mut bytes) {
        Ok(()) => u32::from_le_bytes(bytes),
        Err(_) => 200,
    }
}

fn look_again_soon(listed: bool, running: bool, left: u64) -> bool {
    listed && (running || left == 0)
}

fn list_peers(changed: bool, since_list_ms: u64, interval_ms: u64) -> bool {
    changed || since_list_ms >= interval_ms
}

fn read_places(asked: usize) -> usize {
    asked.clamp(1, READS_AT_ONCE)
}

fn next_wake(listed: bool, due: impl Iterator<Item = u64>, now: u64, interval: Duration) -> u64 {
    let latest = now.saturating_add(millis(interval));
    if !listed {
        return latest;
    }
    due.min().unwrap_or(u64::MAX).min(latest)
}

fn millis(wait: Duration) -> u64 {
    u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)
}

fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                out.push('_');
            }
            out.push(character.to_ascii_lowercase());
        } else if character.is_ascii_alphanumeric() || character == '_' {
            out.push(character);
        } else {
            break;
        }
    }
    out
}

fn hex(key: &DeviceKey) -> String {
    key.bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/poller.rs"]
mod tests;
