//! The native-hooks choice file and its audit records.
//!
//! ```text
//! set -> requested record -> pending marker -> native-hooks.json -> outcome record
//!     -> atomic flag -> marker removed
//! open -> pending marker settled or put back -> native-hooks.json -> flags
//!      (unreadable or invalid documents load as off)
//! process start -> switch.allowed() once -> that start's profile and environment
//! ```
//!
//! Arrows are the order of one change, of one startup read, and of one
//! process start. The flag moves last, so a process start never runs under
//! a choice the audit has not recorded. A failed requested record writes
//! nothing. A failed outcome record reverts the file, unless the outcome
//! record can be read back: then the change stands and the flag follows,
//! because the record says it took effect. A file that was renamed into
//! place and then failed its directory sync is the new choice: its outcome
//! is recorded and the flag follows, and the command still reports the
//! storage failure. A retry of the same
//! principal, harness, and request id keeps the record already written,
//! including its observation time, when the choice matches, and fails when
//! that id was used for a different choice. The adapter assigns the record id
//! and the observation time. There is no provider process in this transition:
//! each process start reads the flag once, including the next start of a
//! conversation already open. A process already running is not changed.
//!
//! A crash after the file is published and before the outcome record leaves
//! the pending marker behind. The marker holds the whole outcome record it
//! waits for. The next start, or the next command, settles it first: an
//! outcome record that agrees with it, once the audit directory syncs, has the
//! file written again to the choice it records. Anything else puts the file
//! back to the choice before the command, and back on only when that
//! command's requested record says hooks were on. So the file never runs
//! ahead of the audit across a restart. A retry of that command finishes it.

use crate::agents::application::{
    NativeHooksAgent, NativeHooksAudit, NativeHooksChange, NativeHooksError, NativeHooksEvidence,
    NativeHooksPhase, NativeHooksSelection,
};
use nessa_agent_engine::agent_execution::providers::NativeHooksSwitch;
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde::de::{self, Deserializer as _, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

/// The choice file, the flags launches read, and the audit port.
pub struct NativeHooksPreferences {
    directory: PathBuf,
    flags: Flags,
    gate: Arc<Mutex<()>>,
    audit: Arc<dyn NativeHooksAudit>,
    sync: DirectorySync,
    /// Moves after every command, so a reader of the agent catalog reads
    /// the choice again.
    changes: Arc<tokio::sync::watch::Sender<u64>>,
}

/// How the choice file's directory is made durable after a rename.
type DirectorySync = fn(&Path) -> std::io::Result<()>;

impl NativeHooksPreferences {
    pub fn open(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Arc<Self>, NativeHooksError> {
        let audit = Arc::new(DurableNativeHooksAudit::new(
            directory.join("audit").join("native-hooks"),
            clock,
        )?);
        Self::open_syncing(directory, audit, sync_directory)
    }

    /// [`open`](Self::open) with an audit port a test supplies.
    ///
    /// Retries and crash recovery read the records under `audit/native-hooks`
    /// themselves, so the store owns its audit: only a test swaps the writer.
    #[cfg(test)]
    fn open_with(
        directory: PathBuf,
        audit: Arc<dyn NativeHooksAudit>,
    ) -> Result<Arc<Self>, NativeHooksError> {
        Self::open_syncing(directory, audit, sync_directory)
    }

    fn open_syncing(
        directory: PathBuf,
        audit: Arc<dyn NativeHooksAudit>,
        sync: DirectorySync,
    ) -> Result<Arc<Self>, NativeHooksError> {
        create_directory(&directory).map_err(|_| NativeHooksError::Storage)?;
        let stored = match settle_pending(&directory, sync) {
            Ok(Some(settled)) => settled,
            Ok(None) => read_choice(&directory),
            // This start uses the choice the audit last recorded, and the
            // marker stays for the next start or command.
            Err((selection, error)) => {
                tracing::warn!(?error, "native hooks pending change could not be settled");
                selection
            }
        };
        Ok(Arc::new(Self {
            directory,
            flags: Flags::new(stored),
            gate: Arc::new(Mutex::new(())),
            audit,
            sync,
            changes: Arc::new(tokio::sync::watch::Sender::new(0)),
        }))
    }

    /// Wakes after each command, whatever its result: a failed command can
    /// still have moved a flag. A wake with the choice unchanged is allowed.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// How many readers of [`Self::changes`] are open, so a test can see a
    /// subscription's wake source go with its socket.
    #[cfg(any(test, feature = "test-support"))]
    pub fn readers(&self) -> usize {
        self.changes.receiver_count()
    }

    /// The choice in effect now.
    pub fn selection(&self) -> NativeHooksSelection {
        self.flags.selection()
    }

    /// The flag a process start of `agent` reads; off for good for an agent
    /// whose hooks always stay off. Each start reads
    /// [`NativeHooksSwitch::allowed`] once.
    pub fn switch(&self, agent: nessa_types::agents::AgentId) -> NativeHooksSwitch {
        match NativeHooksAgent::of(agent) {
            Some(agent) => NativeHooksSwitch::from_shared(self.flags.shared(agent)),
            None => NativeHooksSwitch::off(),
        }
    }

    /// Record the request, write the file, then record the outcome.
    ///
    /// A retry of the same request id keeps the records already written when
    /// they are for this choice. Failure of either record, or of the file,
    /// returns an error. The flag moves only after the outcome record: a file
    /// renamed into place counts as written even when its directory sync
    /// failed. An outcome-record failure puts the file back, unless the
    /// outcome record can be read back; a file that cannot be put back is left
    /// to the pending marker, and the flag keeps the recorded choice.
    pub async fn set(
        &self,
        change: NativeHooksChange,
    ) -> Result<NativeHooksSelection, NativeHooksError> {
        let directory = self.directory.clone();
        let flags = self.flags.clone();
        let audit = self.audit.clone();
        let gate = self.gate.clone();
        let sync = self.sync;
        let changes = self.changes.clone();
        nessa_telemetry::blocking(move || {
            let _guard = gate.lock().unwrap_or_else(|error| error.into_inner());
            let result = set_blocking(directory, flags, audit, sync, change);
            // Inside the task, so a caller that stops waiting still wakes
            // the readers of a flag this command moved.
            changes.send_modify(|count| *count += 1);
            result
        })
        .await
        // A panicked or cancelled task did not finish. That is not an audit
        // failure, and it is not the file write's own error.
        .map_err(|_| NativeHooksError::Interrupted)?
    }
}

fn set_blocking(
    directory: PathBuf,
    flags: Flags,
    audit: Arc<dyn NativeHooksAudit>,
    sync: DirectorySync,
    change: NativeHooksChange,
) -> Result<NativeHooksSelection, NativeHooksError> {
    // A change an earlier command left pending is settled first, so a new
    // marker never replaces one that still has work to do.
    // The flags follow the settled choice even when the marker stays: a put
    // back file may be in place without its directory sync.
    let settled = settle_pending(&directory, sync);
    if let Ok(Some(selection)) | Err((selection, _)) = &settled {
        flags.store_all(*selection);
    }
    if let Err((_, error)) = settled {
        return Err(error);
    }
    // A retry of a command that already recorded its outcome keeps that
    // record. The before value in it is the one from the first attempt.
    // It succeeds only once the outcome record's directory and the choice's
    // directory are synced: the first attempt may have found either sync
    // failing after the record or the file was already readable.
    if already_recorded(&directory, &change)? {
        sync(&directory).map_err(|_| NativeHooksError::Storage)?;
        sync(&audit_directory(&directory)).map_err(|_| NativeHooksError::Audit)?;
        return Ok(flags.selection());
    }
    let current = flags.get(change.agent);
    // A retry finishes only the change its first attempt started. Once the
    // switch has moved since then, the before value in its requested record
    // no longer describes this change, so the retry fails and a new request
    // makes the change instead.
    let before = match recorded_before(&directory, &change)? {
        Some(before) if before != current => return Err(NativeHooksError::Audit),
        Some(before) => before,
        None => current,
    };
    audit.record(&change.evidence(NativeHooksPhase::Requested, before, None))?;
    if current == change.enabled {
        audit.record(&change.evidence(NativeHooksPhase::Outcome, before, Some(current)))?;
        return Ok(flags.selection());
    }
    let updated = flags.selection().with(change.agent, change.enabled);
    // Name the change before the file moves, so a gateway that stops before
    // the outcome is recorded puts the file back at its next start.
    let pending = PendingChoice {
        // The marker holds the whole outcome record it waits for. The
        // observation time is assigned when the record is written, and is
        // not compared.
        outcome: StoredRecord::new(
            &change.evidence(NativeHooksPhase::Outcome, before, Some(change.enabled)),
            0,
        ),
        before: current,
    };
    if publish(&directory, PENDING, &pending, sync).is_err() {
        // A marker that did land only names a change that is not in the file,
        // and the next start's revert of it changes nothing.
        return Err(NativeHooksError::Storage);
    }
    // Process starts keep reading the earlier choice until the outcome record
    // is durable: the flag moves last, so no start runs under a choice the
    // audit has not recorded.
    let written = match write_choice(&directory, &updated, sync) {
        Ok(()) => Ok(()),
        // Readers already see this file, so it is the choice to record. Its
        // durability is not confirmed, and the command says so.
        Err(Publication::Unconfirmed) => Err(NativeHooksError::Storage),
        Err(Publication::Unpublished) => {
            clear_pending(&directory, sync);
            return Err(NativeHooksError::Storage);
        }
    };
    if let Err(error) =
        audit.record(&change.evidence(NativeHooksPhase::Outcome, before, Some(change.enabled)))
    {
        // An outcome record that reads back says the change took effect. A
        // rollback now would contradict it, and a retry would stop at it.
        // The marker stays: the record's directory may not be synced, and
        // the next command or start syncs it before clearing the marker.
        // The flag follows the record only once its directory syncs; until
        // then a crash could lose it, so that harness is off.
        match already_recorded(&directory, &change) {
            Ok(true) => {
                let durable = sync(&audit_directory(&directory)).is_ok();
                flags.store(change.agent, change.enabled && durable);
                return Err(error);
            }
            Ok(false) => {}
            // A record that cannot be read back may still be this outcome,
            // so neither the file nor its revert is known to match the audit.
            // The marker stays, and until it settles that harness is off.
            Err(_) => {
                flags.store(change.agent, false);
                return Err(error);
            }
        }
        let reverted = updated.with(change.agent, current);
        // The flag stays at the choice the audit recorded. When the file could
        // not be put back, or its directory did not sync, the marker stays and
        // the next command or start puts it back.
        if write_choice(&directory, &reverted, sync) == Ok(()) {
            clear_pending(&directory, sync);
        }
        return Err(error);
    }
    flags.store(change.agent, change.enabled);
    // A file whose directory did not sync could still lose its rename in a
    // crash, so the marker stays until a later settlement writes the
    // recorded choice again and syncs it. A marker that cannot be removed
    // fails the command too: the change is recorded, and a retry settles it.
    if written.is_ok() && !clear_pending(&directory, sync) {
        return Err(NativeHooksError::Storage);
    }
    written.map(|()| flags.selection())
}

/// How far a failed publication got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Publication {
    /// The destination still holds what it held before.
    Unpublished,
    /// The destination holds the new document, but its directory was not
    /// synced. A reader sees the new document.
    Unconfirmed,
}

/// One flag for each harness a person may let run its own hooks, shared
/// with the process starts that read it.
#[derive(Clone)]
struct Flags(Arc<[(NativeHooksAgent, Arc<AtomicBool>)]>);

impl Flags {
    fn new(selection: NativeHooksSelection) -> Self {
        Self(
            selection
                .choices()
                .map(|(agent, enabled)| (agent, Arc::new(AtomicBool::new(enabled))))
                .collect(),
        )
    }

    fn shared(&self, agent: NativeHooksAgent) -> Arc<AtomicBool> {
        self.0
            .iter()
            .find(|(each, _)| *each == agent)
            .map(|(_, flag)| flag.clone())
            .unwrap_or_default()
    }

    fn get(&self, agent: NativeHooksAgent) -> bool {
        self.shared(agent).load(Ordering::Relaxed)
    }

    fn store(&self, agent: NativeHooksAgent, enabled: bool) {
        self.shared(agent).store(enabled, Ordering::Relaxed);
    }

    fn store_all(&self, selection: NativeHooksSelection) {
        for (agent, enabled) in selection.choices() {
            self.store(agent, enabled);
        }
    }

    fn selection(&self) -> NativeHooksSelection {
        self.0
            .iter()
            .fold(NativeHooksSelection::off(), |selection, (agent, flag)| {
                selection.with(*agent, flag.load(Ordering::Relaxed))
            })
    }
}

/// The written choice is about 30 bytes. Reading stops past this, so a
/// damaged or replaced file cannot make the gateway hold it all in memory.
const MAX_CHOICE_BYTES: u64 = 4096;

/// A choice file that cannot be opened, read, or is larger than
/// `MAX_CHOICE_BYTES` is off. A missing file is the
/// first start and stays quiet. Every other failure is logged: off is the
/// safe direction, and it must not stop the gateway.
fn read_choice(directory: &Path) -> NativeHooksSelection {
    let path = &directory.join(CHOICE);
    let file = match open(path, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return NativeHooksSelection::first_start();
        }
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "native hooks choice file could not be opened; loading as off");
            return NativeHooksSelection::off();
        }
    };
    let mut bytes = Vec::new();
    if let Err(error) = file.take(MAX_CHOICE_BYTES + 1).read_to_end(&mut bytes) {
        tracing::warn!(%error, path = %path.display(), "native hooks choice file could not be read; loading as off");
        return NativeHooksSelection::off();
    }
    if bytes.len() as u64 > MAX_CHOICE_BYTES {
        tracing::warn!(path = %path.display(), "native hooks choice file is larger than any choice; loading as off");
        return NativeHooksSelection::off();
    }
    selection_from_stored(&bytes)
}

/// Read a stored document. Anything that is not a boolean under a harness's
/// name is off. Unknown keys are ignored. A document that is not an object,
/// is not JSON, or names a harness twice is off: a repeated key has
/// no single answer, and a parser that keeps the last one could turn hooks on.
fn selection_from_stored(bytes: &[u8]) -> NativeHooksSelection {
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    match reader
        .deserialize_map(StoredChoice)
        .and_then(|selection| reader.end().map(|()| selection))
    {
        Ok(selection) => selection,
        Err(_) => NativeHooksSelection::off(),
    }
}

/// Reads the stored object one member at a time, so a repeated harness key
/// is seen rather than overwritten.
struct StoredChoice;

impl<'de> Visitor<'de> for StoredChoice {
    type Value = NativeHooksSelection;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("an object of native hooks choices")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<Self::Value, A::Error> {
        let mut selection = NativeHooksSelection::off();
        let mut seen = Vec::new();
        while let Some(key) = members.next_key::<String>()? {
            let Some(agent) = NativeHooksAgent::named(&key) else {
                members.next_value::<IgnoredAny>()?;
                continue;
            };
            if seen.contains(&agent) {
                return Err(de::Error::custom(format_args!("duplicate `{key}`")));
            }
            seen.push(agent);
            let enabled = members.next_value::<Value>()?.as_bool().unwrap_or(false);
            selection = selection.with(agent, enabled);
        }
        Ok(selection)
    }
}

fn write_choice(
    directory: &Path,
    selection: &NativeHooksSelection,
    sync: DirectorySync,
) -> Result<(), Publication> {
    publish(
        directory,
        CHOICE,
        &selection
            .choices()
            .map(|(agent, enabled)| (agent.name().to_owned(), Value::Bool(enabled)))
            .collect::<serde_json::Map<_, _>>(),
        sync,
    )
}

/// Replace `name` under `directory` with `value`, through a private temporary
/// file renamed into place.
fn publish(
    directory: &Path,
    name: &str,
    value: &impl Serialize,
    sync: DirectorySync,
) -> Result<(), Publication> {
    let destination = directory.join(name);
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| Publication::Unpublished)?;
    serde_json::to_writer(file.as_file_mut(), value).map_err(|_| Publication::Unpublished)?;
    file.as_file_mut()
        .write_all(b"\n")
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| Publication::Unpublished)?;
    file.persist(&destination)
        .map_err(|_| Publication::Unpublished)?;
    sync(directory).map_err(|_| Publication::Unconfirmed)
}

/// The choice file.
const CHOICE: &str = "native-hooks.json";

/// The change a command is about to publish, written before the choice file
/// moves and removed once the outcome is recorded and its directory synced,
/// or the file is put back.
const PENDING: &str = "native-hooks.pending.json";

/// Where a marker path that cannot be removed as a file is moved.
const SET_ASIDE: &str = "native-hooks.pending.unreadable";

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PendingChoice {
    /// The outcome record that settles this change, field for field apart
    /// from its observation time.
    outcome: StoredRecord,
    /// The choice to put back when the outcome was never recorded.
    before: bool,
}

/// Settle a change an earlier command left pending. `Ok(None)` means there
/// was none. `Ok(Some)` is the choice in the file once the marker is gone.
/// `Err` holds the choice to use while the marker stays, and why it stays.
///
/// An outcome record that agrees with the marker settles the change, once its
/// directory is synced and the file is written to the choice it records. Any
/// other record, or none, puts the file back to the choice before the change,
/// so the file never runs ahead of the audit. Hooks go back on only when the
/// command's requested record says they were on. A
/// marker that cannot be read is treated like a broken choice file:
/// everything is off, and the file is written off so that the marker can go
/// and later commands are not refused.
#[allow(clippy::type_complexity)]
fn settle_pending(
    directory: &Path,
    sync: DirectorySync,
) -> Result<Option<NativeHooksSelection>, (NativeHooksSelection, NativeHooksError)> {
    let pending = match read_pending(&directory.join(PENDING)) {
        Ok(None) => return Ok(None),
        Ok(Some(pending)) => pending,
        Err(()) => {
            tracing::warn!("native hooks pending change could not be read; loading as off");
            return put_back(directory, NativeHooksSelection::off(), sync);
        }
    };
    let stored = read_choice(directory);
    let Some(agent) = NativeHooksAgent::named(&pending.outcome.target.agent) else {
        return put_back(directory, NativeHooksSelection::off(), sync);
    };
    let outcome = audit_record(directory, &pending.outcome.record_id);
    let agreed = match read_bounded(&outcome) {
        // A record that cannot be read may still be the outcome, so neither
        // keeping nor putting back the file is known to match the audit. The
        // marker stays, and until it settles that harness is off.
        Err(()) => return Err((stored.with(agent, false), NativeHooksError::Audit)),
        Ok(None) => false,
        // Records are renamed into place whole, so one that does not parse,
        // or is larger than any record, is not this change's outcome.
        Ok(Some(bytes)) => serde_json::from_slice::<StoredRecord>(&bytes).is_ok_and(|stored| {
            StoredRecord {
                observed_at_ms: pending.outcome.observed_at_ms,
                ..stored
            } == pending.outcome
        }),
    };
    if agreed {
        // The command that wrote the record may have stopped before its
        // directory synced.
        // Until it has, a crash could still lose the record, so that harness
        // stays off.
        if sync(&audit_directory(directory)).is_err() {
            return Err((stored.with(agent, false), NativeHooksError::Audit));
        }
        // The file's own rename may not have survived either. The record
        // decides: the file is written to say what it says, and synced.
        // A marker that reads always names its outcome's choice.
        let recorded = pending
            .outcome
            .transition
            .after
            .unwrap_or(pending.outcome.transition.requested);
        return put_back(directory, stored.with(agent, recorded), sync);
    }
    // Putting hooks back on needs the audit to say they were on: the same
    // command's requested record must agree with the marker. Off needs no
    // proof.
    let before = pending.before && requested_agrees(directory, agent, &pending);
    put_back(directory, stored.with(agent, before), sync)
}

/// True when the requested record of the marker's command is stored and says
/// the choice before it was `pending.before`.
fn requested_agrees(directory: &Path, agent: NativeHooksAgent, pending: &PendingChoice) -> bool {
    let outcome = &pending.outcome;
    let expected = StoredRecord {
        record_id: record_name(
            agent,
            &outcome.initiator.principal_id,
            &outcome.correlation_id,
            NativeHooksPhase::Requested,
        ),
        kind: outcome.kind.clone(),
        target: StoredTarget {
            agent: outcome.target.agent.clone(),
        },
        transition: StoredTransition {
            before: pending.before,
            requested: outcome.transition.requested,
            after: None,
            phase: NativeHooksPhase::Requested.name().into(),
        },
        cause: outcome.cause.clone(),
        initiator: StoredInitiator {
            kind: outcome.initiator.kind.clone(),
            principal_id: outcome.initiator.principal_id.clone(),
            surface_id: outcome.initiator.surface_id.clone(),
            organization_id: outcome.initiator.organization_id.clone(),
        },
        correlation_id: outcome.correlation_id.clone(),
        observed_at_ms: 0,
    };
    agrees(&audit_record(directory, &expected.record_id), &expected).unwrap_or(false)
}

/// Write `selection` and then remove the marker. The marker stays, and the
/// settlement fails, when the file could not be written or the marker could
/// not be removed.
#[allow(clippy::type_complexity)]
fn put_back(
    directory: &Path,
    selection: NativeHooksSelection,
    sync: DirectorySync,
) -> Result<Option<NativeHooksSelection>, (NativeHooksSelection, NativeHooksError)> {
    if write_choice(directory, &selection, sync).is_err() || !clear_pending(directory, sync) {
        return Err((selection, NativeHooksError::Storage));
    }
    Ok(Some(selection))
}

fn read_pending(path: &Path) -> Result<Option<PendingChoice>, ()> {
    let file = match open(path, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(());
    }
    let pending: PendingChoice = serde_json::from_slice(&bytes).map_err(|_| ())?;
    // The record name becomes a path, so it must be the one this store makes
    // for the outcome the marker describes: an outcome phase that records
    // the choice the command asked for.
    let outcome = &pending.outcome;
    let agent = NativeHooksAgent::named(&outcome.target.agent).ok_or(())?;
    let named = record_name(
        agent,
        &outcome.initiator.principal_id,
        &outcome.correlation_id,
        NativeHooksPhase::Outcome,
    );
    if outcome.record_id != named
        || outcome.transition.phase != NativeHooksPhase::Outcome.name()
        || outcome.transition.after != Some(outcome.transition.requested)
    {
        return Err(());
    }
    Ok(Some(pending))
}

/// Remove the marker, and say whether none is left. A path that is not a
/// file, such as a directory, is moved aside so the next change can publish
/// its own marker. A marker left behind names a change that is settled or
/// already put back, and the next settlement finds it so.
fn clear_pending(directory: &Path, sync: DirectorySync) -> bool {
    let path = directory.join(PENDING);
    let gone = match std::fs::remove_file(&path) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::NotFound => return true,
        Err(_) => std::fs::rename(&path, directory.join(SET_ASIDE)).is_ok(),
    };
    if gone {
        let _ = sync(directory);
    }
    gone
}

/// The file name of one phase. The same caller, harness, and request id
/// always name the same file, so a retry meets the record it already wrote.
fn record_name(
    agent: NativeHooksAgent,
    principal: &str,
    request: &str,
    phase: NativeHooksPhase,
) -> String {
    // A JSON array escapes every part, so ids that contain the separator
    // cannot spell another caller's tuple.
    let correlation = json!([agent.name(), principal, request, phase.name()]).to_string();
    let digest = Sha256::digest(correlation.as_bytes());
    format!("native-hooks-{digest:x}")
}

/// Where the durable audit adapter keeps this store's records.
fn audit_directory(directory: &Path) -> PathBuf {
    directory.join("audit").join("native-hooks")
}

fn audit_record(directory: &Path, name: &str) -> PathBuf {
    audit_directory(directory).join(format!("{name}.json"))
}

/// A record holds a caller id and a request id, each bounded by the protocol,
/// plus a few fixed fields. Reading stops past this, so a damaged or replaced
/// record fails the command instead of being held in memory whole.
const MAX_RECORD_BYTES: u64 = 64 * 1024;

fn read_record(path: &Path) -> Result<Option<StoredRecord>, NativeHooksError> {
    let Some(bytes) = read_bounded(path).map_err(|()| NativeHooksError::Audit)? else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| NativeHooksError::Audit)
}

/// A record's bytes, or `Err` when the file could not be opened or read. A
/// file larger than any record comes back empty, which parses as nothing.
fn read_bounded(path: &Path) -> Result<Option<Vec<u8>>, ()> {
    let file = match open(path, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        bytes.clear();
    }
    Ok(Some(bytes))
}

fn record_path(directory: &Path, change: &NativeHooksChange, phase: NativeHooksPhase) -> PathBuf {
    audit_record(
        directory,
        &record_name(
            change.agent,
            &change.principal_id,
            &change.request_id,
            phase,
        ),
    )
}

/// True when this request id already has an outcome for the same choice.
/// A stored outcome for a different choice is an audit failure: the id was reused.
fn already_recorded(
    directory: &Path,
    change: &NativeHooksChange,
) -> Result<bool, NativeHooksError> {
    let path = record_path(directory, change, NativeHooksPhase::Outcome);
    let Some(stored) = read_record(&path)? else {
        return Ok(false);
    };
    // The record must be the one this command writes, field for field. Only
    // the before value and the observation time come from the first attempt.
    let expected = StoredRecord::new(
        &change.evidence(
            NativeHooksPhase::Outcome,
            stored.transition.before,
            Some(change.enabled),
        ),
        stored.observed_at_ms,
    );
    if stored == expected {
        Ok(true)
    } else {
        Err(NativeHooksError::Audit)
    }
}

/// The before value already recorded for this request, when the requested
/// phase was written and the outcome was not.
fn recorded_before(
    directory: &Path,
    change: &NativeHooksChange,
) -> Result<Option<bool>, NativeHooksError> {
    let path = record_path(directory, change, NativeHooksPhase::Requested);
    let Some(stored) = read_record(&path)? else {
        return Ok(None);
    };
    let expected = StoredRecord::new(
        &change.evidence(NativeHooksPhase::Requested, stored.transition.before, None),
        stored.observed_at_ms,
    );
    if stored == expected {
        Ok(Some(stored.transition.before))
    } else {
        Err(NativeHooksError::Audit)
    }
}

/// One audit record as it is stored. Writing and reading share this shape,
/// so a record missing a field, carrying an extra one, or naming a field
/// twice does not read back as evidence.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredRecord {
    record_id: String,
    kind: String,
    target: StoredTarget,
    transition: StoredTransition,
    cause: String,
    initiator: StoredInitiator,
    correlation_id: String,
    observed_at_ms: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredTarget {
    agent: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredTransition {
    before: bool,
    requested: bool,
    after: Option<bool>,
    phase: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredInitiator {
    kind: String,
    principal_id: String,
    surface_id: String,
    organization_id: String,
}

impl StoredRecord {
    fn new(evidence: &NativeHooksEvidence, observed_at_ms: u64) -> Self {
        Self {
            record_id: record_name(
                evidence.agent,
                &evidence.principal_id,
                &evidence.request_id,
                evidence.phase,
            ),
            kind: "native_hooks".into(),
            target: StoredTarget {
                agent: evidence.agent.name().into(),
            },
            transition: StoredTransition {
                before: evidence.before,
                requested: evidence.requested,
                after: evidence.after,
                phase: evidence.phase.name().into(),
            },
            cause: "caller_requested".into(),
            initiator: StoredInitiator {
                kind: evidence.caller_kind.clone(),
                principal_id: evidence.principal_id.clone(),
                surface_id: evidence.surface_id.clone(),
                organization_id: evidence.organization_id.clone(),
            },
            correlation_id: evidence.request_id.clone(),
            observed_at_ms,
        }
    }
}

struct DurableNativeHooksAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableNativeHooksAudit {
    fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, NativeHooksError> {
        create_directory(&directory).map_err(|_| NativeHooksError::Audit)?;
        Ok(Self { directory, clock })
    }
}

impl NativeHooksAudit for DurableNativeHooksAudit {
    fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
        let record = StoredRecord::new(evidence, self.clock.unix_milliseconds());
        let destination = self.directory.join(format!("{}.json", record.record_id));
        if agrees(&destination, &record)? {
            sync_directory(&self.directory).map_err(|_| NativeHooksError::Audit)?;
            Run::here().raise(fact(evidence));
            return Ok(());
        }
        let mut file =
            PrivateTempFile::new_in(&self.directory).map_err(|_| NativeHooksError::Audit)?;
        serde_json::to_writer(file.as_file_mut(), &record).map_err(|_| NativeHooksError::Audit)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| NativeHooksError::Audit)?;
        if let Err(error) = file.publish(&destination) {
            if error.kind() != ErrorKind::AlreadyExists || !agrees(&destination, &record)? {
                return Err(NativeHooksError::Audit);
            }
        }
        sync_directory(&self.directory).map_err(|_| NativeHooksError::Audit)?;
        Run::here().raise(fact(evidence));
        Ok(())
    }
}

fn fact(evidence: &NativeHooksEvidence) -> Fact {
    let (name, on) = match evidence.phase {
        NativeHooksPhase::Requested => ("agent.own_hooks_change_requested", evidence.requested),
        NativeHooksPhase::Outcome => (
            "agent.own_hooks_set",
            evidence.after.unwrap_or(evidence.requested),
        ),
    };
    Fact::new(name)
        .word("to", if on { "on" } else { "off" })
        .id("agent", evidence.agent.name())
}

fn agrees(destination: &Path, expected: &StoredRecord) -> Result<bool, NativeHooksError> {
    let Some(stored) = read_record(destination)? else {
        return Ok(false);
    };
    // The observation time is assigned when the record is first written. A
    // retry builds a new time and still matches that record.
    Ok(StoredRecord {
        observed_at_ms: expected.observed_at_ms,
        ..stored
    } == *expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claude() -> NativeHooksAgent {
        NativeHooksAgent::named("claude").unwrap()
    }

    fn codex() -> NativeHooksAgent {
        NativeHooksAgent::named("codex").unwrap()
    }
    fn chosen_off(root: &tempfile::TempDir) -> PathBuf {
        let directory = root.path().join("data");
        create_directory(&directory).unwrap();
        assert!(write_choice(&directory, &NativeHooksSelection::off(), sync_directory).is_ok());
        directory
    }

    #[tokio::test]
    async fn spec_devrun_010_an_agents_own_hooks_are_told_in_the_run_that_set_them() {
        let root = tempfile::tempdir().unwrap();
        let preferences =
            NativeHooksPreferences::open(root.path().join("data"), Arc::new(FixedClock)).unwrap();
        let told = nessa_telemetry::testing::told_in(async {
            preferences
                .set(change(claude(), false, "request-off"))
                .await
                .unwrap();
        })
        .await;
        assert_eq!(
            told,
            ["agent.own_hooks_change_requested", "agent.own_hooks_set"]
        );
    }

    #[test]
    fn a_first_start_lets_every_harness_that_may_run_its_own_hooks() {
        let root = tempfile::tempdir().unwrap();
        let preferences =
            NativeHooksPreferences::open(root.path().join("data"), Arc::new(FixedClock)).unwrap();
        assert!(preferences.selection().get(claude()));
        assert!(preferences.selection().get(codex()));
        assert!(preferences.switch(claude().agent()).allowed());
        assert!(preferences.switch(codex().agent()).allowed());
        for agent in ["opencode", "kiro", "antigravity"] {
            let agent = nessa_types::agents::AgentId::parse(agent).unwrap();
            assert!(!preferences.switch(agent).allowed());
        }
    }

    #[tokio::test]
    async fn turning_a_harness_off_after_a_first_start_is_kept_across_a_restart() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("data");
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), false, "request-off"))
            .await
            .unwrap();
        drop(preferences);
        let restarted = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert!(!restarted.selection().get(claude()));
        assert!(restarted.selection().get(codex()));
    }

    struct FailPhase {
        inner: DurableNativeHooksAudit,
        fail: Option<NativeHooksPhase>,
    }
    impl NativeHooksAudit for FailPhase {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if self.fail == Some(evidence.phase) {
                return Err(NativeHooksError::Audit);
            }
            self.inner.record(evidence)
        }
    }

    #[tokio::test]
    async fn every_start_command_and_failed_phase_settles_on_the_recorded_choice() {
        let off = NativeHooksSelection::off();
        let starts = [
            None,
            Some(None),
            Some(Some(off)),
            Some(Some(off.with(claude(), true))),
            Some(Some(off.with(codex(), true))),
            Some(Some(NativeHooksSelection::first_start())),
        ];
        for start in starts {
            for agent in [claude(), codex()] {
                for enabled in [false, true] {
                    for fail in [
                        None,
                        Some(NativeHooksPhase::Requested),
                        Some(NativeHooksPhase::Outcome),
                    ] {
                        let root = tempfile::tempdir().unwrap();
                        let directory = root.path().join("data");
                        create_directory(&directory).unwrap();
                        let before = match start {
                            None => NativeHooksSelection::first_start(),
                            Some(saved) => {
                                let written = saved.unwrap_or(off);
                                assert!(write_choice(&directory, &written, sync_directory).is_ok());
                                if saved.is_none() {
                                    std::fs::OpenOptions::new()
                                        .write(true)
                                        .truncate(true)
                                        .open(directory.join(CHOICE))
                                        .unwrap()
                                        .write_all(b"{")
                                        .unwrap();
                                }
                                written
                            }
                        };
                        let audit = Arc::new(FailPhase {
                            inner: DurableNativeHooksAudit::new(
                                directory.join("audit").join("native-hooks"),
                                Arc::new(FixedClock),
                            )
                            .unwrap(),
                            fail,
                        });
                        let preferences =
                            NativeHooksPreferences::open_with(directory.clone(), audit).unwrap();
                        assert_eq!(preferences.selection(), before, "{start:?}");
                        let result = preferences.set(change(agent, enabled, "request")).await;
                        assert_eq!(result.is_ok(), fail.is_none());
                        let expected = match fail {
                            None => before.with(agent, enabled),
                            Some(_) => before,
                        };
                        let case = format!("{start:?} {} {enabled} {fail:?}", agent.name());
                        assert_eq!(preferences.selection(), expected, "{case}");
                        for (each, allowed) in expected.choices() {
                            assert_eq!(
                                preferences.switch(each.agent()).allowed(),
                                allowed,
                                "{case}"
                            );
                        }
                        drop(preferences);
                        let restarted =
                            NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
                        assert_eq!(restarted.selection(), expected, "{case} after a restart");
                    }
                }
            }
        }
    }

    struct FixedClock;
    impl Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            1_700_000_000_000
        }
    }

    #[test]
    fn invalid_stored_choices_are_off() {
        assert_eq!(selection_from_stored(b""), NativeHooksSelection::off());
        assert_eq!(selection_from_stored(b"[]"), NativeHooksSelection::off());
        assert_eq!(
            selection_from_stored(br#"{"claude":"yes","codex":1,"opencode":true,"other":false}"#),
            NativeHooksSelection::off()
        );
        assert_eq!(
            selection_from_stored(br#"{"claude":true,"codex":false}"#),
            NativeHooksSelection::off()
                .with(claude(), true)
                .with(codex(), false)
        );
    }

    #[test]
    fn a_harness_named_twice_is_off_whichever_value_comes_last() {
        assert_eq!(
            selection_from_stored(br#"{"claude":false,"claude":true,"codex":true}"#),
            NativeHooksSelection::off()
        );
        assert_eq!(
            selection_from_stored(br#"{"codex":true,"codex":true}"#),
            NativeHooksSelection::off()
        );
        // A repeated key that is not a harness changes nothing.
        assert_eq!(
            selection_from_stored(br#"{"other":1,"other":2,"codex":true}"#),
            NativeHooksSelection::off()
                .with(claude(), false)
                .with(codex(), true)
        );
    }

    fn change(agent: NativeHooksAgent, enabled: bool, request_id: &str) -> NativeHooksChange {
        NativeHooksChange {
            agent,
            enabled,
            request_id: request_id.into(),
            organization_id: "organization".into(),
            principal_id: "principal".into(),
            surface_id: "credential".into(),
            caller_kind: "person".into(),
        }
    }

    #[derive(Default)]
    struct PhaseAudit {
        fail: Mutex<Option<NativeHooksPhase>>,
        records: Mutex<Vec<NativeHooksEvidence>>,
    }
    impl NativeHooksAudit for PhaseAudit {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if self.fail.lock().unwrap().as_ref() == Some(&evidence.phase) {
                return Err(NativeHooksError::Audit);
            }
            self.records.lock().unwrap().push(evidence.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_change_records_the_caller_and_a_retry_keeps_one_record_per_phase() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let selection = preferences
            .set(change(claude(), true, "request-1"))
            .await
            .unwrap();
        assert!(selection.get(claude()));
        assert!(!selection.get(codex()));
        assert!(preferences.switch(claude().agent()).allowed());
        preferences
            .set(change(claude(), true, "request-1"))
            .await
            .unwrap();
        let audit = directory.join("audit").join("native-hooks");
        let records: Vec<_> = std::fs::read_dir(&audit)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        assert_eq!(records.len(), 2);
        let requested = records
            .iter()
            .map(|path| std::fs::read_to_string(path).unwrap())
            .find(|text| text.contains("\"phase\":\"requested\""))
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&requested).unwrap();
        assert_eq!(value["target"]["agent"], "claude");
        assert_eq!(value["transition"]["before"], false);
        assert_eq!(value["transition"]["requested"], true);
        assert!(value["transition"]["after"].is_null());
        assert_eq!(value["cause"], "caller_requested");
        assert_eq!(value["initiator"]["kind"], "person");
        assert_eq!(value["initiator"]["principalId"], "principal");
        assert_eq!(value["initiator"]["surfaceId"], "credential");
        assert_eq!(value["initiator"]["organizationId"], "organization");
        assert_eq!(value["correlationId"], "request-1");
        assert_eq!(value["observedAtMs"], 1_700_000_000_000u64);
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert_eq!(
            selection_from_stored(stored.as_bytes()),
            NativeHooksSelection::off()
                .with(claude(), true)
                .with(codex(), false)
        );
    }

    struct PanickingAudit;
    impl NativeHooksAudit for PanickingAudit {
        fn record(&self, _evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            panic!("save task crashed");
        }
    }

    #[tokio::test]
    async fn a_crashed_save_is_not_an_audit_failure() {
        let root = tempfile::tempdir().unwrap();
        let preferences =
            NativeHooksPreferences::open_with(root.path().join("data"), Arc::new(PanickingAudit))
                .unwrap();
        let error = preferences
            .set(change(claude(), true, "request-crash"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Interrupted);
    }

    #[tokio::test]
    async fn a_failed_requested_record_leaves_the_choice_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(PhaseAudit {
            fail: Mutex::new(Some(NativeHooksPhase::Requested)),
            records: Mutex::new(Vec::new()),
        });
        let preferences = NativeHooksPreferences::open_with(directory.clone(), audit).unwrap();
        let error = preferences
            .set(change(codex(), true, "request-2"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Audit);
        assert!(!preferences.selection().get(codex()));
        let stored = std::fs::read(directory.join("native-hooks.json")).unwrap();
        assert_eq!(selection_from_stored(&stored), NativeHooksSelection::off());
    }

    #[tokio::test]
    async fn a_failed_outcome_record_reverts_the_choice() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(PhaseAudit {
            fail: Mutex::new(Some(NativeHooksPhase::Outcome)),
            records: Mutex::new(Vec::new()),
        });
        let preferences =
            NativeHooksPreferences::open_with(directory.clone(), audit.clone()).unwrap();
        let error = preferences
            .set(change(codex(), true, "request-3"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Audit);
        assert!(!preferences.switch(codex().agent()).allowed());
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(!selection_from_stored(stored.as_bytes()).get(codex()));
        assert_eq!(audit.records.lock().unwrap().len(), 1);
        assert_eq!(
            audit.records.lock().unwrap()[0].phase,
            NativeHooksPhase::Requested
        );
    }

    #[tokio::test]
    async fn an_invalid_file_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "seed"))
            .await
            .unwrap();
        let path = directory.join("native-hooks.json");
        // Keep the private mode the store gave the file. A public mode is a
        // different case: it loads as off, and it does not stop startup.
        std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&path)
            .unwrap()
            .write_all(b"{")
            .unwrap();
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(loaded.selection(), NativeHooksSelection::off());
    }

    struct SteppingClock {
        next: std::sync::atomic::AtomicU64,
    }
    impl Clock for SteppingClock {
        fn unix_milliseconds(&self) -> u64 {
            self.next.fetch_add(1, Ordering::SeqCst)
        }
    }

    struct FailFirstOutcome {
        inner: DurableNativeHooksAudit,
        failed: std::sync::atomic::AtomicBool,
    }
    impl NativeHooksAudit for FailFirstOutcome {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if evidence.phase == NativeHooksPhase::Outcome
                && self
                    .failed
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
            {
                return Err(NativeHooksError::Audit);
            }
            self.inner.record(evidence)
        }
    }

    #[tokio::test]
    async fn a_retry_after_a_failed_outcome_keeps_the_first_observation() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let clock = Arc::new(SteppingClock {
            next: std::sync::atomic::AtomicU64::new(10),
        });
        let audit = Arc::new(FailFirstOutcome {
            inner: DurableNativeHooksAudit::new(
                directory.join("audit").join("native-hooks"),
                clock,
            )
            .unwrap(),
            failed: std::sync::atomic::AtomicBool::new(false),
        });
        let preferences = NativeHooksPreferences::open_with(directory.clone(), audit).unwrap();
        let error = preferences
            .set(change(claude(), true, "request-4"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Audit);
        assert!(!preferences.selection().get(claude()));
        let selection = preferences
            .set(change(claude(), true, "request-4"))
            .await
            .unwrap();
        assert!(selection.get(claude()));
        let audit_dir = directory.join("audit").join("native-hooks");
        let requested = std::fs::read_dir(&audit_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|path| std::fs::read_to_string(path).unwrap())
            .find(|text| text.contains("\"phase\":\"requested\""))
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&requested).unwrap();
        assert_eq!(value["observedAtMs"], 10);
        assert_eq!(value["transition"]["before"], false);
        assert_eq!(value["transition"]["requested"], true);
        assert!(value["transition"]["after"].is_null());
    }

    /// Syncs the pending-change marker, then fails every directory sync after
    /// it. Only `a_choice_renamed_into_place_is_in_effect_when_its_directory_sync_fails`
    /// uses it, so the count is that test's own.
    fn unsynced(path: &Path) -> std::io::Result<()> {
        static SYNCS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        if SYNCS.fetch_add(1, Ordering::SeqCst) == 0 {
            return sync_directory(path);
        }
        Err(std::io::Error::other("directory sync failed"))
    }

    #[tokio::test]
    async fn a_choice_renamed_into_place_is_in_effect_when_its_directory_sync_fails() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(
            DurableNativeHooksAudit::new(
                directory.join("audit").join("native-hooks"),
                Arc::new(FixedClock),
            )
            .unwrap(),
        );
        let preferences =
            NativeHooksPreferences::open_syncing(directory.clone(), audit, unsynced).unwrap();
        let error = preferences
            .set(change(claude(), true, "request-unsynced"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Storage);
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(selection_from_stored(stored.as_bytes()).get(claude()));
        // The rename could still be lost, so the change stays pending.
        assert!(directory.join(PENDING).exists());
        // The running switch agrees with the file the next start will load.
        assert!(preferences.selection().get(claude()));
        assert!(preferences.switch(claude().agent()).allowed());
        let reloaded =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(reloaded.selection(), preferences.selection());
        // A retry is not acknowledged until the directory sync succeeds.
        let retry = change(claude(), true, "request-unsynced");
        assert_eq!(
            preferences.set(retry.clone()).await.unwrap_err(),
            NativeHooksError::Storage
        );
        assert!(reloaded.set(retry).await.unwrap().get(claude()));
    }

    /// Publishes every record, then reports the outcome record as failed: the
    /// record is readable, but its directory sync was not confirmed.
    struct OutcomeUnconfirmed {
        inner: DurableNativeHooksAudit,
    }
    impl NativeHooksAudit for OutcomeUnconfirmed {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            self.inner.record(evidence)?;
            if evidence.phase == NativeHooksPhase::Outcome {
                return Err(NativeHooksError::Audit);
            }
            Ok(())
        }
    }

    /// Publishes the outcome record, then reports a failure and leaves the
    /// record unreadable: a directory takes its place.
    struct OutcomeUnreadable {
        inner: DurableNativeHooksAudit,
        directory: PathBuf,
    }
    impl NativeHooksAudit for OutcomeUnreadable {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            self.inner.record(evidence)?;
            if evidence.phase == NativeHooksPhase::Outcome {
                let path = audit_record(&self.directory, &StoredRecord::new(evidence, 0).record_id);
                std::fs::remove_file(&path).unwrap();
                std::fs::create_dir(&path).unwrap();
                return Err(NativeHooksError::Audit);
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn an_outcome_that_cannot_be_read_back_keeps_the_change_pending_and_the_harness_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(OutcomeUnreadable {
            inner: DurableNativeHooksAudit::new(audit_directory(&directory), Arc::new(FixedClock))
                .unwrap(),
            directory: directory.clone(),
        });
        let preferences = NativeHooksPreferences::open_with(directory.clone(), audit).unwrap();
        assert_eq!(
            preferences
                .set(change(claude(), true, "request-unreadable-outcome"))
                .await
                .unwrap_err(),
            NativeHooksError::Audit
        );
        assert!(!preferences.selection().get(claude()));
        assert!(directory.join(PENDING).exists());
        let stored = std::fs::read_to_string(directory.join(CHOICE)).unwrap();
        assert!(
            selection_from_stored(stored.as_bytes()).get(claude()),
            "not reverted"
        );
    }

    #[tokio::test]
    async fn a_readable_outcome_record_keeps_the_change_it_records() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(OutcomeUnconfirmed {
            inner: DurableNativeHooksAudit::new(
                directory.join("audit").join("native-hooks"),
                Arc::new(FixedClock),
            )
            .unwrap(),
        });
        let preferences = NativeHooksPreferences::open_with(directory.clone(), audit).unwrap();
        let error = preferences
            .set(change(codex(), true, "request-unconfirmed"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Audit);
        assert!(preferences.selection().get(codex()));
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(selection_from_stored(stored.as_bytes()).get(codex()));
        // The record's directory is not confirmed, so the marker stays. A
        // start that cannot sync that directory keeps the marker, and keeps
        // that harness off until the record is durable.
        assert!(directory.join(PENDING).exists());
        let restarted = NativeHooksPreferences::open_syncing(
            directory.clone(),
            Arc::new(PhaseAudit::default()),
            audit_unsynced,
        )
        .unwrap();
        assert!(!restarted.selection().get(codex()));
        assert!(directory.join(PENDING).exists());
        // The retry syncs it, meets the outcome record, and reports the
        // choice it records.
        let selection = preferences
            .set(change(codex(), true, "request-unconfirmed"))
            .await
            .unwrap();
        assert!(selection.get(codex()));
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn an_audit_record_larger_than_any_record_fails_the_retry() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let retry = change(claude(), true, "request-oversized");
        preferences.set(retry.clone()).await.unwrap();
        let outcome = record_path(&directory, &retry, NativeHooksPhase::Outcome);
        // Still the same valid record, padded past what any record needs.
        let text = std::fs::read_to_string(&outcome).unwrap();
        let padded = format!("{}{}", " ".repeat(MAX_RECORD_BYTES as usize), text);
        std::fs::write(&outcome, padded).unwrap();
        assert_eq!(
            preferences.set(retry).await.unwrap_err(),
            NativeHooksError::Audit
        );
    }

    #[tokio::test]
    async fn an_outcome_record_missing_its_attribution_is_not_evidence() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let retry = change(claude(), true, "request-bare");
        preferences.set(retry.clone()).await.unwrap();
        let outcome = record_path(&directory, &retry, NativeHooksPhase::Outcome);
        // The four fields a retry once looked at, and nothing that says who
        // asked, when, or from what.
        std::fs::write(
            &outcome,
            r#"{"target":{"agent":"claude"},"transition":{"requested":true,"after":true},"correlationId":"request-bare"}"#,
        )
        .unwrap();
        assert_eq!(
            preferences.set(retry).await.unwrap_err(),
            NativeHooksError::Audit
        );
    }

    #[test]
    fn ids_that_contain_the_separator_name_separate_records() {
        assert_ne!(
            record_name(claude(), "a:b", "c", NativeHooksPhase::Outcome),
            record_name(claude(), "a", "b:c", NativeHooksPhase::Outcome),
        );
    }

    /// Stops the command where a gateway crash would: after the file is
    /// published and before its outcome is recorded.
    struct StopsBeforeTheOutcome {
        inner: DurableNativeHooksAudit,
    }
    impl NativeHooksAudit for StopsBeforeTheOutcome {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if evidence.phase == NativeHooksPhase::Outcome {
                panic!("the gateway stopped");
            }
            self.inner.record(evidence)
        }
    }

    #[tokio::test]
    async fn a_choice_published_without_its_outcome_is_put_back_at_the_next_start() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let crashed = NativeHooksPreferences::open_with(
            directory.clone(),
            Arc::new(StopsBeforeTheOutcome {
                inner: DurableNativeHooksAudit::new(
                    directory.join("audit").join("native-hooks"),
                    Arc::new(FixedClock),
                )
                .unwrap(),
            }),
        )
        .unwrap();
        let retry = change(codex(), true, "request-crash");
        assert_eq!(
            crashed.set(retry.clone()).await.unwrap_err(),
            NativeHooksError::Interrupted
        );
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(
            selection_from_stored(stored.as_bytes()).get(codex()),
            "published"
        );
        // The next start loads the choice the audit last recorded, not the file.
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(restarted.selection(), NativeHooksSelection::off());
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(
            !selection_from_stored(stored.as_bytes()).get(codex()),
            "put back"
        );
        assert!(!directory.join(PENDING).exists());
        // The same command can then finish.
        assert!(restarted.set(retry).await.unwrap().get(codex()));
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn a_first_start_command_stopped_before_its_outcome_is_put_back_to_hooks_on() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("data");
        let crashed = NativeHooksPreferences::open_with(
            directory.clone(),
            Arc::new(StopsBeforeTheOutcome {
                inner: DurableNativeHooksAudit::new(
                    directory.join("audit").join("native-hooks"),
                    Arc::new(FixedClock),
                )
                .unwrap(),
            }),
        )
        .unwrap();
        assert_eq!(
            crashed
                .set(change(claude(), false, "request-first"))
                .await
                .unwrap_err(),
            NativeHooksError::Interrupted
        );
        assert!(directory.join(PENDING).exists());
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(restarted.selection(), NativeHooksSelection::first_start());
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn an_unreadable_marker_on_a_first_start_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("data");
        create_directory(&directory).unwrap();
        std::fs::write(directory.join(PENDING), b"{").unwrap();
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(loaded.selection(), NativeHooksSelection::off());
    }

    #[tokio::test]
    async fn a_pending_change_whose_outcome_record_contradicts_it_is_put_back() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let crashed = NativeHooksPreferences::open_with(
            directory.clone(),
            Arc::new(StopsBeforeTheOutcome {
                inner: DurableNativeHooksAudit::new(
                    directory.join("audit").join("native-hooks"),
                    Arc::new(FixedClock),
                )
                .unwrap(),
            }),
        )
        .unwrap();
        let turned_on = change(claude(), true, "request-contradicted");
        crashed.set(turned_on.clone()).await.unwrap_err();
        // A complete record under the outcome's name that records a different
        // change: the same id and phase, but Claude turned off.
        let contradicting = StoredRecord::new(
            &turned_on.evidence(NativeHooksPhase::Outcome, false, Some(false)),
            1,
        );
        let name = format!("{}.json", contradicting.record_id);
        publish(
            &audit_directory(&directory),
            &name,
            &contradicting,
            sync_directory,
        )
        .unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(restarted.selection(), NativeHooksSelection::off());
        let stored = std::fs::read_to_string(directory.join(CHOICE)).unwrap();
        assert!(!selection_from_stored(stored.as_bytes()).get(claude()));
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn an_unreadable_outcome_keeps_the_change_pending_and_the_harness_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let done = change(claude(), true, "request-unreadable");
        preferences.set(done.clone()).await.unwrap();
        let outcome = StoredRecord::new(
            &done.evidence(NativeHooksPhase::Outcome, false, Some(true)),
            0,
        );
        let path = audit_record(&directory, &outcome.record_id);
        publish(
            &directory,
            PENDING,
            &PendingChoice {
                outcome,
                before: false,
            },
            sync_directory,
        )
        .unwrap();
        // The outcome is there, but this start cannot read it.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert!(!restarted.selection().get(claude()));
        assert!(directory.join(PENDING).exists());
        let stored = std::fs::read_to_string(directory.join(CHOICE)).unwrap();
        assert!(
            selection_from_stored(stored.as_bytes()).get(claude()),
            "neither kept nor put back"
        );
        assert_eq!(
            restarted
                .set(change(codex(), true, "request-meanwhile"))
                .await
                .unwrap_err(),
            NativeHooksError::Audit
        );
    }

    /// Syncs the marker and the new file, then fails every later sync of the
    /// choice's directory: the revert renames into place but does not sync.
    fn revert_unsynced(path: &Path) -> std::io::Result<()> {
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        if !path.ends_with("audit/native-hooks") && CALLS.fetch_add(1, Ordering::SeqCst) >= 2 {
            return Err(std::io::Error::other("directory sync failed"));
        }
        sync_directory(path)
    }

    #[tokio::test]
    async fn a_revert_that_does_not_sync_keeps_the_change_pending() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences = NativeHooksPreferences::open_syncing(
            directory.clone(),
            Arc::new(PhaseAudit {
                fail: Mutex::new(Some(NativeHooksPhase::Outcome)),
                records: Mutex::new(Vec::new()),
            }),
            revert_unsynced,
        )
        .unwrap();
        assert_eq!(
            preferences
                .set(change(codex(), true, "request-unsynced-revert"))
                .await
                .unwrap_err(),
            NativeHooksError::Audit
        );
        assert!(!preferences.selection().get(codex()));
        // A crash could still undo the rename, so the marker that puts the
        // file back stays.
        assert!(directory.join(PENDING).exists());
    }

    /// Records every phase, and once the outcome is recorded makes the
    /// choice's directory read-only, so the marker cannot be removed.
    #[cfg(unix)]
    struct LockOnRecordedOutcome {
        directory: PathBuf,
    }
    #[cfg(unix)]
    impl NativeHooksAudit for LockOnRecordedOutcome {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if evidence.phase == NativeHooksPhase::Outcome {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&self.directory, std::fs::Permissions::from_mode(0o555))
                    .unwrap();
            }
            Ok(())
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_recorded_change_whose_marker_cannot_be_removed_fails_the_command() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences = NativeHooksPreferences::open_syncing(
            directory.clone(),
            Arc::new(LockOnRecordedOutcome {
                directory: directory.clone(),
            }),
            sync_directory,
        )
        .unwrap();
        let result = preferences
            .set(change(claude(), true, "request-stuck-marker"))
            .await;
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(result.unwrap_err(), NativeHooksError::Storage);
        // The outcome is recorded, so the flag follows it while the marker
        // waits for the next settlement.
        assert!(preferences.selection().get(claude()));
        assert!(directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn a_recorded_change_whose_file_rename_was_lost_is_written_again() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "request-on"))
            .await
            .unwrap();
        let off = change(claude(), false, "request-off");
        preferences.set(off.clone()).await.unwrap();
        // A crash undid the rename of the off file and the marker's removal.
        // The outcome record, which synced, says off.
        write_choice(
            &directory,
            &NativeHooksSelection::off()
                .with(claude(), true)
                .with(codex(), false),
            sync_directory,
        )
        .unwrap();
        let pending = PendingChoice {
            outcome: StoredRecord::new(
                &off.evidence(NativeHooksPhase::Outcome, true, Some(false)),
                0,
            ),
            before: true,
        };
        publish(&directory, PENDING, &pending, sync_directory).unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert!(!restarted.selection().get(claude()));
        let stored = std::fs::read_to_string(directory.join(CHOICE)).unwrap();
        assert!(!selection_from_stored(stored.as_bytes()).get(claude()));
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn hooks_turned_off_by_a_crashed_command_go_back_on_only_with_its_requested_record() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "request-on"))
            .await
            .unwrap();
        drop(preferences);
        let crashed = NativeHooksPreferences::open_with(
            directory.clone(),
            Arc::new(StopsBeforeTheOutcome {
                inner: DurableNativeHooksAudit::new(
                    audit_directory(&directory),
                    Arc::new(FixedClock),
                )
                .unwrap(),
            }),
        )
        .unwrap();
        crashed
            .set(change(claude(), false, "request-off"))
            .await
            .unwrap_err();
        // The requested record says hooks were on, so they go back on.
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert!(restarted.selection().get(claude()));
        // A marker that claims hooks were on, with no requested record behind
        // it, puts them back off.
        let forged = change(codex(), false, "request-forged");
        publish(
            &directory,
            PENDING,
            &PendingChoice {
                outcome: StoredRecord::new(
                    &forged.evidence(NativeHooksPhase::Outcome, true, Some(false)),
                    0,
                ),
                before: true,
            },
            sync_directory,
        )
        .unwrap();
        let forged_start =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert!(!forged_start.selection().get(codex()));
        assert!(forged_start.selection().get(claude()));
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn a_pending_change_whose_outcome_was_recorded_is_kept_at_the_next_start() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let done = change(claude(), true, "request-settled");
        preferences.set(done.clone()).await.unwrap();
        // A gateway that stopped after the outcome and before clearing the
        // marker leaves this behind.
        let pending = PendingChoice {
            outcome: StoredRecord::new(
                &done.evidence(NativeHooksPhase::Outcome, false, Some(true)),
                0,
            ),
            before: false,
        };
        publish(&directory, PENDING, &pending, sync_directory).unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert!(restarted.selection().get(claude()));
        assert!(!directory.join(PENDING).exists());
    }

    #[tokio::test]
    async fn an_unreadable_pending_change_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "request-before-damage"))
            .await
            .unwrap();
        let mut outcome = StoredRecord::new(
            &change(claude(), true, "request-before-damage").evidence(
                NativeHooksPhase::Outcome,
                false,
                Some(true),
            ),
            0,
        );
        outcome.record_id = "../../elsewhere".into();
        let pending = PendingChoice {
            outcome,
            before: false,
        };
        publish(&directory, PENDING, &pending, sync_directory).unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(restarted.selection(), NativeHooksSelection::off());
        // The file is written off and the marker goes, so a later start stays
        // off and the next command is not refused.
        assert!(!directory.join(PENDING).exists());
        let again = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(again.selection(), NativeHooksSelection::off());
        assert!(again
            .set(change(codex(), true, "request-after-damage"))
            .await
            .unwrap()
            .get(codex()));
    }

    #[tokio::test]
    async fn a_marker_path_that_is_a_directory_is_moved_aside_and_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "request-before-dir"))
            .await
            .unwrap();
        std::fs::create_dir(directory.join(PENDING)).unwrap();
        std::fs::write(directory.join(PENDING).join("inside"), b"x").unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(restarted.selection(), NativeHooksSelection::off());
        assert!(!directory.join(PENDING).exists());
        assert!(directory.join(SET_ASIDE).is_dir());
        // The next change can publish its own marker.
        assert!(restarted
            .set(change(codex(), true, "request-after-dir"))
            .await
            .unwrap()
            .get(codex()));
    }

    #[tokio::test]
    async fn a_marker_that_names_a_requested_record_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "request-real"))
            .await
            .unwrap();
        // The requested record of that change exists and reads back, but it
        // is not an outcome, so it cannot settle anything.
        let requested = StoredRecord::new(
            &change(claude(), true, "request-real").evidence(
                NativeHooksPhase::Requested,
                false,
                None,
            ),
            0,
        );
        assert!(audit_record(&directory, &requested.record_id).is_file());
        publish(
            &directory,
            PENDING,
            &PendingChoice {
                outcome: requested,
                before: true,
            },
            sync_directory,
        )
        .unwrap();
        let restarted =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert_eq!(restarted.selection(), NativeHooksSelection::off());
        assert!(!directory.join(PENDING).exists());
    }

    fn audit_unsynced(path: &Path) -> std::io::Result<()> {
        if path.ends_with("audit/native-hooks") {
            return Err(std::io::Error::other("audit directory sync failed"));
        }
        sync_directory(path)
    }

    #[tokio::test]
    async fn a_readable_outcome_whose_directory_does_not_sync_keeps_the_harness_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(OutcomeUnconfirmed {
            inner: DurableNativeHooksAudit::new(
                directory.join("audit").join("native-hooks"),
                Arc::new(FixedClock),
            )
            .unwrap(),
        });
        let preferences =
            NativeHooksPreferences::open_syncing(directory.clone(), audit, audit_unsynced).unwrap();
        assert_eq!(
            preferences
                .set(change(codex(), true, "request-not-durable"))
                .await
                .unwrap_err(),
            NativeHooksError::Audit
        );
        // A crash could still lose the record, so no start runs with hooks.
        assert!(!preferences.selection().get(codex()));
        assert!(directory.join(PENDING).exists());
    }

    /// Writes the requested record, then fails before writing the outcome.
    struct OutcomeNeverWritten {
        inner: DurableNativeHooksAudit,
    }
    impl NativeHooksAudit for OutcomeNeverWritten {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if evidence.phase == NativeHooksPhase::Outcome {
                return Err(NativeHooksError::Audit);
            }
            self.inner.record(evidence)
        }
    }

    #[tokio::test]
    async fn a_retry_after_the_switch_moved_does_not_reapply_its_choice() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let first = NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        first
            .set(change(claude(), true, "request-on"))
            .await
            .unwrap();
        // Already on: this request only records, and its outcome is lost.
        let failing = NativeHooksPreferences::open_with(
            directory.clone(),
            Arc::new(OutcomeNeverWritten {
                inner: DurableNativeHooksAudit::new(
                    directory.join("audit").join("native-hooks"),
                    Arc::new(FixedClock),
                )
                .unwrap(),
            }),
        )
        .unwrap();
        assert_eq!(
            failing
                .set(change(claude(), true, "request-noop"))
                .await
                .unwrap_err(),
            NativeHooksError::Audit
        );
        // Another client turns hooks off.
        let later = NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        assert!(!later
            .set(change(claude(), false, "request-off"))
            .await
            .unwrap()
            .get(claude()));
        // The retry's requested record says hooks were on before it; they
        // are off now, so it cannot finish that change.
        assert_eq!(
            later
                .set(change(claude(), true, "request-noop"))
                .await
                .unwrap_err(),
            NativeHooksError::Audit
        );
        assert!(!later.selection().get(claude()));
        let restarted = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert!(!restarted.selection().get(claude()));
    }

    #[tokio::test]
    async fn a_retry_is_not_acknowledged_until_the_outcome_records_directory_syncs() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let first = NativeHooksPreferences::open_with(
            directory.clone(),
            Arc::new(OutcomeUnconfirmed {
                inner: DurableNativeHooksAudit::new(
                    directory.join("audit").join("native-hooks"),
                    Arc::new(FixedClock),
                )
                .unwrap(),
            }),
        )
        .unwrap();
        let retry = change(codex(), true, "request-audit-unsynced");
        assert_eq!(
            first.set(retry.clone()).await.unwrap_err(),
            NativeHooksError::Audit
        );
        let audit = Arc::new(
            DurableNativeHooksAudit::new(
                directory.join("audit").join("native-hooks"),
                Arc::new(FixedClock),
            )
            .unwrap(),
        );
        let unsynced =
            NativeHooksPreferences::open_syncing(directory.clone(), audit, audit_unsynced).unwrap();
        assert_eq!(
            unsynced.set(retry.clone()).await.unwrap_err(),
            NativeHooksError::Audit
        );
        let synced = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert!(synced.set(retry).await.unwrap().get(codex()));
    }

    /// Notes what a process start would read while the outcome is recorded.
    struct SeesTheSwitch {
        switch: Mutex<Option<NativeHooksSwitch>>,
        seen: Mutex<Option<bool>>,
        fail: bool,
    }
    impl NativeHooksAudit for SeesTheSwitch {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            if evidence.phase == NativeHooksPhase::Outcome {
                let allowed = self.switch.lock().unwrap().as_ref().unwrap().allowed();
                *self.seen.lock().unwrap() = Some(allowed);
                if self.fail {
                    return Err(NativeHooksError::Audit);
                }
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_process_start_reads_the_earlier_choice_until_the_outcome_is_recorded() {
        for fail in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let audit = Arc::new(SeesTheSwitch {
                switch: Mutex::new(None),
                seen: Mutex::new(None),
                fail,
            });
            let preferences =
                NativeHooksPreferences::open_with(chosen_off(&root), audit.clone()).unwrap();
            *audit.switch.lock().unwrap() = Some(preferences.switch(codex().agent()));
            let result = preferences
                .set(change(codex(), true, "request-ordered"))
                .await;
            assert_eq!(*audit.seen.lock().unwrap(), Some(false));
            assert_eq!(result.is_ok(), !fail);
            assert_eq!(preferences.selection().get(codex()), !fail);
        }
    }

    #[tokio::test]
    async fn a_reused_request_id_for_a_different_choice_fails() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(codex(), true, "request-5"))
            .await
            .unwrap();
        let error = preferences
            .set(change(codex(), false, "request-5"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Audit);
        assert!(preferences.selection().get(codex()));
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(selection_from_stored(stored.as_bytes()).get(codex()));
        let records = std::fs::read_dir(directory.join("audit").join("native-hooks")).unwrap();
        assert_eq!(records.count(), 2);
    }

    #[tokio::test]
    async fn a_file_without_an_outcome_loads_as_written() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        preferences
            .set(change(claude(), true, "request-6"))
            .await
            .unwrap();
        let audit_dir = directory.join("audit").join("native-hooks");
        for entry in std::fs::read_dir(&audit_dir).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            if text.contains("\"phase\":\"outcome\"") {
                std::fs::remove_file(path).unwrap();
            }
        }
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert!(loaded.selection().get(claude()));
        assert!(!loaded.selection().get(codex()));
    }

    #[tokio::test]
    async fn an_agent_caller_is_recorded_as_an_agent() {
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let preferences =
            NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let mut requested = change(codex(), true, "request-agent");
        requested.caller_kind = "agent".into();
        preferences.set(requested).await.unwrap();
        let audit = directory.join("audit").join("native-hooks");
        let recorded = std::fs::read_dir(&audit)
            .unwrap()
            .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
            .find(|text| text.contains("\"phase\":\"requested\""))
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&recorded).unwrap();
        assert_eq!(value["initiator"]["kind"], "agent");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn review_a_public_mode_choice_file_loads_as_off() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let path = directory.join("native-hooks.json");
        std::fs::write(&path, br#"{"claude":true,"codex":true}"#).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(loaded.selection(), NativeHooksSelection::off());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_choice_file_larger_than_any_choice_loads_as_off() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let path = directory.join("native-hooks.json");
        // Valid JSON that would turn both on if it were read whole.
        let padded = format!(
            r#"{{"claude":true,{}"codex":true}}"#,
            " ".repeat(MAX_CHOICE_BYTES as usize)
        );
        std::fs::write(&path, padded).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(loaded.selection(), NativeHooksSelection::off());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn review_a_symlinked_choice_file_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("data");
        NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        let real = directory.join("elsewhere.json");
        std::fs::write(&real, br#"{"claude":true,"codex":true}"#).unwrap();
        std::os::unix::fs::symlink(&real, directory.join("native-hooks.json")).unwrap();
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(loaded.selection(), NativeHooksSelection::off());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn review_a_directory_in_place_of_the_choice_file_loads_as_off() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("data");
        NativeHooksPreferences::open(directory.clone(), Arc::new(FixedClock)).unwrap();
        std::fs::create_dir(directory.join("native-hooks.json")).unwrap();
        let loaded = NativeHooksPreferences::open(directory, Arc::new(FixedClock)).unwrap();
        assert_eq!(loaded.selection(), NativeHooksSelection::off());
    }

    #[cfg(unix)]
    struct LockOnOutcome {
        directory: PathBuf,
        locked: AtomicBool,
    }
    #[cfg(unix)]
    impl NativeHooksAudit for LockOnOutcome {
        fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError> {
            use std::os::unix::fs::PermissionsExt;
            // Only the first outcome fails.
            if evidence.phase == NativeHooksPhase::Outcome
                && !self.locked.swap(true, Ordering::SeqCst)
            {
                std::fs::set_permissions(&self.directory, std::fs::Permissions::from_mode(0o500))
                    .unwrap();
                return Err(NativeHooksError::Audit);
            }
            Ok(())
        }
    }

    #[cfg(unix)]
    struct RestoreMode(PathBuf);
    #[cfg(unix)]
    impl Drop for RestoreMode {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_failed_revert_keeps_the_recorded_flag_and_the_next_command_puts_the_file_back() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let directory = chosen_off(&root);
        let audit = Arc::new(LockOnOutcome {
            directory: directory.clone(),
            locked: AtomicBool::new(false),
        });
        let preferences = NativeHooksPreferences::open_with(directory.clone(), audit).unwrap();
        let _restore = RestoreMode(directory.clone());
        let error = preferences
            .set(change(codex(), true, "request-7"))
            .await
            .unwrap_err();
        assert_eq!(error, NativeHooksError::Audit);
        // No outcome was recorded, so process starts keep the earlier choice.
        assert!(!preferences.selection().get(codex()));
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let stored = std::fs::read_to_string(directory.join("native-hooks.json")).unwrap();
        assert!(selection_from_stored(stored.as_bytes()).get(codex()));
        assert!(directory.join(PENDING).exists());
        // The next command, for the other harness, first puts Codex back:
        // its own marker must not replace one that still has work to do.
        let selection = preferences
            .set(change(claude(), true, "request-8"))
            .await
            .unwrap();
        assert_eq!(
            selection,
            NativeHooksSelection::off()
                .with(claude(), true)
                .with(codex(), false)
        );
        let stored = std::fs::read_to_string(directory.join(CHOICE)).unwrap();
        assert_eq!(
            selection_from_stored(stored.as_bytes()),
            NativeHooksSelection::off()
                .with(claude(), true)
                .with(codex(), false)
        );
        assert!(!directory.join(PENDING).exists());
    }
}
