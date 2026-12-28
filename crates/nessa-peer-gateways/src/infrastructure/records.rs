use crate::application::{
    discovery_from_json, discovery_to_json, Audit, Discovery, NotCurrentEvidence,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth_pairing::{
    adapters::pairing::NativeIdentity, application::pairing::ClientPendingStore,
    application::pairing::DeviceCredential, application::pairing::GatewayKeyStore,
    application::pairing::PendingEnrollment, application::pairing::PrivateKeyMaterial,
    application::pairing::PrivateStateError, domain::pairing::AttemptId,
    domain::pairing::ConsentClass, domain::pairing::ConsentIntentId, domain::pairing::DeviceKey,
    domain::pairing::InvitationId, domain::pairing::PublicIntent,
};
use nessa_auth_ports::{
    application::ports::Clock, domain::AudienceId, domain::CredentialId, domain::ResourceId,
};
use nessa_client_core::retained::FollowRule;
use nessa_contract_machines::limits::MAX_PEERS;
use nessa_local_storage::{is_unsafe_file, OpenMode, PrivateDirectory, PrivateFileType};
use nessa_protocol::relay::RelayAddress;
use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    io::{self, Read, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, PoisonError,
    },
};
use subtle::ConstantTimeEq;

const SCHEMA_VERSION: u32 = 2;
const RECORD_BYTES: usize = 4 * 1024;
const SUFFIX: &str = ".json";
const SPKI_PREFIX_BYTES: usize = 12;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerPhase {
    Pending,
    Active {
        credential: CredentialId,
        receiver: ResourceId,
    },
    Revoked,
}

#[derive(Debug)]
pub enum DiscoveryAuthoritySaveError {
    Unobserved(PrivateStateError),
    Unstored(PrivateStateError),
}
impl From<PrivateStateError> for DiscoveryAuthoritySaveError {
    fn from(error: PrivateStateError) -> Self {
        Self::Unobserved(error)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerRecord {
    key: DeviceKey,
    pin: [u8; 44],
    address: SocketAddr,
    relay: Option<RelayAddress>,
    intent: PublicIntent,
    phase: PeerPhase,
    discovery: Discovery,
    discovery_enabled: bool,
    discovery_json: Option<String>,
    not_current: Option<NotCurrentObservation>,
}
impl PeerRecord {
    pub fn key(&self) -> &DeviceKey {
        &self.key
    }
    pub fn pin(&self) -> &[u8; 44] {
        &self.pin
    }
    pub fn address(&self) -> SocketAddr {
        self.address
    }
    pub fn relay(&self) -> Option<&RelayAddress> {
        self.relay.as_ref()
    }
    pub fn phase(&self) -> &PeerPhase {
        &self.phase
    }
    pub fn intent(&self) -> PublicIntent {
        self.intent
    }

    pub fn same_enrollment(&self, expected: &Self) -> bool {
        self.key == expected.key && self.intent == expected.intent && self.phase == expected.phase
    }

    pub fn needs_discovery_exchange(&self) -> bool {
        self.discovery_enabled
            && self.credential_current()
            && matches!(self.phase, PeerPhase::Active { .. })
    }

    pub fn discovery(&self) -> &Discovery {
        &self.discovery
    }
    pub fn credential_current(&self) -> bool {
        self.not_current.is_none()
    }
}

pub type RelaySet = (PeerRecord, Result<PeerRecord, PrivateStateError>);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerEntry {
    Readable(Box<PeerRecord>),
    Unreadable(DeviceKey),
}
impl PeerEntry {
    pub fn key(&self) -> &DeviceKey {
        match self {
            Self::Readable(record) => record.key(),
            Self::Unreadable(key) => key,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotRefusal {
    Exists,
    OwnGateway,
    Capacity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlotFound {
    NotRead,
    Absent,
    Kept(Box<PeerEntry>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotSave {
    Created,
    Replaced,
    Uncertain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotTransition {
    Approved,
    Ended,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotOutcome {
    Landed,
    NotLanded,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedFollow {
    pub rule: FollowRule,
    pub reset_pending: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FollowStoreResult {
    pub before: Option<FollowRule>,
    pub after: FollowRule,
    pub replica_reset: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FollowFailure {
    Missing,
    Unreadable,
    Storage(PrivateStateError),
    Transition {
        cause: PrivateStateError,
        before: Option<FollowRule>,
        replica_reset: bool,
        replica_reset_durable: bool,
    },
}

struct CacheRemovalFailure {
    cause: PrivateStateError,
    replica_reset: bool,
}

pub struct FollowRecovery {
    pub rule: FollowRule,
    pub default: bool,
    pub replica_reset: bool,
    pub replica_reset_durable: bool,
    pub outcome: Result<(), PrivateStateError>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForgetFailure {
    Cache(PrivateStateError),
    Record(PrivateStateError),
}

pub struct PeerRecords {
    directory: PrivateDirectory,
    path: PathBuf,
    keys: Arc<dyn GatewayKeyStore>,
    gateway: AudienceId,
    clock: Arc<dyn Clock>,
    operation: Mutex<()>,
    listed: AtomicU64,
    #[cfg(test)]
    fail_follow_marker: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    fail_cache_sync: std::sync::atomic::AtomicBool,
}
impl PeerRecords {
    pub fn open(
        root: &Path,
        directory: &Path,
        keys: Arc<dyn GatewayKeyStore>,
        gateway: AudienceId,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, PrivateStateError> {
        let records = Self {
            directory: PrivateDirectory::open_beneath(root, directory).map_err(storage_error)?,
            path: root.join(directory),
            keys,
            gateway,
            clock,
            operation: Mutex::new(()),
            listed: AtomicU64::new(0),
            #[cfg(test)]
            fail_follow_marker: std::sync::atomic::AtomicBool::new(false),
            #[cfg(test)]
            fail_cache_sync: std::sync::atomic::AtomicBool::new(false),
        };
        records.keys_present()?;
        Ok(records)
    }
    pub fn listed_generation(&self) -> u64 {
        self.listed.load(Ordering::Acquire)
    }
    fn note_listed(&self) {
        self.listed.fetch_add(1, Ordering::Release);
    }
    pub fn enrolling(
        self: &Arc<Self>,
        address: SocketAddr,
        relay: Option<RelayAddress>,
    ) -> PeerSlot {
        PeerSlot {
            records: self.clone(),
            address: Some((address, relay)),
            peer: Mutex::new(None),
            refusal: Mutex::new(None),
            found: Mutex::new(None),
            saved: Mutex::new(None),
            transition: Mutex::new(None),
            outcome: Mutex::new(None),
        }
    }
    pub fn slot(self: &Arc<Self>, key: DeviceKey) -> PeerSlot {
        PeerSlot {
            records: self.clone(),
            address: None,
            peer: Mutex::new(Some(key)),
            refusal: Mutex::new(None),
            found: Mutex::new(None),
            saved: Mutex::new(None),
            transition: Mutex::new(None),
            outcome: Mutex::new(None),
        }
    }
    pub fn list(&self) -> Result<Vec<PeerEntry>, PrivateStateError> {
        let _guard = self.lock();
        let mut keys = self.keys_present()?;
        keys.sort_by(|left, right| left.bytes().cmp(right.bytes()));
        let own = self.own_spki()?;
        let mut entries = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(entry) = self.entry(&key, &own)? {
                entries.push(entry);
            }
        }
        Ok(entries)
    }
    pub fn get(&self, key: &DeviceKey) -> Result<Option<PeerEntry>, PrivateStateError> {
        let _guard = self.lock();
        self.entry(key, &self.own_spki()?)
    }
    pub fn forget(&self, key: &DeviceKey) -> Result<Option<PeerEntry>, ForgetFailure> {
        let _guard = self.lock();
        let own = self.own_spki().map_err(ForgetFailure::Record)?;
        let Some(entry) = self.entry(key, &own).map_err(ForgetFailure::Record)? else {
            return Ok(None);
        };
        self.remove_cache_locked(key)
            .map_err(ForgetFailure::Cache)?;
        self.remove_follow_locked(key)
            .map_err(ForgetFailure::Record)?;
        let name = file_name(key);
        let file = match self.directory.open_file(&name, OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(ForgetFailure::Record(storage_error(error))),
        };
        self.directory
            .remove_file(&name, &file)
            .map_err(|error| ForgetFailure::Record(storage_error(error)))?;
        self.note_listed();
        self.directory
            .sync()
            .map_err(|_| ForgetFailure::Record(PrivateStateError::Uncertain))?;
        Ok(Some(entry))
    }

    pub fn set_relay(
        &self,
        key: &DeviceKey,
        relay: Option<RelayAddress>,
    ) -> Result<Option<RelaySet>, PrivateStateError> {
        let _guard = self.lock();
        let own = self.own_spki()?;
        let Some(found) = self.read(key, &own)? else {
            return Ok(None);
        };
        let left = PeerRecord {
            relay,
            ..found.clone()
        };
        let written = if left == found {
            Ok(left)
        } else {
            self.write(&left, &own, true).map(|()| left)
        };
        Ok(Some((found, written)))
    }

    pub fn write_discovery(
        &self,
        expected: &PeerRecord,
        discovery: Discovery,
        audit: Option<&Audit>,
    ) -> Result<PeerRecord, PrivateStateError> {
        let _guard = self.lock();
        let own = self.own_spki()?;
        let Some(found) = self.read(&expected.key, &own)? else {
            return Err(PrivateStateError::Conflict);
        };
        if !found.same_enrollment(expected)
            || found.discovery != expected.discovery
            || !matches!(found.phase, PeerPhase::Active { .. })
        {
            return Err(PrivateStateError::Conflict);
        }
        let left = PeerRecord {
            discovery_json: discovery_to_json(&discovery, audit),
            discovery,
            ..found.clone()
        };
        self.write(&left, &own, true)?;
        Ok(left)
    }

    pub fn record_discovery_not_current(
        &self,
        expected: &PeerRecord,
    ) -> Result<PeerRecord, DiscoveryAuthoritySaveError> {
        let _guard = self.lock();
        let own = self.own_spki()?;
        let Some(found) = self.read(&expected.key, &own)? else {
            return Err(PrivateStateError::Conflict.into());
        };
        if !found.same_enrollment(expected) {
            return Err(PrivateStateError::Conflict.into());
        }
        if found.not_current.is_some() {
            return Ok(found);
        }
        let PeerPhase::Active { credential, .. } = &found.phase else {
            return Err(PrivateStateError::Conflict.into());
        };
        let left = PeerRecord {
            not_current: Some(NotCurrentObservation::new(
                &found,
                credential,
                self.clock.unix_milliseconds(),
            )),
            ..found.clone()
        };
        self.write(&left, &own, true)
            .map_err(DiscoveryAuthoritySaveError::Unstored)?;
        Ok(left)
    }

    pub fn cache_path(&self, key: &DeviceKey) -> PathBuf {
        self.path.join(cache_name(key))
    }
    pub fn remove_cache(&self, key: &DeviceKey) -> Result<(), PrivateStateError> {
        let _guard = self.lock();
        self.remove_cache_locked(key)
    }
    pub fn load_follow(&self, key: &DeviceKey) -> Result<Option<LoadedFollow>, PrivateStateError> {
        let _guard = self.lock();
        self.load_follow_locked(key)
    }

    pub fn apply_follow(
        &self,
        key: &DeviceKey,
        rule: &FollowRule,
    ) -> Result<FollowStoreResult, FollowFailure> {
        let _guard = self.lock();
        let own = self.own_spki().map_err(FollowFailure::Storage)?;
        match self.read(key, &own) {
            Ok(None) => return Err(FollowFailure::Missing),
            Err(PrivateStateError::Corrupt) => return Err(FollowFailure::Unreadable),
            Err(error) => return Err(FollowFailure::Storage(error)),
            Ok(Some(_)) => {}
        }
        let before = self
            .load_follow_locked(key)
            .map_err(FollowFailure::Storage)?;
        let same = before
            .as_ref()
            .is_some_and(|loaded| &loaded.rule == rule && !loaded.reset_pending);
        if same {
            return Ok(FollowStoreResult {
                before: before.map(|loaded| loaded.rule),
                after: rule.clone(),
                replica_reset: false,
            });
        }
        apply_follow_transition(
            before.map(|loaded| loaded.rule),
            rule,
            |done| self.write_follow_locked(key, rule, done),
            || self.reset_cache_locked(key).map(|_| ()),
        )
    }

    pub fn reconcile_follow(
        &self,
        key: &DeviceKey,
    ) -> Result<Option<FollowRecovery>, PrivateStateError> {
        let _guard = self.lock();
        let loaded = self.load_follow_locked(key)?;
        let default = loaded.is_none();
        let has_cache = match self
            .directory
            .open_file(&cache_name(key), OpenMode::ReadNonblocking)
        {
            Ok(_) => true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(storage_error(error)),
        };
        if !loaded
            .as_ref()
            .map_or(has_cache, |follow| follow.reset_pending)
        {
            return Ok(None);
        }
        let rule = loaded
            .as_ref()
            .map(|follow| follow.rule.clone())
            .unwrap_or_else(FollowRule::none);
        let (replica_reset, replica_reset_durable, outcome) = match self.reset_cache_locked(key) {
            Ok(removed) => {
                let outcome = if default {
                    Ok(())
                } else {
                    self.write_follow_locked(key, &rule, true)
                };
                (removed, removed, outcome)
            }
            Err(failure) => (failure.replica_reset, false, Err(failure.cause)),
        };
        Ok(Some(FollowRecovery {
            rule,
            default,
            replica_reset,
            replica_reset_durable,
            outcome,
        }))
    }

    pub fn has_cache(&self, key: &DeviceKey) -> Result<bool, PrivateStateError> {
        let _guard = self.lock();
        match self
            .directory
            .open_file(&cache_name(key), OpenMode::ReadNonblocking)
        {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(storage_error(error)),
        }
    }
    fn remove_cache_locked(&self, key: &DeviceKey) -> Result<(), PrivateStateError> {
        self.reset_cache_locked(key)
            .map(|_| ())
            .map_err(|failure| failure.cause)
    }
    fn reset_cache_locked(&self, key: &DeviceKey) -> Result<bool, CacheRemovalFailure> {
        let cache = cache_name(key);
        let mut journal = cache.clone();
        journal.push("-journal");
        let mut removed = false;
        for name in [journal, cache] {
            let file = match self.directory.open_file(&name, OpenMode::ReadNonblocking) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(CacheRemovalFailure {
                        cause: storage_error(error),
                        replica_reset: false,
                    })
                }
            };
            self.directory
                .remove_file(&name, &file)
                .map_err(|error| CacheRemovalFailure {
                    cause: storage_error(error),
                    replica_reset: false,
                })?;
            removed = true;
        }
        if removed {
            #[cfg(test)]
            if self.fail_cache_sync.swap(false, Ordering::SeqCst) {
                return Err(CacheRemovalFailure {
                    cause: PrivateStateError::Uncertain,
                    replica_reset: true,
                });
            }
            self.directory.sync().map_err(|_| CacheRemovalFailure {
                cause: PrivateStateError::Uncertain,
                replica_reset: true,
            })?;
        }
        Ok(removed)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.operation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
    fn entry(
        &self,
        key: &DeviceKey,
        own: &[u8; 44],
    ) -> Result<Option<PeerEntry>, PrivateStateError> {
        match self.read(key, own) {
            Ok(Some(record)) => Ok(Some(PeerEntry::Readable(Box::new(record)))),
            Ok(None) => Ok(None),
            Err(PrivateStateError::Corrupt) => Ok(Some(PeerEntry::Unreadable(*key))),
            Err(error) => Err(error),
        }
    }
    fn own_key(&self) -> Result<PrivateKeyMaterial, PrivateStateError> {
        self.keys
            .restore_gateway_key(&self.gateway, self.clock.as_ref())?
            .ok_or(PrivateStateError::Unavailable)
    }
    fn own_spki(&self) -> Result<[u8; 44], PrivateStateError> {
        Ok(NativeIdentity::restore(self.own_key()?)
            .map_err(|_| PrivateStateError::Corrupt)?
            .public_spki())
    }
    fn keys_present(&self) -> Result<Vec<DeviceKey>, PrivateStateError> {
        let mut keys = Vec::new();
        for entry in self.directory.entries().map_err(storage_error)? {
            let entry = entry.map_err(storage_error)?;
            if entry.file_type() != PrivateFileType::RegularFile {
                continue;
            }
            if let Some(key) = key_of(entry.name()) {
                if keys.len() == MAX_PEERS {
                    return Err(PrivateStateError::Corrupt);
                }
                keys.push(key);
            }
        }
        Ok(keys)
    }
    fn read(
        &self,
        key: &DeviceKey,
        own: &[u8; 44],
    ) -> Result<Option<PeerRecord>, PrivateStateError> {
        let Some(bytes) = self.read_bytes(key)? else {
            return Ok(None);
        };
        decode(&bytes, key, own).map(Some)
    }
    fn read_bytes(&self, key: &DeviceKey) -> Result<Option<Vec<u8>>, PrivateStateError> {
        let name = file_name(key);
        let mut file = match self.directory.open_file(&name, OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(storage_error(error)),
        };
        let mut bytes = Vec::with_capacity(RECORD_BYTES + 1);
        (&mut file)
            .take((RECORD_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(storage_error)?;
        if bytes.len() > RECORD_BYTES
            || !self
                .directory
                .named_file_is(&name, &file)
                .map_err(storage_error)?
        {
            return Err(PrivateStateError::Corrupt);
        }
        Ok(Some(bytes))
    }
    fn write(
        &self,
        record: &PeerRecord,
        own: &[u8; 44],
        replace: bool,
    ) -> Result<(), PrivateStateError> {
        let bytes = encode(record, own)?;
        let mut temporary = self.directory.reserve_temp().map_err(storage_error)?;
        temporary
            .as_file_mut()
            .write_all(&bytes)
            .map_err(storage_error)?;
        let name = file_name(&record.key);
        let published = if replace {
            temporary.replace(&name)
        } else {
            temporary.publish_new(&name)
        };
        match published {
            Ok(_) => {
                self.note_listed();
                Ok(())
            }
            Err(failure) if failure.published().is_some() => {
                self.note_listed();
                Err(PrivateStateError::Uncertain)
            }
            Err(_) => Err(PrivateStateError::Unavailable),
        }
    }
}

pub struct PeerSlot {
    records: Arc<PeerRecords>,
    address: Option<(SocketAddr, Option<RelayAddress>)>,
    peer: Mutex<Option<DeviceKey>>,
    refusal: Mutex<Option<SlotRefusal>>,
    found: Mutex<Option<(DeviceKey, SlotFound)>>,
    saved: Mutex<Option<SlotSave>>,
    transition: Mutex<Option<SlotTransition>>,
    outcome: Mutex<Option<SlotOutcome>>,
}
impl PeerSlot {
    pub fn peer(&self) -> Option<DeviceKey> {
        *self.peer.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn refusal(&self) -> Option<SlotRefusal> {
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn found(&self) -> Option<(DeviceKey, SlotFound)> {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    pub fn saved(&self) -> Option<SlotSave> {
        *self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn transition(&self) -> Option<SlotTransition> {
        *self
            .transition
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
    pub fn outcome(&self) -> Option<SlotOutcome> {
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn note_outcome(
        &self,
        written: Result<(), PrivateStateError>,
    ) -> Result<(), PrivateStateError> {
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(match written {
            Ok(()) => SlotOutcome::Landed,
            Err(_) => SlotOutcome::NotLanded,
        });
        written
    }
    fn note_transition(&self, transition: SlotTransition) {
        *self
            .transition
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(transition);
    }
    fn note_save(&self, save: SlotSave) {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert(save);
    }
    fn note_found(&self, peer: DeviceKey, found: SlotFound) {
        let mut slot = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        match &*slot {
            Some((known, SlotFound::NotRead)) if *known == peer => *slot = Some((peer, found)),
            None => *slot = Some((peer, found)),
            Some(_) => {}
        }
    }
    fn refuse(&self, refusal: SlotRefusal) -> PrivateStateError {
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner) = Some(refusal);
        PrivateStateError::Conflict
    }
    fn current(&self) -> Result<Option<(PeerRecord, PrivateKeyMaterial)>, PrivateStateError> {
        let Some(peer) = self.peer() else {
            return Ok(None);
        };
        let _guard = self.records.lock();
        let own = self.records.own_spki()?;
        let Some(record) = self.records.read(&peer, &own)? else {
            return Ok(None);
        };
        Ok(Some((record, self.records.own_key()?)))
    }
}
impl ClientPendingStore for PeerSlot {
    fn enrollment_key(&self) -> Result<Option<PrivateKeyMaterial>, PrivateStateError> {
        let _guard = self.records.lock();
        self.records.own_key().map(Some)
    }
    fn load_pending(&self) -> Result<Option<PendingEnrollment>, PrivateStateError> {
        Ok(match self.current()? {
            Some((record, key)) if record.phase == PeerPhase::Pending => {
                Some(PendingEnrollment::new(key, record.pin, record.intent))
            }
            _ => None,
        })
    }
    fn load_credential(&self) -> Result<Option<DeviceCredential>, PrivateStateError> {
        Ok(match self.current()? {
            Some((
                PeerRecord {
                    pin,
                    intent,
                    phase:
                        PeerPhase::Active {
                            credential,
                            receiver,
                        },
                    ..
                },
                key,
            )) => Some(DeviceCredential::new(
                PendingEnrollment::new(key, pin, intent),
                credential,
                receiver,
            )),
            _ => None,
        })
    }
    fn save_pending(
        &self,
        key: &PrivateKeyMaterial,
        gateway_pin: &[u8; 44],
        intent: PublicIntent,
        expected: Option<PublicIntent>,
    ) -> Result<(), PrivateStateError> {
        let _guard = self.records.lock();
        let peer = peer_key(gateway_pin);
        self.note_found(peer, SlotFound::NotRead);
        if intent.class() != ConsentClass::PeerRead {
            return Err(PrivateStateError::Conflict);
        }
        if !bool::from(
            self.records
                .own_key()?
                .expose_bytes()
                .ct_eq(key.expose_bytes()),
        ) {
            return Err(PrivateStateError::Conflict);
        }
        let own = self.records.own_spki()?;
        if gateway_pin == &own {
            return Err(self.refuse(SlotRefusal::OwnGateway));
        }
        if self.peer().is_some_and(|known| known != peer) {
            return Err(PrivateStateError::Conflict);
        }
        let existing = match self.records.read(&peer, &own) {
            Err(PrivateStateError::Corrupt) => {
                self.note_found(peer, SlotFound::Kept(Box::new(PeerEntry::Unreadable(peer))));
                return Err(self.refuse(SlotRefusal::Exists));
            }
            read => read?,
        };
        self.note_found(
            peer,
            match &existing {
                None => SlotFound::Absent,
                Some(old) => SlotFound::Kept(Box::new(PeerEntry::Readable(Box::new(old.clone())))),
            },
        );
        let replace = match &existing {
            None if expected.is_none() => {
                if self.records.keys_present()?.len() >= MAX_PEERS {
                    return Err(self.refuse(SlotRefusal::Capacity));
                }
                false
            }
            None => return Err(PrivateStateError::Conflict),
            Some(old) => {
                let retry = old.phase == PeerPhase::Pending
                    && old.pin == *gateway_pin
                    && (old.intent == intent
                        || (expected == Some(old.intent)
                            && old.intent.with_attempt(intent.attempt()) == intent));
                if !retry {
                    return Err(self.refuse(SlotRefusal::Exists));
                }
                true
            }
        };
        let (address, relay) = match (&self.address, &existing) {
            (Some((address, relay)), _) => (*address, relay.clone()),
            (None, Some(old)) => (old.address, old.relay.clone()),
            (None, None) => return Err(PrivateStateError::Conflict),
        };
        let record = PeerRecord {
            key: peer,
            pin: *gateway_pin,
            address,
            relay,
            intent,
            phase: PeerPhase::Pending,
            discovery: Discovery::None,
            discovery_enabled: true,
            discovery_json: None,
            not_current: None,
        };
        if existing.as_ref() != Some(&record) {
            if let Err(error) = self.records.write(&record, &own, replace) {
                if matches!(error, PrivateStateError::Uncertain) {
                    self.note_save(SlotSave::Uncertain);
                }
                return Err(error);
            }
        }
        self.note_save(if replace {
            SlotSave::Replaced
        } else {
            SlotSave::Created
        });
        *self.peer.lock().unwrap_or_else(PoisonError::into_inner) = Some(peer);
        Ok(())
    }
    fn save_credential(
        &self,
        credential: &CredentialId,
        receiver: &ResourceId,
        expected: PublicIntent,
    ) -> Result<(), PrivateStateError> {
        let peer = self.peer().ok_or(PrivateStateError::Conflict)?;
        let _guard = self.records.lock();
        let own = self.records.own_spki()?;
        let record = self
            .records
            .read(&peer, &own)?
            .ok_or(PrivateStateError::Conflict)?;
        if record.intent != expected {
            return Err(PrivateStateError::Conflict);
        }
        let active = PeerPhase::Active {
            credential: credential.clone(),
            receiver: receiver.clone(),
        };
        match &record.phase {
            PeerPhase::Active { .. } if record.phase == active => Ok(()),
            PeerPhase::Active { .. } | PeerPhase::Revoked => Err(PrivateStateError::Conflict),
            PeerPhase::Pending => {
                self.note_transition(SlotTransition::Approved);
                self.note_outcome(self.records.write(
                    &PeerRecord {
                        phase: active,
                        ..record
                    },
                    &own,
                    true,
                ))
            }
        }
    }
    fn end_enrollment(&self, expected: PublicIntent) -> Result<(), PrivateStateError> {
        let Some(peer) = self.peer() else {
            return Ok(());
        };
        let _guard = self.records.lock();
        let own = self.records.own_spki()?;
        let Some(record) = self.records.read(&peer, &own)? else {
            return Ok(());
        };
        if record.intent != expected {
            return Err(PrivateStateError::Conflict);
        }
        self.note_transition(SlotTransition::Ended);
        self.note_outcome((|| {
            self.records.remove_cache_locked(&peer)?;
            if record.phase == PeerPhase::Revoked {
                return Ok(());
            }
            self.records.write(
                &PeerRecord {
                    phase: PeerPhase::Revoked,
                    ..record
                },
                &own,
                true,
            )
        })())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Stored {
    schema_version: u32,
    gateway_key: String,
    pin: String,
    address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<RelayAddress>,
    invitation: String,
    attempt: String,
    consent: String,
    generation: u64,
    expiry_ms: u64,
    same_person: bool,
    credential: Option<StoredCredential>,
    revoked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    discovery: Option<String>,
    #[serde(default)]
    discovery_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    not_current: Option<NotCurrentObservation>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct NotCurrentObservation {
    transition: NotCurrentTransition,
    grantor_key: String,
    credential_id: String,
    invitation: String,
    attempt: String,
    consent: String,
    generation: u64,
    expiry_ms: u64,
    same_person: bool,
    observed_ms: u64,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum NotCurrentTransition {
    CurrentToNotCurrentByMatchingGrantor,
}
impl NotCurrentObservation {
    fn new(record: &PeerRecord, credential: &CredentialId, observed_ms: u64) -> Self {
        let evidence =
            NotCurrentEvidence::matching_grantor(record.key, record.intent, credential.clone());
        Self {
            transition: NotCurrentTransition::CurrentToNotCurrentByMatchingGrantor,
            grantor_key: STANDARD.encode(evidence.grantor.bytes()),
            credential_id: evidence.credential.as_str().to_owned(),
            invitation: STANDARD.encode(evidence.intent.invitation().bytes()),
            attempt: STANDARD.encode(evidence.intent.attempt().bytes()),
            consent: STANDARD.encode(evidence.intent.consent().bytes()),
            generation: evidence.intent.generation(),
            expiry_ms: evidence.intent.expiry_ms(),
            same_person: evidence.intent.same_person(),
            observed_ms,
        }
    }
    fn validates(&self, record: &PeerRecord) -> bool {
        let Ok(credential) = CredentialId::new(self.credential_id.clone()) else {
            return false;
        };
        let Ok(intent) = PublicIntent::new(
            InvitationId::new(match fixed(&self.invitation) {
                Ok(value) => value,
                Err(_) => return false,
            }),
            AttemptId::new(match fixed(&self.attempt) {
                Ok(value) => value,
                Err(_) => return false,
            }),
            ConsentIntentId::new(match fixed(&self.consent) {
                Ok(value) => value,
                Err(_) => return false,
            }),
            self.generation,
            self.expiry_ms,
            ConsentClass::PeerRead,
        )
        .and_then(|intent| intent.with_same_person(self.same_person)) else {
            return false;
        };
        let Ok(key) = fixed(&self.grantor_key) else {
            return false;
        };
        let evidence =
            NotCurrentEvidence::matching_grantor(DeviceKey::new(key), intent, credential);
        let active = match &record.phase {
            PeerPhase::Active { credential, .. } => Some(credential),
            _ => None,
        };
        evidence.belongs_to(
            record.key,
            record.intent,
            active,
            record.phase == PeerPhase::Revoked,
        )
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredCredential {
    credential_id: String,
    receiver_id: String,
}

fn encode(record: &PeerRecord, own: &[u8; 44]) -> Result<Vec<u8>, PrivateStateError> {
    let intent = record.intent;
    let stored = Stored {
        schema_version: SCHEMA_VERSION,
        gateway_key: STANDARD.encode(own),
        pin: STANDARD.encode(record.pin),
        address: record.address.to_string(),
        relay: record.relay.clone(),
        invitation: STANDARD.encode(intent.invitation().bytes()),
        attempt: STANDARD.encode(intent.attempt().bytes()),
        consent: STANDARD.encode(intent.consent().bytes()),
        generation: intent.generation(),
        expiry_ms: intent.expiry_ms(),
        same_person: intent.same_person(),
        revoked: record.phase == PeerPhase::Revoked,
        discovery: record.discovery_json.clone(),
        discovery_enabled: record.discovery_enabled,
        not_current: record.not_current.clone(),
        credential: match &record.phase {
            PeerPhase::Pending | PeerPhase::Revoked => None,
            PeerPhase::Active {
                credential,
                receiver,
            } => Some(StoredCredential {
                credential_id: credential.as_str().to_owned(),
                receiver_id: receiver.as_str().to_owned(),
            }),
        },
    };
    let bytes = serde_json::to_vec(&stored).map_err(|_| PrivateStateError::Corrupt)?;
    if bytes.len() > RECORD_BYTES {
        return Err(PrivateStateError::Corrupt);
    }
    Ok(bytes)
}

fn decode(bytes: &[u8], key: &DeviceKey, own: &[u8; 44]) -> Result<PeerRecord, PrivateStateError> {
    let stored: Stored = serde_json::from_slice(bytes).map_err(|_| PrivateStateError::Corrupt)?;
    if stored.schema_version != SCHEMA_VERSION {
        return Err(PrivateStateError::Corrupt);
    }
    if fixed::<44>(&stored.gateway_key)? != *own {
        return Err(PrivateStateError::Corrupt);
    }
    let pin = fixed::<44>(&stored.pin)?;
    if peer_key(&pin) != *key {
        return Err(PrivateStateError::Corrupt);
    }
    let intent = PublicIntent::new(
        InvitationId::new(fixed(&stored.invitation)?),
        AttemptId::new(fixed(&stored.attempt)?),
        ConsentIntentId::new(fixed(&stored.consent)?),
        stored.generation,
        stored.expiry_ms,
        ConsentClass::PeerRead,
    )
    .and_then(|intent| intent.with_same_person(stored.same_person))
    .map_err(|_| PrivateStateError::Corrupt)?;
    let discovery = match stored.discovery.as_deref() {
        None => Discovery::None,
        Some(json) => discovery_from_json(json).ok_or(PrivateStateError::Corrupt)?,
    };
    let phase = match (stored.revoked, stored.credential) {
        (true, None) => PeerPhase::Revoked,
        (true, Some(_)) => return Err(PrivateStateError::Corrupt),
        (false, None) => PeerPhase::Pending,
        (false, Some(credential)) => PeerPhase::Active {
            credential: CredentialId::new(credential.credential_id)
                .map_err(|_| PrivateStateError::Corrupt)?,
            receiver: ResourceId::new(credential.receiver_id)
                .map_err(|_| PrivateStateError::Corrupt)?,
        },
    };
    let record = PeerRecord {
        key: *key,
        pin,
        address: stored
            .address
            .parse()
            .map_err(|_| PrivateStateError::Corrupt)?,
        relay: stored.relay,
        intent,
        phase,
        discovery_enabled: stored.discovery_enabled,
        discovery_json: stored.discovery,
        discovery,
        not_current: stored.not_current,
    };
    if record
        .not_current
        .as_ref()
        .is_some_and(|evidence| !evidence.validates(&record))
    {
        return Err(PrivateStateError::Corrupt);
    }
    Ok(record)
}

fn fixed<const N: usize>(text: &str) -> Result<[u8; N], PrivateStateError> {
    STANDARD
        .decode(text)
        .ok()
        .and_then(|bytes| <[u8; N]>::try_from(bytes).ok())
        .ok_or(PrivateStateError::Corrupt)
}

fn peer_key(pin: &[u8; 44]) -> DeviceKey {
    let mut key = [0; DeviceKey::LENGTH];
    key.copy_from_slice(&pin[SPKI_PREFIX_BYTES..]);
    DeviceKey::new(key)
}

const FOLLOW_FILE_BYTES: usize = 16 * 1024;
const FOLLOW_SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredFollow {
    schema_version: u32,
    conversations: Vec<String>,
    keep_bytes: u64,
    reset_done: bool,
}

impl PeerRecords {
    fn load_follow_locked(
        &self,
        key: &DeviceKey,
    ) -> Result<Option<LoadedFollow>, PrivateStateError> {
        let Some(bytes) = self.read_named(&follow_name(key), FOLLOW_FILE_BYTES)? else {
            return Ok(None);
        };
        let stored: StoredFollow =
            serde_json::from_slice(&bytes).map_err(|_| PrivateStateError::Corrupt)?;
        if stored.schema_version != FOLLOW_SCHEMA {
            return Err(PrivateStateError::Corrupt);
        }
        let rule = FollowRule::new(stored.conversations, stored.keep_bytes)
            .map_err(|_| PrivateStateError::Corrupt)?;
        Ok(Some(LoadedFollow {
            rule,
            reset_pending: !stored.reset_done,
        }))
    }

    #[cfg(test)]
    pub(crate) fn fail_next_cache_sync(&self) {
        self.fail_cache_sync.store(true, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(crate) fn fail_next_follow_marker(&self) {
        self.fail_follow_marker.store(true, Ordering::SeqCst);
    }

    fn write_follow_locked(
        &self,
        key: &DeviceKey,
        rule: &FollowRule,
        reset_done: bool,
    ) -> Result<(), PrivateStateError> {
        #[cfg(test)]
        if reset_done && self.fail_follow_marker.swap(false, Ordering::SeqCst) {
            return Err(PrivateStateError::Unavailable);
        }
        let stored = StoredFollow {
            schema_version: FOLLOW_SCHEMA,
            conversations: rule.conversations().to_vec(),
            keep_bytes: rule.keep_bytes(),
            reset_done,
        };
        let bytes = serde_json::to_vec(&stored).map_err(|_| PrivateStateError::Corrupt)?;
        if bytes.len() > FOLLOW_FILE_BYTES {
            return Err(PrivateStateError::Corrupt);
        }
        self.write_named(&follow_name(key), &bytes)
    }

    fn remove_follow_locked(&self, key: &DeviceKey) -> Result<(), PrivateStateError> {
        self.remove_named(&follow_name(key))
    }

    fn read_named(&self, name: &OsStr, limit: usize) -> Result<Option<Vec<u8>>, PrivateStateError> {
        let mut file = match self.directory.open_file(name, OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(storage_error(error)),
        };
        let mut bytes = Vec::with_capacity(limit + 1);
        (&mut file)
            .take((limit + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(storage_error)?;
        if bytes.len() > limit
            || !self
                .directory
                .named_file_is(name, &file)
                .map_err(storage_error)?
        {
            return Err(PrivateStateError::Corrupt);
        }
        Ok(Some(bytes))
    }

    fn write_named(&self, name: &OsStr, bytes: &[u8]) -> Result<(), PrivateStateError> {
        let mut temporary = self.directory.reserve_temp().map_err(storage_error)?;
        temporary
            .as_file_mut()
            .write_all(bytes)
            .map_err(storage_error)?;
        match temporary.replace(name) {
            Ok(_) => Ok(()),
            Err(failure) if failure.published().is_some() => Err(PrivateStateError::Uncertain),
            Err(_) => Err(PrivateStateError::Unavailable),
        }
    }

    fn remove_named(&self, name: &OsStr) -> Result<(), PrivateStateError> {
        let file = match self.directory.open_file(name, OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(storage_error(error)),
        };
        self.directory
            .remove_file(name, &file)
            .map_err(storage_error)?;
        self.directory
            .sync()
            .map_err(|_| PrivateStateError::Uncertain)
    }
}

fn follow_name(key: &DeviceKey) -> OsString {
    let mut name = file_name(key).into_string().unwrap_or_default();
    name.truncate(2 * DeviceKey::LENGTH);
    name.push_str(".follow.json");
    OsString::from(name)
}

fn cache_name(key: &DeviceKey) -> OsString {
    let mut name = file_name(key).into_string().unwrap_or_default();
    name.truncate(2 * DeviceKey::LENGTH);
    name.push_str(".sqlite3");
    OsString::from(name)
}

fn file_name(key: &DeviceKey) -> OsString {
    let mut name = String::with_capacity(2 * DeviceKey::LENGTH + SUFFIX.len());
    for byte in key.bytes() {
        name.push_str(&format!("{byte:02x}"));
    }
    name.push_str(SUFFIX);
    OsString::from(name)
}

fn key_of(name: &OsStr) -> Option<DeviceKey> {
    let hex = name.to_str()?.strip_suffix(SUFFIX)?;
    if hex.len() != 2 * DeviceKey::LENGTH || hex.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return None;
    }
    let mut key = [0; DeviceKey::LENGTH];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(2 * index..2 * index + 2)?, 16).ok()?;
    }
    Some(DeviceKey::new(key))
}

fn storage_error(error: io::Error) -> PrivateStateError {
    if is_unsafe_file(&error) {
        PrivateStateError::Corrupt
    } else {
        PrivateStateError::Unavailable
    }
}

fn apply_follow_transition(
    before: Option<FollowRule>,
    rule: &FollowRule,
    write: impl Fn(bool) -> Result<(), PrivateStateError>,
    remove: impl FnOnce() -> Result<(), CacheRemovalFailure>,
) -> Result<FollowStoreResult, FollowFailure> {
    let failure = |cause, replica_reset, replica_reset_durable| FollowFailure::Transition {
        cause,
        before: before.clone(),
        replica_reset,
        replica_reset_durable,
    };
    write(false).map_err(|cause| failure(cause, false, false))?;
    remove().map_err(|effect| failure(effect.cause, effect.replica_reset, false))?;
    write(true).map_err(|cause| failure(cause, true, true))?;
    Ok(FollowStoreResult {
        before,
        after: rule.clone(),
        replica_reset: true,
    })
}

#[cfg(test)]
#[path = "../../tests/follow_transition.rs"]
mod follow_transition_tests;

#[cfg(test)]
#[path = "../../tests/discovery_records.rs"]
mod discovery_tests;
