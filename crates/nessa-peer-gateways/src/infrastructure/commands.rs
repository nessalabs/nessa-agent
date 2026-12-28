use super::audit::AUDIT_HEADROOM;
use super::connector::raced;
use super::records::{
    FollowFailure, ForgetFailure, PeerEntry, PeerPhase, PeerRecord, PeerRecords, PeerSlot,
    SlotFound, SlotRefusal, SlotSave,
};
use crate::application::{
    CacheState, PeerAudit, PeerAuditFuture, PeerAuditRecord, PeerConnector, PeerHolding, PeerState,
    PollerCause,
};
use nessa_auth_pairing::adapters::pairing::relay_key;
use nessa_auth_pairing::{
    adapters::pairing::rand, adapters::pairing::CryptoRng, adapters::pairing::ManualCode,
    adapters::pairing::PairingCryptoError, adapters::pairing::RngCore,
    application::pairing::PrivateStateError, domain::pairing::ConsentClass,
    domain::pairing::DeviceKey,
};
use nessa_auth_ports::domain::PrincipalId;
use nessa_client_core::pairing::{NativeClientError, NativeEnrollmentClient};
use nessa_client_core::retained::{FollowRule, ReadStop, HANDSHAKE};
use nessa_contract_machines::shapes::PeerErrorCode;
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_protocol::pairing::socket::{DeadlineStream, WAKE_TICK};
use nessa_protocol::pairing::EnrollmentChannel;
use nessa_protocol::relay::{RelayAddress, DIRECT_HEAD_START};
use nessa_timer::clock;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::{
    future::Future,
    io,
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore, TryAcquireError};
use uuid::Uuid;

pub trait EnrollmentEntropy: RngCore + CryptoRng + Send + 'static {}
impl<T: RngCore + CryptoRng + Send + 'static> EnrollmentEntropy for T {}

pub type EnrollmentEntropySource = Arc<dyn Fn() -> Box<dyn EnrollmentEntropy> + Send + Sync>;

pub const CONNECT: Duration = Duration::from_secs(5);
pub const AUDIT_DEADLINE: Duration = Duration::from_secs(5);
pub const PREEMPT: Duration = Duration::from_secs(10);
const _: () = assert!(PREEMPT.as_millis() >= 2 * HANDSHAKE.as_millis());

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeerError {
    Busy,
    Unreachable,
    InvitationRefused,
    WrongInvitation,
    OwnGateway,
    Exists,
    Capacity,
    NotFound,
    Unavailable,
    AuditUnavailable,
}
impl PeerError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Busy => PeerErrorCode::Busy,
            Self::Unreachable => PeerErrorCode::PeerUnreachable,
            Self::InvitationRefused => PeerErrorCode::PeerInvitationRefused,
            Self::WrongInvitation => PeerErrorCode::PeerWrongInvitation,
            Self::OwnGateway => PeerErrorCode::PeerOwnGateway,
            Self::Exists => PeerErrorCode::PeerExists,
            Self::Capacity => PeerErrorCode::PeerLimitReached,
            Self::NotFound => PeerErrorCode::PeerNotFound,
            Self::Unavailable => PeerErrorCode::Unavailable,
            Self::AuditUnavailable => PeerErrorCode::AuditUnavailable,
        }
        .as_str()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncState {
    Waiting,
    Synced,
    Syncing,
    Unreachable,
    Away,
    Failed,
    Quota,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeerSync {
    pub state: SyncState,
    pub last_synced_ms: Option<u64>,
    pub conversations: Option<u64>,
}

pub struct PeerCommands {
    pub(super) live_records: super::live_record::LiveRecordSlot,
    pub(super) records: Arc<PeerRecords>,
    pub(super) clock: Arc<dyn MonotonicClock>,
    audit: Arc<dyn PeerAudit>,
    connector: Arc<dyn PeerConnector>,
    entropy: EnrollmentEntropySource,
    record_set: Arc<Semaphore>,
    audit_room: Arc<Semaphore>,
    peers: Mutex<PeerTurns>,
    syncs: Mutex<HashMap<DeviceKey, PeerSync>>,
    shared_chats: watch::Sender<u64>,
    running: watch::Sender<Admission>,
}

struct PeerTurns {
    closed: bool,
    peers: HashMap<DeviceKey, PeerTurn>,
    #[cfg(any(test, feature = "test-support"))]
    first_cycles: HashMap<DeviceKey, Arc<ReadStop>>,
}

struct PeerTurn {
    turn: Arc<Semaphore>,
    cycle: Option<Arc<CycleStop>>,
}
impl PeerTurn {
    fn new() -> Self {
        Self {
            turn: Arc::new(Semaphore::new(1)),
            cycle: None,
        }
    }
}

fn open_slot(turns: &mut PeerTurns, key: DeviceKey) -> Option<&mut PeerTurn> {
    if turns.closed {
        return None;
    }
    Some(turns.peers.entry(key).or_insert_with(PeerTurn::new))
}

pub(super) struct CycleStop {
    read: Arc<ReadStop>,
    woken: watch::Sender<bool>,
}
impl CycleStop {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            read: ReadStop::new(),
            woken: watch::channel(false).0,
        })
    }
    pub(super) fn stop(&self) {
        self.woken.send_replace(true);
        self.read.stop();
    }
    pub(super) fn read(&self) -> &Arc<ReadStop> {
        &self.read
    }
    pub(super) async fn stopped(&self) {
        let mut woken = self.woken.subscribe();
        let _ = woken.wait_for(|stopped| *stopped).await;
    }
}

pub(super) struct CycleTurn {
    commands: Arc<PeerCommands>,
    key: DeviceKey,
    permit: Option<OwnedSemaphorePermit>,
}
impl Drop for CycleTurn {
    fn drop(&mut self) {
        let mut turns = self
            .commands
            .peers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = turns.peers.get_mut(&self.key) {
            slot.cycle = None;
        }
        drop(self.permit.take());
        take_free_turn(&mut turns, self.key);
    }
}

fn take_free_turn(turns: &mut PeerTurns, key: DeviceKey) {
    let free = turns
        .peers
        .get(&key)
        .is_some_and(|slot| slot.cycle.is_none() && Arc::strong_count(&slot.turn) == 1);
    if free {
        turns.peers.remove(&key);
    }
}
pub(super) enum OwnerTurn {
    Taken(OwnedSemaphorePermit),
    Cycle(Arc<CycleStop>, Arc<Semaphore>),
    Busy,
    Closed,
}

#[derive(Clone, Copy, Default)]
struct Admission {
    closed: bool,
    running: usize,
}

struct Running<'a>(&'a watch::Sender<Admission>);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.send_modify(|admission| {
            admission.running = admission.running.saturating_sub(1);
        });
    }
}
impl PeerCommands {
    pub fn new(
        records: Arc<PeerRecords>,
        clock: Arc<dyn MonotonicClock>,
        audit: Arc<dyn PeerAudit>,
        connector: Arc<dyn PeerConnector>,
        entropy: EnrollmentEntropySource,
    ) -> Self {
        Self {
            live_records: super::live_record::LiveRecordSlot::new(false),
            records,
            clock,
            audit,
            connector,
            entropy,
            record_set: Arc::new(Semaphore::new(1)),
            audit_room: Arc::new(Semaphore::new(AUDIT_HEADROOM)),
            peers: Mutex::new(PeerTurns {
                closed: false,
                peers: HashMap::new(),
                #[cfg(any(test, feature = "test-support"))]
                first_cycles: HashMap::new(),
            }),
            syncs: Mutex::new(HashMap::new()),
            shared_chats: watch::channel(0).0,
            running: watch::channel(Admission::default()).0,
        }
    }
    pub fn with_live_records(mut self, enabled: bool) -> Self {
        self.live_records = super::live_record::LiveRecordSlot::new(enabled);
        self
    }

    pub fn live_records_enabled(&self) -> bool {
        self.live_records.enabled()
    }

    pub fn live_record_changes(&self) -> watch::Receiver<u64> {
        self.live_records.changes()
    }

    pub fn hold_live_record(
        &self,
        selection: super::PeerLiveRecordSelection,
    ) -> Option<super::LiveRecordView> {
        self.live_records.hold(selection)
    }

    pub fn shared_chat_changes(&self) -> watch::Receiver<u64> {
        let mut changes = self.shared_chats.subscribe();
        changes.borrow_and_update();
        changes
    }
    pub(crate) fn note_shared_chats(&self) {
        self.shared_chats
            .send_modify(|generation| *generation = generation.saturating_add(1));
    }
    pub fn records(&self) -> &Arc<PeerRecords> {
        &self.records
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn active_read_stop(&self, key: &DeviceKey) -> Option<Arc<ReadStop>> {
        let turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        turns
            .peers
            .get(key)?
            .cycle
            .as_ref()
            .map(|cycle| Arc::clone(cycle.read()))
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn first_read_stop(&self, key: &DeviceKey) -> Option<Arc<ReadStop>> {
        self.peers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first_cycles
            .get(key)
            .cloned()
    }
    pub(super) fn try_cycle_turn(
        self: &Arc<Self>,
        key: DeviceKey,
        cycle: &Arc<CycleStop>,
    ) -> Option<CycleTurn> {
        let mut turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        let slot = open_slot(&mut turns, key)?;
        let permit = slot.turn.clone().try_acquire_owned().ok()?;
        slot.cycle = Some(cycle.clone());
        #[cfg(any(test, feature = "test-support"))]
        turns
            .first_cycles
            .entry(key)
            .or_insert_with(|| cycle.read().clone());
        Some(CycleTurn {
            commands: self.clone(),
            key,
            permit: Some(permit),
        })
    }
    pub(super) fn stop_all_cycles(&self) {
        let turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        for slot in turns.peers.values() {
            if let Some(cycle) = &slot.cycle {
                cycle.stop();
            }
        }
    }
    fn try_record_set(&self) -> Result<OwnedSemaphorePermit, PeerError> {
        match self.record_set.clone().try_acquire_owned() {
            Ok(permit) => Ok(permit),
            Err(TryAcquireError::Closed) => Err(PeerError::Unavailable),
            Err(TryAcquireError::NoPermits) => Err(PeerError::Busy),
        }
    }
    async fn peer_turn(&self, key: DeviceKey) -> Result<OwnedSemaphorePermit, PeerError> {
        let (cycle, turn) = match self.try_peer_turn(key) {
            OwnerTurn::Taken(permit) => return Ok(permit),
            OwnerTurn::Cycle(cycle, turn) => (cycle, turn),
            OwnerTurn::Busy => return Err(PeerError::Busy),
            OwnerTurn::Closed => return Err(PeerError::Unavailable),
        };
        cycle.stop();
        let waiting = Arc::clone(&turn);
        let acquired = self.within(PREEMPT, || waiting.acquire_owned()).await;
        let outcome = match &acquired {
            Some(Ok(_)) => None,
            Some(Err(_)) => Some(PeerError::Unavailable),
            None => Some(PeerError::Busy),
        };
        if outcome.is_some() {
            drop(turn);
            drop(cycle);
            let mut turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
            take_free_turn(&mut turns, key);
        }
        match acquired {
            Some(Ok(permit)) => Ok(permit),
            Some(Err(_)) => Err(PeerError::Unavailable),
            None => Err(PeerError::Busy),
        }
    }
    fn end_peer_turn(&self, key: DeviceKey, permit: OwnedSemaphorePermit) {
        let mut turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        drop(permit);
        take_free_turn(&mut turns, key);
    }
}

struct EndedTurn<'a> {
    commands: &'a PeerCommands,
    key: DeviceKey,
    permit: Option<OwnedSemaphorePermit>,
}
impl Drop for EndedTurn<'_> {
    fn drop(&mut self) {
        if let Some(permit) = self.permit.take() {
            self.commands.end_peer_turn(self.key, permit);
        }
    }
}
impl PeerCommands {
    pub(super) fn try_peer_turn(&self, key: DeviceKey) -> OwnerTurn {
        let mut turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        if turns.closed {
            return OwnerTurn::Closed;
        }
        let slot = turns.peers.entry(key).or_insert_with(PeerTurn::new);
        match slot.turn.clone().try_acquire_owned() {
            Ok(permit) => OwnerTurn::Taken(permit),
            Err(TryAcquireError::Closed) => OwnerTurn::Closed,
            Err(TryAcquireError::NoPermits) => match &slot.cycle {
                Some(cycle) => OwnerTurn::Cycle(Arc::clone(cycle), Arc::clone(&slot.turn)),
                None => OwnerTurn::Busy,
            },
        }
    }
    pub async fn close(&self, limit: Duration) -> bool {
        self.running
            .send_modify(|admission| admission.closed = true);
        {
            let mut turns = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
            turns.closed = true;
            self.record_set.close();
            for slot in turns.peers.values() {
                slot.turn.close();
            }
        }
        let mut running = self.running.subscribe();
        let finished = self
            .within(limit, || async move {
                let _ = running.wait_for(|admission| admission.running == 0).await;
            })
            .await
            .is_some();
        if !finished {
            tracing::error!(
                running = self.running.borrow().running,
                "peer commands still running at shutdown; their outcomes may not be audited"
            );
        }
        finished
    }
    pub(super) fn set_sync(&self, key: DeviceKey, sync: Option<PeerSync>) {
        let mut syncs = self.syncs.lock().unwrap_or_else(PoisonError::into_inner);
        match sync {
            Some(sync) => {
                syncs.insert(key, sync);
            }
            None => {
                syncs.remove(&key);
            }
        }
    }
    pub(super) fn keep_syncs(&self, live: &[DeviceKey]) {
        self.syncs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|key, _| live.contains(key));
    }
    pub(super) fn sync_of(&self, key: &DeviceKey) -> Option<PeerSync> {
        self.syncs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .copied()
    }
    pub async fn enroll(
        &self,
        address: SocketAddr,
        relay: Option<RelayAddress>,
        code: ManualCode,
        initiator: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        self.audited(
            Command::Enroll {
                address,
                relay: relay.clone(),
            },
            initiator,
            self.enroll_turn(address, relay, code),
        )
        .await
    }
    async fn enroll_turn(
        &self,
        address: SocketAddr,
        relay: Option<RelayAddress>,
        code: ManualCode,
    ) -> (Result<PeerEntry, PeerError>, Evidence) {
        let _set = match self.try_record_set() {
            Ok(permit) => permit,
            Err(refused) => return (Err(refused), Evidence::not_read(None)),
        };
        let slot = Arc::new(self.records.enrolling(address, relay.clone()));
        let outcome = self.enroll_with(address, code, slot.clone()).await;
        (outcome, Evidence::of_slot(&slot, address, relay))
    }
    async fn enroll_with(
        &self,
        address: SocketAddr,
        code: ManualCode,
        slot: Arc<PeerSlot>,
    ) -> Result<PeerEntry, PeerError> {
        let stream = self.connect(address).await?;
        let client = NativeEnrollmentClient::enrolling(
            ConsentClass::PeerRead,
            slot.clone(),
            self.clock.clone(),
        );
        let enrolled = client.enroll(stream, code, Entropy((self.entropy)())).await;
        client.shutdown().await;
        match enrolled {
            Ok(_) => {}
            Err(NativeClientError::Storage(PrivateStateError::Conflict)) => {
                return Err(match slot.refusal() {
                    Some(SlotRefusal::Exists) => PeerError::Exists,
                    Some(SlotRefusal::OwnGateway) => PeerError::OwnGateway,
                    Some(SlotRefusal::Capacity) => PeerError::Capacity,
                    None => PeerError::Unavailable,
                })
            }
            Err(error) => return Err(enrollment_refusal(error)),
        }
        let peer = slot.peer().ok_or(PeerError::Unavailable)?;
        self.blocking(move |records| records.get(&peer))
            .await?
            .ok_or(PeerError::Unavailable)
    }
    async fn connect(&self, address: SocketAddr) -> Result<TcpStream, PeerError> {
        self.dial(address).await.map_err(|_| PeerError::Unreachable)
    }
    pub(super) async fn dial(&self, address: SocketAddr) -> io::Result<TcpStream> {
        self.within(CONNECT, || self.connector.connect(address))
            .await
            .unwrap_or_else(|| Err(io::ErrorKind::TimedOut.into()))
    }
    pub(super) async fn dial_peer(&self, record: &PeerRecord) -> io::Result<TcpStream> {
        let relay = record.relay().zip(relay_key(record.pin()));
        let address = record.address();
        let refused = Mutex::new(None);
        let dialed = self
            .within(CONNECT, || {
                let leg =
                    relay.map(|(relay, key)| async move { self.connector.relay(relay, key).await });
                raced(
                    self.connector.connect(address),
                    leg,
                    self.after(DIRECT_HEAD_START),
                    &refused,
                )
            })
            .await;
        dialed.unwrap_or_else(|| {
            let refused = refused.into_inner().unwrap_or_else(PoisonError::into_inner);
            Err(refused.unwrap_or_else(|| io::ErrorKind::TimedOut.into()))
        })
    }

    pub async fn open_peer_discovery<T: Send + 'static>(
        &self,
        key: DeviceKey,
        exchange: impl FnOnce(
                &PeerRecord,
                &mut EnrollmentChannel<DeadlineStream>,
            ) -> Result<T, NativeClientError>
            + Send
            + 'static,
    ) -> Result<T, PeerError> {
        let found = self
            .blocking(move |records| records.get(&key))
            .await?
            .ok_or(PeerError::Unavailable)?;
        let PeerEntry::Readable(record) = found else {
            return Err(PeerError::Unavailable);
        };
        let PeerPhase::Active { credential, .. } = record.phase() else {
            return Err(PeerError::Unavailable);
        };
        let credential = credential.clone();
        let stream = self
            .dial_peer(&record)
            .await
            .map_err(|_| PeerError::Unreachable)?;
        let client = NativeEnrollmentClient::enrolling(
            ConsentClass::PeerRead,
            Arc::new(self.records.slot(key)),
            self.clock.clone(),
        );
        client
            .open_discovery(stream, record.intent(), credential, move |channel| {
                exchange(&record, channel)
            })
            .await
            .map_err(|_| PeerError::Unavailable)
    }
    fn after(&self, limit: Duration) -> impl Future<Output = ()> + '_ {
        let end = self
            .clock
            .elapsed_ms()
            .saturating_add(u64::try_from(limit.as_millis()).unwrap_or(u64::MAX));
        async move {
            while self.clock.elapsed_ms() < end {
                clock::sleep(WAKE_TICK).await;
            }
        }
    }
    async fn within<F: Future>(
        &self,
        limit: Duration,
        start: impl FnOnce() -> F,
    ) -> Option<F::Output> {
        let deadline = self
            .clock
            .elapsed_ms()
            .saturating_add(u64::try_from(limit.as_millis()).unwrap_or(u64::MAX));
        let work = start();
        tokio::pin!(work);
        loop {
            tokio::select! {
                biased;
                answered = &mut work => {
                    return (self.clock.elapsed_ms() < deadline).then_some(answered);
                }
                () = clock::sleep(WAKE_TICK) => {
                    if self.clock.elapsed_ms() >= deadline {
                        return None;
                    }
                }
            }
        }
    }
    async fn keep(&self, record: PeerAuditRecord) -> bool {
        let deadline = self
            .clock
            .elapsed_ms()
            .saturating_add(u64::try_from(AUDIT_DEADLINE.as_millis()).unwrap_or(u64::MAX));
        let acquire = Arc::clone(&self.audit_room).acquire_owned();
        tokio::pin!(acquire);
        let place = loop {
            tokio::select! {
                biased;
                acquired = &mut acquire => {
                    if self.clock.elapsed_ms() >= deadline {
                        return false;
                    }
                    match acquired {
                        Ok(place) => break place,
                        Err(_) => return false,
                    }
                }
                () = clock::sleep(WAKE_TICK) => {
                    if self.clock.elapsed_ms() >= deadline {
                        return false;
                    }
                }
            }
        };
        let mut answer = self.audit.record(record);
        loop {
            tokio::select! {
                biased;
                result = &mut answer => {
                    let in_time = self.clock.elapsed_ms() < deadline;
                    return in_time && result.is_ok();
                }
                () = clock::sleep(WAKE_TICK) => {
                    if self.clock.elapsed_ms() >= deadline {
                        break;
                    }
                }
            }
        }
        tokio::spawn(async move {
            let _place = place;
            let _ = answer.await;
        });
        false
    }
    pub async fn list(&self) -> Result<Vec<(PeerEntry, Option<PeerSync>)>, PeerError> {
        let entries = self.blocking(|records| records.list()).await?;
        Ok(entries
            .into_iter()
            .map(|entry| {
                let sync = match &entry {
                    PeerEntry::Readable(record) if record.phase() != &PeerPhase::Revoked => {
                        Some(self.sync_of(record.key()).unwrap_or(PeerSync {
                            state: SyncState::Waiting,
                            last_synced_ms: None,
                            conversations: None,
                        }))
                    }
                    _ => None,
                };
                (entry, sync)
            })
            .collect())
    }
    pub async fn forget(
        &self,
        key: DeviceKey,
        initiator: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        self.audited(
            Command::Forget { peer: key },
            initiator,
            self.forget_turn(key),
        )
        .await
    }
    async fn forget_turn(&self, key: DeviceKey) -> (Result<PeerEntry, PeerError>, Evidence) {
        let not_read = Evidence::not_read(Some(key));
        let _set = match self.try_record_set() {
            Ok(permit) => permit,
            Err(refused) => return (Err(refused), not_read),
        };
        let _permit = match self.peer_turn(key).await {
            Ok(permit) => EndedTurn {
                commands: self,
                key,
                permit: Some(permit),
            },
            Err(refused) => return (Err(refused), not_read),
        };
        let found = match self.blocking(move |records| records.get(&key)).await {
            Ok(Some(found)) => found,
            Ok(None) => {
                return (
                    Err(PeerError::NotFound),
                    Evidence::unchanged(key, PeerState::Absent),
                )
            }
            Err(error) => return (Err(error), not_read),
        };
        let before = state_of(&found);
        let records = self.records.clone();
        let removed = nessa_telemetry::blocking(move || records.forget(&key))
            .await
            .unwrap_or(Err(ForgetFailure::Record(PrivateStateError::Unavailable)));
        let (after, outcome) = match removed {
            Ok(Some(entry)) => {
                self.set_sync(key, None);
                self.note_shared_chats();
                (PeerState::Absent, Ok(entry))
            }
            Ok(None) => (PeerState::Absent, Err(PeerError::NotFound)),
            Err(ForgetFailure::Cache(PrivateStateError::Uncertain)) => (
                PeerState::CacheUnconfirmed {
                    record: Box::new(before.clone()),
                },
                Err(PeerError::Unavailable),
            ),
            Err(ForgetFailure::Record(PrivateStateError::Uncertain)) => {
                (PeerState::Unknown, Err(PeerError::Unavailable))
            }
            Err(ForgetFailure::Cache(_) | ForgetFailure::Record(_)) => {
                (before.clone(), Err(PeerError::Unavailable))
            }
        };
        (
            outcome,
            Evidence {
                peer: Some(key),
                before,
                after,
                follow: None,
            },
        )
    }
    pub async fn follow(
        &self,
        key: DeviceKey,
        rule: FollowRule,
        initiator: &PrincipalId,
    ) -> Result<FollowChoice, PeerError> {
        self.audited(
            Command::Follow {
                peer: key,
                conversations: rule.conversations().to_vec(),
                keep_bytes: rule.keep_bytes(),
            },
            initiator,
            self.follow_turn(key, rule),
        )
        .await
    }
    async fn follow_turn(
        &self,
        key: DeviceKey,
        rule: FollowRule,
    ) -> (Result<FollowChoice, PeerError>, Evidence) {
        let not_read = Evidence::not_read(Some(key));
        let _set = match self.try_record_set() {
            Ok(permit) => permit,
            Err(refused) => return (Err(refused), not_read),
        };
        let _permit = match self.peer_turn(key).await {
            Ok(permit) => EndedTurn {
                commands: self,
                key,
                permit: Some(permit),
            },
            Err(refused) => return (Err(refused), not_read),
        };
        let records = self.records.clone();
        let rule_for_store = rule.clone();
        let applied = nessa_telemetry::blocking(move || {
            let entry = records.get(&key).map_err(FollowFailure::Storage)?;
            let state = entry.as_ref().map(state_of);
            let result = records.apply_follow(&key, &rule_for_store)?;
            Ok((state, result))
        })
        .await
        .unwrap_or(Err(FollowFailure::Storage(PrivateStateError::Unavailable)));
        let records = self.records.clone();
        let loaded = nessa_telemetry::blocking(move || records.load_follow(&key))
            .await
            .unwrap_or(Err(PrivateStateError::Unavailable));
        let stored = match &loaded {
            Ok(Some(loaded)) => Some(loaded.rule.clone()),
            _ => None,
        };
        match applied {
            Ok((state, result)) => {
                if result.replica_reset {
                    self.note_shared_chats();
                }
                let state = state.unwrap_or(PeerState::Absent);
                (
                    Ok(FollowChoice {
                        rule: result.after.clone(),
                        replica_reset: result.replica_reset,
                    }),
                    Evidence {
                        peer: Some(key),
                        before: state.clone(),
                        after: state,
                        follow: Some(FollowAudit {
                            before: result.before,
                            after: Some(result.after),
                            replica_reset: result.replica_reset,
                            replica_reset_durable: result.replica_reset,
                        }),
                    },
                )
            }
            Err(FollowFailure::Missing) => (
                Err(PeerError::NotFound),
                Evidence {
                    peer: Some(key),
                    before: PeerState::Absent,
                    after: PeerState::Absent,
                    follow: Some(FollowAudit {
                        before: None,
                        after: None,
                        replica_reset: false,
                        replica_reset_durable: false,
                    }),
                },
            ),
            Err(FollowFailure::Unreadable) => (
                Err(PeerError::Unavailable),
                Evidence {
                    follow: Some(FollowAudit {
                        before: stored.clone(),
                        after: stored,
                        replica_reset: false,
                        replica_reset_durable: false,
                    }),
                    ..Evidence::unchanged(key, PeerState::Unreadable)
                },
            ),
            Err(FollowFailure::Transition {
                before,
                replica_reset,
                replica_reset_durable,
                ..
            }) => (
                Err(PeerError::Unavailable),
                Evidence {
                    peer: Some(key),
                    before: PeerState::Unknown,
                    after: PeerState::Unknown,
                    follow: Some(FollowAudit {
                        before,
                        after: stored,
                        replica_reset,
                        replica_reset_durable,
                    }),
                },
            ),
            Err(FollowFailure::Storage(_)) => (
                Err(PeerError::Unavailable),
                Evidence {
                    peer: Some(key),
                    before: PeerState::Unknown,
                    after: PeerState::Unknown,
                    follow: Some(FollowAudit {
                        before: None,
                        after: stored,
                        replica_reset: false,
                        replica_reset_durable: false,
                    }),
                },
            ),
        }
    }
    pub async fn relay(
        &self,
        key: DeviceKey,
        relay: Option<RelayAddress>,
        initiator: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        self.audited(
            Command::Relay {
                peer: key,
                relay: relay.clone(),
            },
            initiator,
            self.relay_turn(key, relay),
        )
        .await
    }
    async fn relay_turn(
        &self,
        key: DeviceKey,
        relay: Option<RelayAddress>,
    ) -> (Result<PeerEntry, PeerError>, Evidence) {
        let not_read = Evidence::not_read(Some(key));
        let _set = match self.try_record_set() {
            Ok(permit) => permit,
            Err(refused) => return (Err(refused), not_read),
        };
        let _permit = match self.peer_turn(key).await {
            Ok(permit) => EndedTurn {
                commands: self,
                key,
                permit: Some(permit),
            },
            Err(refused) => return (Err(refused), not_read),
        };
        let records = self.records.clone();
        let set = nessa_telemetry::blocking(move || records.set_relay(&key, relay))
            .await
            .unwrap_or(Err(PrivateStateError::Unavailable));
        match set {
            Ok(Some((found, written))) => {
                let before = state_of(&PeerEntry::Readable(Box::new(found)));
                match written {
                    Ok(left) => {
                        let entry = PeerEntry::Readable(Box::new(left));
                        let after = state_of(&entry);
                        (
                            Ok(entry),
                            Evidence {
                                peer: Some(key),
                                before,
                                after,
                                follow: None,
                            },
                        )
                    }
                    Err(PrivateStateError::Uncertain) => (
                        Err(PeerError::Unavailable),
                        Evidence {
                            peer: Some(key),
                            before,
                            after: PeerState::Unknown,
                            follow: None,
                        },
                    ),
                    Err(_) => (
                        Err(PeerError::Unavailable),
                        Evidence::unchanged(key, before),
                    ),
                }
            }
            Ok(None) => (
                Err(PeerError::NotFound),
                Evidence::unchanged(key, PeerState::Absent),
            ),
            Err(PrivateStateError::Corrupt) => (
                Err(PeerError::Unavailable),
                Evidence::unchanged(key, PeerState::Unreadable),
            ),
            Err(_) => (Err(PeerError::Unavailable), not_read),
        }
    }
    async fn audited<T>(
        &self,
        command: Command,
        initiator: &PrincipalId,
        turn: impl Future<Output = (Result<T, PeerError>, Evidence)>,
    ) -> Result<T, PeerError> {
        let admitted = self.running.send_if_modified(|admission| {
            if admission.closed {
                return false;
            }
            admission.running += 1;
            true
        });
        if !admitted {
            tracing::warn!(command = command.name(), target = %command.target(),
                initiator = initiator.as_str(), "peer command refused: shutting down");
            return Err(PeerError::Unavailable);
        }
        let _running = Running(&self.running);
        let operation = Uuid::new_v4();
        let requested = match &command {
            Command::Enroll { address, relay } => PeerAuditRecord::EnrollRequested {
                operation,
                initiator: initiator.clone(),
                address: *address,
                relay: relay.clone(),
            },
            Command::Forget { peer } => PeerAuditRecord::ForgetRequested {
                operation,
                initiator: initiator.clone(),
                peer: *peer,
            },
            Command::Relay { peer, relay } => PeerAuditRecord::RelayRequested {
                operation,
                initiator: initiator.clone(),
                peer: *peer,
                relay: relay.clone(),
            },
            Command::Follow {
                peer,
                conversations,
                keep_bytes,
            } => PeerAuditRecord::FollowRequested {
                operation,
                initiator: initiator.clone(),
                peer: *peer,
                conversations: conversations.clone(),
                keep_bytes: *keep_bytes,
            },
        };
        if !self.keep(requested).await {
            tracing::error!(command = command.name(), target = %command.target(),
                initiator = initiator.as_str(), operation = %operation,
                "peer command not started: audit unavailable");
            return Err(PeerError::AuditUnavailable);
        }
        let (outcome, evidence) = turn.await;
        let answer = outcome.as_ref().map(|_| ()).map_err(|error| error.code());
        let peer = evidence.peer.as_ref().map(hex).unwrap_or_default();
        let finished = match &command {
            Command::Enroll { address, relay } => PeerAuditRecord::EnrollFinished {
                operation,
                initiator: initiator.clone(),
                address: *address,
                relay: relay.clone(),
                peer: evidence.peer,
                before: evidence.before,
                after: evidence.after.clone(),
                outcome: answer,
            },
            Command::Forget { peer } => PeerAuditRecord::ForgetFinished {
                operation,
                initiator: initiator.clone(),
                peer: *peer,
                before: evidence.before,
                after: evidence.after.clone(),
                outcome: answer,
            },
            Command::Relay { peer, relay } => PeerAuditRecord::RelayFinished {
                operation,
                initiator: initiator.clone(),
                peer: *peer,
                relay: relay.clone(),
                before: evidence.before,
                after: evidence.after.clone(),
                outcome: answer,
            },
            Command::Follow { peer, .. } => {
                let follow = evidence.follow.clone();
                PeerAuditRecord::FollowFinished {
                    operation,
                    initiator: initiator.clone(),
                    peer: *peer,
                    before_conversations: follow
                        .as_ref()
                        .and_then(|item| item.before.as_ref())
                        .map(|rule| rule.conversations().to_vec()),
                    before_keep_bytes: follow
                        .as_ref()
                        .and_then(|item| item.before.as_ref())
                        .map(|rule| rule.keep_bytes()),
                    after_conversations: follow
                        .as_ref()
                        .and_then(|item| item.after.as_ref())
                        .map(|rule| rule.conversations().to_vec()),
                    after_keep_bytes: follow
                        .as_ref()
                        .and_then(|item| item.after.as_ref())
                        .map(|rule| rule.keep_bytes()),
                    replica_reset: follow.as_ref().is_some_and(|item| item.replica_reset),
                    replica_reset_durable: follow.is_some_and(|item| item.replica_reset_durable),
                    before: evidence.before,
                    after: evidence.after.clone(),
                    outcome: answer,
                }
            }
        };
        if !self.keep(finished).await {
            tracing::error!(command = command.name(), target = %command.target(), peer = %peer,
                initiator = initiator.as_str(), operation = %operation,
                outcome = ?answer, after = ?evidence.after,
                "peer command outcome not audited");
            return Err(PeerError::AuditUnavailable);
        }
        tracing::info!(command = command.name(), target = %command.target(), peer = %peer,
            initiator = initiator.as_str(), operation = %operation,
            outcome = ?answer, "peer command finished");
        outcome
    }
    pub(super) async fn holding(&self, key: DeviceKey) -> PeerHolding {
        let records = self.records.clone();
        nessa_telemetry::blocking(move || PeerHolding {
            record: match records.get(&key) {
                Ok(Some(entry)) => state_of(&entry),
                Ok(None) => PeerState::Absent,
                Err(_) => PeerState::Unknown,
            },
            cache: match records.has_cache(&key) {
                Ok(true) => CacheState::Present,
                Ok(false) => CacheState::Absent,
                Err(_) => CacheState::Unknown,
            },
        })
        .await
        .unwrap_or(PeerHolding {
            record: PeerState::Unknown,
            cache: CacheState::Unknown,
        })
    }
    pub(super) fn poller_changed(
        &self,
        peer: DeviceKey,
        cause: PollerCause,
        before: PeerHolding,
        after: PeerHolding,
        outcome: Result<(), &'static str>,
    ) -> PollerRecord<'_> {
        if matches!(
            cause,
            PollerCause::Withdrawn { .. }
                | PollerCause::ResetRequired
                | PollerCause::CacheDamaged
                | PollerCause::Ended { .. }
        ) {
            self.note_shared_chats();
        }
        let operation = Uuid::new_v4();
        let name = format!("{cause:?}");
        let kept = self.audit.record(PeerAuditRecord::PollerChanged {
            operation,
            peer,
            cause,
            before,
            after: after.clone(),
            outcome,
        });
        PollerRecord {
            peer,
            operation,
            name,
            after,
            outcome,
            kept,
        }
    }
    pub(super) async fn poller_kept<'a>(
        &self,
        mut records: Vec<PollerRecord<'a>>,
        stopped: &mut watch::Receiver<bool>,
        cycle: Option<&CycleStop>,
    ) -> Vec<PollerRecord<'a>> {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Answer {
            Pending,
            Kept,
            Refused,
        }
        let mut answer = vec![Answer::Pending; records.len()];
        let waiting = (&mut records, &mut answer);
        self.within(AUDIT_DEADLINE, move || async move {
            for (record, answer) in waiting.0.iter_mut().zip(waiting.1.iter_mut()) {
                *answer = if (&mut record.kept).await.is_ok() {
                    Answer::Kept
                } else {
                    Answer::Refused
                };
            }
        })
        .await;
        for (record, answer) in records.iter().zip(&answer) {
            let (peer, operation, cause) = (hex(&record.peer), record.operation, &record.name);
            if *answer == Answer::Kept {
                tracing::info!(peer = %peer, operation = %operation, cause = %cause,
                    after = ?record.after, outcome = ?record.outcome, "peer gateway poller change");
            } else {
                tracing::error!(peer = %peer, operation = %operation, cause = %cause,
                    after = ?record.after, outcome = ?record.outcome,
                    "peer gateway poller change not audited; the change stands");
            }
        }
        let mut pending = Vec::new();
        let mut hand_back = false;
        for (mut record, answer) in records.into_iter().zip(answer) {
            if answer != Answer::Pending {
                continue;
            }
            if hand_back {
                pending.push(record);
                continue;
            }
            let mut peer_stopped = std::pin::pin!(async {
                if let Some(cycle) = cycle {
                    cycle.stopped().await;
                } else {
                    std::future::pending::<()>().await;
                }
            });
            tokio::select! {
                biased;
                _ = stopped.wait_for(|stop| *stop) => return Vec::new(),
                _ = &mut peer_stopped => {
                    hand_back = true;
                    pending.push(record);
                }
                _ = &mut record.kept => {}
            }
        }
        pending
    }
    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&PeerRecords) -> Result<T, PrivateStateError> + Send + 'static,
    ) -> Result<T, PeerError> {
        let records = self.records.clone();
        nessa_telemetry::blocking(move || work(&records))
            .await
            .map_err(|_| PeerError::Unavailable)?
            .map_err(|_| PeerError::Unavailable)
    }
}

pub(super) struct PollerRecord<'a> {
    peer: DeviceKey,
    operation: Uuid,
    name: String,
    after: PeerHolding,
    outcome: Result<(), &'static str>,
    kept: PeerAuditFuture<'a>,
}

struct Entropy(Box<dyn EnrollmentEntropy>);
impl RngCore for Entropy {
    fn next_u32(&mut self) -> u32 {
        self.0.next_u32()
    }
    fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }
    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        self.0.fill_bytes(bytes)
    }
    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), rand::Error> {
        self.0.try_fill_bytes(bytes)
    }
}
impl CryptoRng for Entropy {}

#[derive(Clone)]
enum Command {
    Enroll {
        address: SocketAddr,
        relay: Option<RelayAddress>,
    },
    Forget {
        peer: DeviceKey,
    },
    Relay {
        peer: DeviceKey,
        relay: Option<RelayAddress>,
    },
    Follow {
        peer: DeviceKey,
        conversations: Vec<String>,
        keep_bytes: u64,
    },
}
impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Enroll { .. } => "peerGateways.add",
            Self::Forget { .. } => "peerGateways.remove",
            Self::Relay { .. } => "peerGateways.setRelay",
            Self::Follow { .. } => "peerGateways.setCopied",
        }
    }
    fn target(&self) -> String {
        match self {
            Self::Enroll { address, .. } => address.to_string(),
            Self::Forget { peer } | Self::Relay { peer, .. } | Self::Follow { peer, .. } => {
                hex(peer)
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FollowChoice {
    pub rule: FollowRule,
    pub replica_reset: bool,
}

struct Evidence {
    peer: Option<DeviceKey>,
    before: PeerState,
    after: PeerState,
    follow: Option<FollowAudit>,
}
impl Evidence {
    fn not_read(peer: Option<DeviceKey>) -> Self {
        Self {
            peer,
            before: PeerState::NotRead,
            after: PeerState::NotRead,
            follow: None,
        }
    }
    fn unchanged(peer: DeviceKey, state: PeerState) -> Self {
        Self {
            peer: Some(peer),
            before: state.clone(),
            after: state,
            follow: None,
        }
    }
    fn of_slot(slot: &PeerSlot, address: SocketAddr, relay: Option<RelayAddress>) -> Self {
        let Some((peer, found)) = slot.found() else {
            return Self::not_read(None);
        };
        let before = match found {
            SlotFound::NotRead => PeerState::NotRead,
            SlotFound::Absent => PeerState::Absent,
            SlotFound::Kept(entry) => state_of(&entry),
        };
        let after = match slot.saved() {
            None => before.clone(),
            Some(SlotSave::Created | SlotSave::Replaced) => PeerState::Pending { address, relay },
            Some(SlotSave::Uncertain) => PeerState::Unknown,
        };
        Self {
            peer: Some(peer),
            before,
            after,
            follow: None,
        }
    }
}

#[derive(Clone)]
struct FollowAudit {
    before: Option<FollowRule>,
    after: Option<FollowRule>,
    replica_reset: bool,
    replica_reset_durable: bool,
}

fn state_of(entry: &PeerEntry) -> PeerState {
    match entry {
        PeerEntry::Unreadable(_) => PeerState::Unreadable,
        PeerEntry::Readable(record) => match record.phase() {
            PeerPhase::Pending => PeerState::Pending {
                address: record.address(),
                relay: record.relay().cloned(),
            },
            PeerPhase::Active {
                credential,
                receiver,
            } => PeerState::Active {
                address: record.address(),
                relay: record.relay().cloned(),
                credential: credential.as_str().to_owned(),
                receiver: receiver.as_str().to_owned(),
            },
            PeerPhase::Revoked => PeerState::Revoked {
                address: record.address(),
                relay: record.relay().cloned(),
            },
        },
    }
}

fn enrollment_refusal(error: NativeClientError) -> PeerError {
    match error {
        NativeClientError::Refused
        | NativeClientError::Crypto(PairingCryptoError::InvalidProof) => {
            PeerError::InvitationRefused
        }
        NativeClientError::OtherEnrollee => PeerError::WrongInvitation,
        NativeClientError::Io(_)
        | NativeClientError::Away
        | NativeClientError::Handshake(_)
        | NativeClientError::Crypto(_)
        | NativeClientError::Wire(_)
        | NativeClientError::Phase => PeerError::Unreachable,
        NativeClientError::Busy
        | NativeClientError::PendingExists
        | NativeClientError::Enrolled
        | NativeClientError::OriginalNotRetryable
        | NativeClientError::NoPending
        | NativeClientError::Storage(_)
        | NativeClientError::Entropy
        | NativeClientError::WorkerFault(_)
        | NativeClientError::IntroductionRefused(_) => PeerError::Unavailable,
    }
}

fn hex(key: &DeviceKey) -> String {
    key.bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/commands.rs"]
mod tests;
