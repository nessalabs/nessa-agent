//! What this gateway keeps about each gateway it dialed: one private file per
//! peer, beneath one private directory, holding the peer's pinned key, the
//! enrollment it claimed, the credential once issued, and the address that
//! last answered. The key it enrolled with is the gateway's own, read from the
//! gateway key store each time it is needed; a record names that key by its
//! public half and never holds a copy of its private half.
//!
//! ```text
//! PeerRecords --> peer-gateways/<peer key hex>.json   (one per peer)
//!             --> peer-gateways/<peer key hex>.follow.json (the follower's rule)
//!             --> GatewayKeyStore (the gateway's own key, by reference)
//! PeerSlot    --> ClientPendingStore for one enrollment, over PeerRecords
//! ```
//! Arrows are reads and writes. A record is the peer's own: one that cannot be
//! read fails that peer's operations and nothing else
//! (docs/adr/todo/202-versioned-local-datasets.md, record scope).
use crate::application::{
    discovery_from_json, discovery_to_json, Audit, Discovery, NotCurrentEvidence,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth::{
    adapters::pairing::NativeIdentity,
    application::{
        pairing::{
            ClientPendingStore, DeviceCredential, GatewayKeyStore, PendingEnrollment,
            PrivateKeyMaterial, PrivateStateError,
        },
        ports::Clock,
    },
    domain::{
        pairing::{
            AttemptId, ConsentClass, ConsentIntentId, DeviceKey, InvitationId, PublicIntent,
        },
        AudienceId, CredentialId, ResourceId,
    },
};
use nessa_client_core::retained::FollowRule;
use nessa_local_storage::{is_unsafe_file, OpenMode, PrivateDirectory, PrivateFileType};
use nessa_protocol::product::generated::MAX_PEERS;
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

/// The shape of a peer record. Bumped only when that shape changes
/// (docs/adr/todo/202-versioned-local-datasets.md, rule 1).
const SCHEMA_VERSION: u32 = 2;
/// Largest record read: identifiers are bounded by their owners, so a real
/// record is well under this.
const RECORD_BYTES: usize = 4 * 1024;
const SUFFIX: &str = ".json";
/// An Ed25519 SPKI: a fixed 12-byte prefix, then the 32-byte key.
const SPKI_PREFIX_BYTES: usize = 12;

/// Where a peer's enrollment stands, as this gateway last heard it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerPhase {
    /// Claimed and waiting on the peer's owner, or not yet confirmed.
    Pending,
    /// The peer issued this gateway a credential.
    Active {
        /// The issued credential's identifier, not a bearer secret.
        credential: CredentialId,
        /// The receiver the peer paired with that credential.
        receiver: ResourceId,
    },
    /// The peer ended this enrollment: its owner revoked the credential, or
    /// denied, cancelled or let expire the claim, as an authenticated status
    /// said. Nothing more is read from it; only forgetting it helps.
    Revoked,
}

/// Distinguish failure before exact authority admission from failure to keep
/// already-known noncurrent evidence. Only the latter requires publication stop.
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

/// One readable peer record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerRecord {
    key: DeviceKey,
    pin: [u8; 44],
    address: SocketAddr,
    /// Where to ask for the peer when its address does not answer.
    relay: Option<RelayAddress>,
    intent: PublicIntent,
    phase: PeerPhase,
    /// `None` until this enrollment agrees a discovery key. A record written
    /// before that field existed stays `None`; startup does not invent one.
    discovery: Discovery,
    /// Enrollment-time eligibility. Absent on pre-discovery records.
    discovery_enabled: bool,
    /// The JSON of `discovery` and the audit of the write that stored it.
    /// Absent while discovery is `None` and no refusal audit has been stored.
    discovery_json: Option<String>,
    /// False once this gateway has seen the peer credential expire or be
    /// revoked. That observation does not change `phase`.
    not_current: Option<NotCurrentObservation>,
}
impl PeerRecord {
    /// The peer's key: what identifies it, whatever its address.
    pub fn key(&self) -> &DeviceKey {
        &self.key
    }
    /// The peer's pinned public key, as TLS presents it.
    pub fn pin(&self) -> &[u8; 44] {
        &self.pin
    }
    /// The address that last answered as this peer.
    pub fn address(&self) -> SocketAddr {
        self.address
    }
    /// The relay to ask for the peer when its address does not answer.
    pub fn relay(&self) -> Option<&RelayAddress> {
        self.relay.as_ref()
    }
    /// Where the enrollment stands.
    pub fn phase(&self) -> &PeerPhase {
        &self.phase
    }
    /// Immutable enrollment identity captured by a discovery attempt.
    pub fn intent(&self) -> PublicIntent {
        self.intent
    }

    /// Compare the enrollment and its issued credential, not just the reusable key.
    pub fn same_enrollment(&self, expected: &Self) -> bool {
        self.key == expected.key && self.intent == expected.intent && self.phase == expected.phase
    }

    /// An eligible Active enrollment retries even after saving its own MAC.
    /// Local installation does not confirm the grantor received it.
    pub fn needs_discovery_exchange(&self) -> bool {
        self.discovery_enabled
            && self.credential_current()
            && matches!(self.phase, PeerPhase::Active { .. })
    }

    /// The discovery field. `None` is a paired peer this build has no key for.
    pub fn discovery(&self) -> &Discovery {
        &self.discovery
    }
    /// Whether the peer credential is still current. Expiry does not revoke
    /// the phase.
    pub fn credential_current(&self) -> bool {
        self.not_current.is_none()
    }
}

/// A relay change: the record as found, and as left or why its write failed.
pub type RelaySet = (PeerRecord, Result<PeerRecord, PrivateStateError>);

/// A peer as a listing finds it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerEntry {
    /// Its record reads.
    Readable(Box<PeerRecord>),
    /// Its record is there but cannot be read: another shape, damaged, or made
    /// with a key that is no longer this gateway's. Only forgetting it helps.
    Unreadable(DeviceKey),
}
impl PeerEntry {
    /// The peer's key, readable or not.
    pub fn key(&self) -> &DeviceKey {
        match self {
            Self::Readable(record) => record.key(),
            Self::Unreadable(key) => key,
        }
    }
}

/// Why a slot refused to save a new enrollment, beyond the store's own error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotRefusal {
    /// This gateway already holds a record for that peer.
    Exists,
    /// The address answered with this gateway's own key.
    OwnGateway,
    /// This gateway already keeps as many peers as the list holds (`MAX_PEERS`).
    Capacity,
}

/// A peer's record as an enrollment's save found it, before it changed it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlotFound {
    /// The save ended before it read the record.
    NotRead,
    /// No record for that peer.
    Absent,
    /// The record that was there, readable or not.
    Kept(Box<PeerEntry>),
}

/// What one enrollment's saves did to its peer's record: the record it
/// created, one it already had made pending and replaced on a retry, or a
/// save storage did not confirm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotSave {
    /// No record was there; this enrollment made it.
    Created,
    /// This peer's pending record was there and the save replaced it.
    Replaced,
    /// Storage did not confirm the save: the record may or may not be there.
    Uncertain,
}

/// Which transition a status read began on a kept peer's record, noted as
/// the store begins it so a write that then fails is still named by it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotTransition {
    /// An Active status: the issued credential is being saved.
    Approved,
    /// A Terminal or Unclaimed status: the cache is being removed and the
    /// record marked revoked.
    Ended,
}

/// Whether the transition a status read began reached storage: the one
/// answer to whether that change landed, whatever the status then said.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotOutcome {
    /// Every write of the transition was confirmed.
    Landed,
    /// A write failed or was not confirmed; the record is as storage left it.
    NotLanded,
}

/// A stored follow rule, and whether dropping the replica for it finished.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedFollow {
    pub rule: FollowRule,
    /// The rule is stored and the replica has not yet been dropped.
    pub reset_pending: bool,
}

/// What storing a follow rule did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FollowStoreResult {
    /// The rule that was stored, if the person had chosen one.
    pub before: Option<FollowRule>,
    pub after: FollowRule,
    /// The replica was removed on this call.
    pub replica_reset: bool,
}

/// Why a follow rule was not stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FollowFailure {
    /// No record for that peer.
    Missing,
    /// The record is there and this build cannot read it.
    Unreadable,
    /// The rule or the replica could not be written. `Uncertain` means the
    /// rule may already name the new choice and the reset may be unfinished.
    Storage(PrivateStateError),
    /// A transition started; retain its known prior rule and completed effects.
    Transition {
        cause: PrivateStateError,
        before: Option<FollowRule>,
        replica_reset: bool,
        replica_reset_durable: bool,
    },
}

/// The physical reset can precede its failed durability acknowledgement.
struct CacheRemovalFailure {
    cause: PrivateStateError,
    replica_reset: bool,
}

/// Local follow recovery, including effects that preceded a failed acknowledgement.
pub struct FollowRecovery {
    pub rule: FollowRule,
    pub default: bool,
    pub replica_reset: bool,
    pub replica_reset_durable: bool,
    pub outcome: Result<(), PrivateStateError>,
}

/// Why a forget did not finish, by the step that failed: the cache, which
/// goes first and leaves the record untouched, or the record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForgetFailure {
    /// The cache could not be removed (the record is as it was), or its
    /// removal was not confirmed durable (`Uncertain`).
    Cache(PrivateStateError),
    /// The record could not be read or removed, or its removal was not
    /// confirmed durable (`Uncertain`).
    Record(PrivateStateError),
}

/// The private directory of peer records, and the gateway key they refer to.
/// One per gateway; every operation holds its lock, so a record is never read
/// half-replaced by this process.
pub struct PeerRecords {
    directory: PrivateDirectory,
    /// The same directory by path, where each peer's retained cache opens.
    path: PathBuf,
    keys: Arc<dyn GatewayKeyStore>,
    gateway: AudienceId,
    clock: Arc<dyn Clock>,
    operation: Mutex<()>,
    /// Bumped when a record is written or removed, so a reader can notice a
    /// change without scanning the directory.
    listed: AtomicU64,
    #[cfg(test)]
    fail_follow_marker: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    fail_cache_sync: std::sync::atomic::AtomicBool,
}
impl PeerRecords {
    /// Open `directory`, already private, beneath the trusted absolute `root`.
    /// The gateway key is read from `keys` under `gateway` when needed.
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
    /// How many times a record has been written or removed. A listing taken
    /// against an earlier value is stale.
    pub fn listed_generation(&self) -> u64 {
        self.listed.load(Ordering::Acquire)
    }
    fn note_listed(&self) {
        self.listed.fetch_add(1, Ordering::Release);
    }
    /// A slot for a new enrollment dialed at `address`, its record to keep
    /// `relay`.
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
    /// A slot for the peer already recorded under `key`, for reading its
    /// enrollment status.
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
    /// Every peer, in key order, at most `MAX_PEERS`: saving refuses one
    /// more, so only files put there by hand can pass it. A record that cannot
    /// be read is listed as such rather than failing the list; storage that
    /// fails does fail it.
    pub fn list(&self) -> Result<Vec<PeerEntry>, PrivateStateError> {
        let _guard = self.lock();
        let mut keys = self.keys_present()?;
        keys.sort_by(|left, right| left.bytes().cmp(right.bytes()));
        let own = self.own_spki()?;
        let mut entries = Vec::with_capacity(keys.len());
        for key in keys {
            // Removed since the directory was read: not a peer any more.
            if let Some(entry) = self.entry(&key, &own)? {
                entries.push(entry);
            }
        }
        Ok(entries)
    }
    /// One peer, if it has a record.
    pub fn get(&self, key: &DeviceKey) -> Result<Option<PeerEntry>, PrivateStateError> {
        let _guard = self.lock();
        self.entry(key, &self.own_spki()?)
    }
    /// Remove the record for `key`, readable or not, and return what it was.
    /// Local only: the peer still holds the credential it issued until its
    /// owner revokes it there.
    pub fn forget(&self, key: &DeviceKey) -> Result<Option<PeerEntry>, ForgetFailure> {
        let _guard = self.lock();
        let own = self.own_spki().map_err(ForgetFailure::Record)?;
        let Some(entry) = self.entry(key, &own).map_err(ForgetFailure::Record)? else {
            return Ok(None);
        };
        // The cache first: a record left by a failure here can be forgotten
        // again, while a cache left without its record would be found by
        // nothing.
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
        // The open handle names the file read: a replacement is refused.
        self.directory
            .remove_file(&name, &file)
            .map_err(|error| ForgetFailure::Record(storage_error(error)))?;
        // The file is gone even when the directory sync is not confirmed.
        self.note_listed();
        self.directory
            .sync()
            .map_err(|_| ForgetFailure::Record(PrivateStateError::Uncertain))?;
        Ok(Some(entry))
    }

    /// Set or clear the relay kept for `key`. `None` when no record is kept
    /// for it; otherwise the record as found, and the record as left or why
    /// the write failed. An unreadable record is `Corrupt`: only forgetting
    /// it helps.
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

    /// Store the discovery field and, when `commit` says the write is durable,
    /// its audit, in the same record write. The phase is not changed. A missing
    /// or replaced enrollment is a conflict; an unreadable record is corrupt.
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

    /// Store definitive discovery NotCurrent evidence for this exact enrollment.
    /// The phase stays what it was, including Active when the credential expired.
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

    /// Where the retained cache of what `key` granted this gateway lives:
    /// beside its record, as `<peer key hex>.sqlite3`.
    pub fn cache_path(&self, key: &DeviceKey) -> PathBuf {
        self.path.join(cache_name(key))
    }
    /// Remove `key`'s retained cache, and a rollback journal SQLite left
    /// beside it, if there. The caller holds the cache closed.
    pub fn remove_cache(&self, key: &DeviceKey) -> Result<(), PrivateStateError> {
        let _guard = self.lock();
        self.remove_cache_locked(key)
    }
    /// The follow rule stored for `key`, if the person has chosen one.
    /// `Ok(None)` is the default: follow nothing. A file this build cannot
    /// read is `Corrupt`.
    pub fn load_follow(&self, key: &DeviceKey) -> Result<Option<LoadedFollow>, PrivateStateError> {
        let _guard = self.lock();
        self.load_follow_locked(key)
    }

    /// Store `rule` for `key` and drop that peer's replica, unless the stored
    /// rule is already `rule` and its replica reset finished. The peer must
    /// have a readable record. A crash after the rule is stored and before
    /// the reset is marked finished leaves [`LoadedFollow::reset_pending`].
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

    /// Reconcile local default-none or a pending reset before dialing a peer.
    /// The caller owns the peer turn and publishes the returned system evidence.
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

    /// The replica reset for `key`'s stored rule finished. No file, or a file
    /// that is already finished, is success. A file this build cannot read
    /// is `Corrupt`.
    pub fn mark_follow_reset(&self, key: &DeviceKey) -> Result<(), PrivateStateError> {
        let _guard = self.lock();
        let Some(loaded) = self.load_follow_locked(key)? else {
            return Ok(());
        };
        if !loaded.reset_pending {
            return Ok(());
        }
        self.write_follow_locked(key, &loaded.rule, true)
    }

    /// Whether `key` has a retained cache.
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
    /// The gateway's own key, restored from its store. Absent means native
    /// pairing never published one, which composition rules out first.
    fn own_key(&self) -> Result<PrivateKeyMaterial, PrivateStateError> {
        self.keys
            .restore_gateway_key(&self.gateway, self.clock.as_ref())?
            .ok_or(PrivateStateError::Unavailable)
    }
    /// The public half of the gateway's own key: how a record names it.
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
    /// The record for `key`: `None` when absent, `Corrupt` when it is there
    /// and cannot be read as a record for that key made with `own`.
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
            // Renamed, then not acknowledged: the record may be there.
            Err(failure) if failure.published().is_some() => {
                self.note_listed();
                Err(PrivateStateError::Uncertain)
            }
            Err(_) => Err(PrivateStateError::Unavailable),
        }
    }
}

/// One enrollment's view of the peer records, as the enrollment client's
/// store. It enrolls with the gateway's own key and saves the record under the
/// peer key the gateway authenticated, which it learns only then.
pub struct PeerSlot {
    records: Arc<PeerRecords>,
    /// Where a new enrollment dialed, and the relay its record keeps; `None`
    /// for a slot over an existing peer.
    address: Option<(SocketAddr, Option<RelayAddress>)>,
    peer: Mutex<Option<DeviceKey>>,
    refusal: Mutex<Option<SlotRefusal>>,
    /// The peer a save was asked for, from the moment its pin was seen, and
    /// its record as that save first found it.
    found: Mutex<Option<(DeviceKey, SlotFound)>>,
    /// What the first save that touched the peer's record did.
    saved: Mutex<Option<SlotSave>>,
    /// The transition a status read began on the record, if one did.
    transition: Mutex<Option<SlotTransition>>,
    /// Whether that transition's writes landed, once they returned.
    outcome: Mutex<Option<SlotOutcome>>,
}
impl PeerSlot {
    /// The peer this slot saved or was opened for, once known.
    pub fn peer(&self) -> Option<DeviceKey> {
        *self.peer.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Why the last save was refused, when the refusal was about the peer
    /// rather than storage.
    pub fn refusal(&self) -> Option<SlotRefusal> {
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// The peer a save was asked for, and its record as it was read under
    /// the records' lock before anything changed it. Kept whatever the save
    /// then did, so every refusal and every success names both.
    pub fn found(&self) -> Option<(DeviceKey, SlotFound)> {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    /// How the first save that reached storage did; `None` when none did.
    pub fn saved(&self) -> Option<SlotSave> {
        *self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// The transition a status read began on the record: noted before the
    /// write, so it names the change whether or not storage then took it.
    /// `None` when the status changed nothing.
    pub fn transition(&self) -> Option<SlotTransition> {
        *self
            .transition
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
    /// Whether the transition [`Self::transition`] names landed; `None` when
    /// none began, or its writes have not returned.
    pub fn outcome(&self) -> Option<SlotOutcome> {
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Note how the transition's writes ended, and pass their result on.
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
    /// Note `peer` and what its record held. The first reading stands: a later
    /// save in the same enrollment finds what an earlier one wrote.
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
    /// The record this slot names, with the gateway key restored for the
    /// client to sign with.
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
        // Only the gateway's own key is ever enrolled, so only a reference to
        // it is ever written.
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
            // A record this build cannot read is still that peer's.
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
    /// The peer's authenticated end of this enrollment. A device's record
    /// goes so it can enroll again; a peer's stays, marked revoked, so the
    /// owner sees what happened and forgets it. Its credential goes with it,
    /// and its retained cache before either, under the records' lock: a
    /// failure after that removal leaves the record as it was, for the next
    /// status to end again, and never a revoked record beside a cache.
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

/// The record as written: every byte value base64, the enrollment's class
/// implied (a peer record is always `PeerRead`).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Stored {
    schema_version: u32,
    /// The public half of the key this gateway enrolled with: its own.
    gateway_key: String,
    pin: String,
    address: String,
    /// Absent when no relay is set, so a record without one keeps the shape
    /// older builds read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<RelayAddress>,
    invitation: String,
    attempt: String,
    consent: String,
    generation: u64,
    expiry_ms: u64,
    /// Required even when false: stripping it cannot relabel retained consent.
    same_person: bool,
    credential: Option<StoredCredential>,
    /// The peer ended the enrollment; never with a credential.
    revoked: bool,
    /// Absent means no discovery key. Startup does not fill one in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    discovery: Option<String>,
    #[serde(default)]
    discovery_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    not_current: Option<NotCurrentObservation>,
}

/// Immutable authority evidence, durably co-located with its enrollment. The
/// sole variant names cause, prior decision, result and system initiator;
/// arbitrary booleans/diagnostics cannot manufacture a valid observation.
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
    /// The pinned grantor's exact NotCurrent response changed the previously
    /// current local authority decision to noncurrent. No human is inferred.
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

/// A record for `key`, made with `own`, at this shape; anything else is
/// `Corrupt`.
fn decode(bytes: &[u8], key: &DeviceKey, own: &[u8; 44]) -> Result<PeerRecord, PrivateStateError> {
    let stored: Stored = serde_json::from_slice(bytes).map_err(|_| PrivateStateError::Corrupt)?;
    if stored.schema_version != SCHEMA_VERSION {
        return Err(PrivateStateError::Corrupt);
    }
    // Made with another key than this gateway's own: unusable here.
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

/// The peer key a pin carries: the SPKI without its fixed prefix.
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

/// `<64 lowercase hex>.follow.json`: the follower's rule for that peer.
/// The listing skips it: the suffix is not a bare record name.
fn follow_name(key: &DeviceKey) -> OsString {
    let mut name = file_name(key).into_string().unwrap_or_default();
    name.truncate(2 * DeviceKey::LENGTH);
    name.push_str(".follow.json");
    OsString::from(name)
}

/// `<64 lowercase hex>.sqlite3`: the peer's retained cache, which the
/// listing passes over.
fn cache_name(key: &DeviceKey) -> OsString {
    let mut name = file_name(key).into_string().unwrap_or_default();
    name.truncate(2 * DeviceKey::LENGTH);
    name.push_str(".sqlite3");
    OsString::from(name)
}

/// `<64 lowercase hex>.json`.
fn file_name(key: &DeviceKey) -> OsString {
    let mut name = String::with_capacity(2 * DeviceKey::LENGTH + SUFFIX.len());
    for byte in key.bytes() {
        name.push_str(&format!("{byte:02x}"));
    }
    name.push_str(SUFFIX);
    OsString::from(name)
}

/// The key a record's file name spells, if it spells one exactly.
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

/// Keep completed effects beside any failure; reloading the new rule cannot
/// recover the previous rule after the first write.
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
