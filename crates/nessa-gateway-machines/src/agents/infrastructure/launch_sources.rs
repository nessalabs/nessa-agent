//! `launch-sources.json`: the stored launch source of every agent, written
//! through a private temporary file renamed into place.
//!
//! ```text
//! open(seed from config.json when no file) ──▶ selection() ──▶ provider build, agents.list
//! set(change) ──▶ requested record ──▶ file replaced ──▶ outcome record
//!                                            └──▶ changes() wakes agents.list readers
//! ```
//!
//! The cached selection follows the file: once the file is renamed into
//! place it is the stored choice, even when the directory sync after it
//! fails, so `agents.list` and the next start agree.

use crate::agents::application::{
    ExecutablePin, LaunchSourceAudit, LaunchSourceAuditFailed, LaunchSourceChange,
    LaunchSourceChoice, LaunchSourceEvidence, LaunchSourcePhase, LaunchSourceRestart,
    LaunchSourceRestartPhase, LaunchSourceSelection, LaunchSourceSetting, PinStore,
    PinStoreFailure, RuntimePins,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use nessa_types::agents::AgentId;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const FILE: &str = "launch-sources.json";
const MAX_BYTES: u64 = 1024 * 1024;

/// Why a launch source could not be stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchSourceError {
    /// The agent has no mock.
    NotOffered,
    /// The file could not be written, or was written and its directory not
    /// synced; `selection()` is what the file holds either way.
    Storage,
    /// The request id was used before for another choice, or the stored
    /// choice has moved since its first attempt; a new request id makes the
    /// change.
    RequestReused,
    /// An audit record was not written. Before the change, nothing moved;
    /// after it, the change stands and its requested record names the caller.
    Audit,
}

/// Where a failed write stopped.
enum WriteFailure {
    /// The file in place is the one before.
    Unpublished,
    /// The new file is in place; its directory sync failed.
    Unsynced,
}

/// The stored launch sources, and a wake for each change.
pub struct LaunchSourcePreferences {
    directory: PathBuf,
    stored: Mutex<Stored>,
    changes: tokio::sync::watch::Sender<u64>,
    audit: Arc<dyn LaunchSourceAudit>,
    sync: DirectorySync,
}

type DirectorySync = fn(&Path) -> std::io::Result<()>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Stored {
    selection: LaunchSourceSelection,
    slots: BTreeMap<String, Slot>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Slot {
    revision: u64,
    writer: Option<String>,
}

fn slot_name(change: &LaunchSourceChange) -> String {
    let kind = match change.setting {
        LaunchSourceSetting::Source(_) => "source",
        LaunchSourceSetting::Pin(_) => "pin",
    };
    format!("{kind}:{}", change.agent.name())
}

fn command_id(change: &LaunchSourceChange) -> String {
    let correlation = json!([change.agent.name(), change.principal_id, change.request_id]);
    format!("{:x}", Sha256::digest(correlation.to_string().as_bytes()))
}

impl LaunchSourcePreferences {
    /// Load `launch-sources.json` under `directory`. When there is no file,
    /// `seed` (the agents config.json marks `"mock": true`) is the stored
    /// choice, written once so the file is from then on the only authority.
    pub fn open(
        directory: PathBuf,
        seed: &[AgentId],
        audit: Arc<dyn LaunchSourceAudit>,
    ) -> Result<Arc<Self>, LaunchSourceError> {
        Self::open_with(directory, seed, audit, sync_directory)
    }

    fn open_with(
        directory: PathBuf,
        seed: &[AgentId],
        audit: Arc<dyn LaunchSourceAudit>,
        sync: DirectorySync,
    ) -> Result<Arc<Self>, LaunchSourceError> {
        create_directory(&directory).map_err(|_| LaunchSourceError::Storage)?;
        let stored = match read(&directory.join(FILE)) {
            Some(stored) => stored,
            None => {
                let seeded = Stored {
                    selection: seed.iter().fold(
                        LaunchSourceSelection::default(),
                        |selection, agent| {
                            selection
                                .with(*agent, LaunchSourceChoice::Mock)
                                .unwrap_or(selection)
                        },
                    ),
                    slots: BTreeMap::new(),
                };
                if seeded != Stored::default() {
                    write(&directory, &seeded, sync).map_err(|_| LaunchSourceError::Storage)?;
                }
                seeded
            }
        };
        Ok(Arc::new(Self {
            directory,
            stored: Mutex::new(stored),
            changes: tokio::sync::watch::Sender::new(0),
            audit,
            sync,
        }))
    }

    /// Record a restart onto the stored choices, through the same audit as
    /// a change.
    pub fn record_restart(
        &self,
        restart: &LaunchSourceRestart,
        phase: LaunchSourceRestartPhase,
    ) -> Result<(), LaunchSourceError> {
        self.audit
            .record_restart(restart, phase)
            .map_err(|_| LaunchSourceError::Audit)
    }

    /// The choice stored now.
    pub fn selection(&self) -> LaunchSourceSelection {
        self.stored
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .selection
            .clone()
    }

    /// Store the change's choice, recorded before and after. Answers whether
    /// this command changed the stored choice.
    pub fn set(&self, change: LaunchSourceChange) -> Result<bool, LaunchSourceError> {
        let mut current = self.stored.lock().unwrap_or_else(|p| p.into_inner());
        let next = current
            .selection
            .with_setting(change.agent, &change.setting)
            .ok_or(LaunchSourceError::NotOffered)?;
        let audit = |failed: LaunchSourceAuditFailed| {
            let LaunchSourceAuditFailed = failed;
            LaunchSourceError::Audit
        };
        let first = self.audit.requested(&change).map_err(audit)?;
        if first.as_ref().is_some_and(|first| {
            first.change.setting != change.setting || first.change.asked != change.asked
        }) {
            return Err(LaunchSourceError::RequestReused);
        }
        if self.audit.finished(&change).map_err(audit)? {
            (self.sync)(&self.directory).map_err(|_| LaunchSourceError::Storage)?;
            return Ok(false);
        }
        let now = change.setting.current(&current.selection, change.agent);
        let name = slot_name(&change);
        let slot = current.slots.get(&name).cloned().unwrap_or_default();
        let (before, revision, landed) = match first {
            None => (now, slot.revision, false),
            Some(first) if first.revision == slot.revision => (first.before, first.revision, false),
            Some(first)
                if first.revision + 1 == slot.revision
                    && slot.writer.as_deref() == Some(command_id(&change).as_str()) =>
            {
                (first.before, first.revision, true)
            }
            Some(_) => return Err(LaunchSourceError::RequestReused),
        };
        self.record(&change.evidence(
            LaunchSourcePhase::Requested,
            before.clone(),
            None,
            revision,
        ))?;
        let applied = landed || next != current.selection;
        let written = if next != current.selection {
            let written = Slot {
                revision: slot.revision + 1,
                writer: Some(command_id(&change)),
            };
            let stored = Stored {
                selection: next,
                slots: current
                    .slots
                    .iter()
                    .map(|(each, slot)| (each.clone(), slot.clone()))
                    .filter(|(each, _)| *each != name)
                    .chain([(name.clone(), written)])
                    .collect(),
            };
            match write(&self.directory, &stored, self.sync) {
                Err(WriteFailure::Unpublished) => return Err(LaunchSourceError::Storage),
                outcome => {
                    *current = stored;
                    self.changes.send_modify(|count| *count += 1);
                    outcome.map_err(|_| LaunchSourceError::Storage)
                }
            }
        } else {
            (self.sync)(&self.directory).map_err(|_| LaunchSourceError::Storage)
        };
        let after = change.setting.current(&current.selection, change.agent);
        drop(current);
        written?;
        self.record(&change.evidence(LaunchSourcePhase::Outcome, before, Some(after), revision))?;
        Ok(applied)
    }

    fn record(&self, evidence: &LaunchSourceEvidence) -> Result<(), LaunchSourceError> {
        self.audit
            .record(evidence)
            .map_err(|LaunchSourceAuditFailed| LaunchSourceError::Audit)
    }

    /// Wakes after each stored change.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

impl RuntimePins for LaunchSourcePreferences {
    fn pin(&self, agent: AgentId) -> Option<PathBuf> {
        self.selection().pin(agent).map(|pin| pin.path().to_owned())
    }
}

impl PinStore for LaunchSourcePreferences {
    fn first_attempt(
        &self,
        change: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceSetting>, PinStoreFailure> {
        match self.audit.requested(change) {
            Err(LaunchSourceAuditFailed) => Err(PinStoreFailure::Audit),
            Ok(None) => Ok(None),
            Ok(Some(first)) if first.change.asked == change.asked => Ok(Some(first.change.setting)),
            Ok(Some(_)) => Err(PinStoreFailure::RequestReused),
        }
    }

    fn store(&self, change: LaunchSourceChange) -> Result<bool, PinStoreFailure> {
        self.set(change).map_err(|error| match error {
            LaunchSourceError::RequestReused | LaunchSourceError::NotOffered => {
                PinStoreFailure::RequestReused
            }
            LaunchSourceError::Storage => PinStoreFailure::Storage,
            LaunchSourceError::Audit => PinStoreFailure::Audit,
        })
    }
}

/// The stored selection, or none when there is no file. A file that cannot
/// be read or parsed runs every agent on its own program: the mock is a
/// developer's choice, and its absence never stops the gateway.
fn read(path: &Path) -> Option<Stored> {
    let file = match open(path, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "launch sources could not be opened; every agent runs its own program");
            return Some(Stored::default());
        }
    };
    let mut bytes = Vec::new();
    if file.take(MAX_BYTES + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_BYTES {
        tracing::warn!(path = %path.display(), "launch sources could not be read; every agent runs its own program");
        return Some(Stored::default());
    }
    Some(parse(&bytes))
}

const SLOTS: &str = "slots";
const REVISION: &str = "revision";
const WRITER: &str = "writer";
const PINS: &str = "pins";

fn parse(bytes: &[u8]) -> Stored {
    let Ok(Value::Object(members)) = serde_json::from_slice::<Value>(bytes) else {
        return Stored::default();
    };
    let slots = members
        .get(SLOTS)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, slot)| {
            (
                name.clone(),
                Slot {
                    revision: slot.get(REVISION).and_then(Value::as_u64).unwrap_or(0),
                    writer: slot.get(WRITER).and_then(Value::as_str).map(str::to_owned),
                },
            )
        })
        .collect();
    let selection = members
        .iter()
        .filter_map(|(name, value)| {
            Some((
                AgentId::parse(name)?,
                LaunchSourceChoice::named(value.as_str()?)?,
            ))
        })
        .fold(
            LaunchSourceSelection::default(),
            |selection, (agent, choice)| selection.with_stored(agent, choice),
        );
    let selection = members
        .get(PINS)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, path)| {
            Some((
                AgentId::parse(name)?,
                ExecutablePin::new(Path::new(path.as_str()?))?,
            ))
        })
        .fold(selection, |selection, (agent, pin)| {
            selection.with_pin(agent, Some(pin))
        });
    Stored { selection, slots }
}

fn write(directory: &Path, stored: &Stored, sync: DirectorySync) -> Result<(), WriteFailure> {
    let mut document: Map<String, Value> = stored
        .selection
        .choices()
        .map(|(agent, choice)| (agent.name().to_owned(), Value::from(choice.name())))
        .collect();
    let pins: Map<String, Value> = stored
        .selection
        .pins()
        .map(|(agent, pin)| (agent.name().to_owned(), Value::from(pin.as_str())))
        .collect();
    if !pins.is_empty() {
        document.insert(PINS.to_owned(), Value::Object(pins));
    }
    let slots: Map<String, Value> = stored
        .slots
        .iter()
        .map(|(name, slot)| {
            (
                name.clone(),
                json!({ REVISION: slot.revision, WRITER: slot.writer }),
            )
        })
        .collect();
    if !slots.is_empty() {
        document.insert(SLOTS.to_owned(), Value::Object(slots));
    }
    let bytes = serde_json::to_vec(&document).map_err(|_| WriteFailure::Unpublished)?;
    if bytes.len() as u64 >= MAX_BYTES {
        return Err(WriteFailure::Unpublished);
    }
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| WriteFailure::Unpublished)?;
    file.as_file_mut()
        .write_all(&bytes)
        .map_err(|_| WriteFailure::Unpublished)?;
    file.as_file_mut()
        .write_all(b"\n")
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| WriteFailure::Unpublished)?;
    file.persist(&directory.join(FILE))
        .map_err(|_| WriteFailure::Unpublished)?;
    sync(directory).map_err(|_| WriteFailure::Unsynced)
}

/// Audit records of launch source changes, one file each under
/// `audit/launch-sources`. A retry of a command keeps the record its first
/// attempt wrote.
pub struct DurableLaunchSourceAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableLaunchSourceAudit {
    pub fn new(state_directory: &Path, clock: Arc<dyn Clock>) -> Result<Self, LaunchSourceError> {
        let directory = state_directory.join("audit").join("launch-sources");
        create_directory(&directory).map_err(|_| LaunchSourceError::Audit)?;
        Ok(Self { directory, clock })
    }
}

impl DurableLaunchSourceAudit {
    fn path(&self, change: &LaunchSourceChange, phase: LaunchSourcePhase) -> (String, PathBuf) {
        let correlation = json!([
            change.agent.name(),
            change.principal_id,
            change.request_id,
            phase.name()
        ])
        .to_string();
        let name = format!("launch-source-{:x}", Sha256::digest(correlation.as_bytes()));
        let path = self.directory.join(format!("{name}.json"));
        (name, path)
    }

    fn stored(path: &Path) -> Result<Option<Value>, LaunchSourceAuditFailed> {
        let file = match open(path, OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(LaunchSourceAuditFailed),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| LaunchSourceAuditFailed)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| LaunchSourceAuditFailed)
    }
}

/// A stored record with its observation time left out: the time is set when
/// the record is first written, and a retry's record matches it without it.
fn without_time(mut record: Value) -> Value {
    if let Value::Object(members) = &mut record {
        members.remove("observedAtMs");
    }
    record
}

impl LaunchSourceAudit for DurableLaunchSourceAudit {
    fn finished(&self, change: &LaunchSourceChange) -> Result<bool, LaunchSourceAuditFailed> {
        let (_, path) = self.path(change, LaunchSourcePhase::Outcome);
        if Self::stored(&path)?.is_none() {
            return Ok(false);
        }
        sync_directory(&self.directory).map_err(|_| LaunchSourceAuditFailed)?;
        Ok(true)
    }

    fn requested(
        &self,
        change: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceEvidence>, LaunchSourceAuditFailed> {
        let (_, path) = self.path(change, LaunchSourcePhase::Requested);
        let Some(stored) = Self::stored(&path)? else {
            return Ok(None);
        };
        let transition = &stored["transition"];
        let kind = stored["kind"].as_str();
        let setting =
            |field: &str| setting_named(kind, &transition[field]).ok_or(LaunchSourceAuditFailed);
        Ok(Some(LaunchSourceEvidence {
            change: LaunchSourceChange {
                setting: setting("requested")?,
                asked: stored["asked"].as_str().map(str::to_owned),
                ..change.clone()
            },
            phase: LaunchSourcePhase::Requested,
            before: setting("before")?,
            after: None,
            revision: stored["revision"].as_u64().ok_or(LaunchSourceAuditFailed)?,
        }))
    }

    fn record(&self, evidence: &LaunchSourceEvidence) -> Result<(), LaunchSourceAuditFailed> {
        let change = &evidence.change;
        let (name, destination) = self.path(change, evidence.phase);
        let record = json!({
            "recordId": name,
            "kind": setting_kind(&change.setting),
            "target": { "agent": change.agent.name() },
            "transition": {
                "before": setting_value(&evidence.before),
                "requested": setting_value(&change.setting),
                "after": evidence.after.as_ref().map(setting_value),
                "phase": evidence.phase.name(),
            },
            "cause": "caller_requested",
            "initiator": {
                "kind": change.caller_kind,
                "principalId": change.principal_id,
                "surfaceId": change.surface_id,
                "organizationId": change.organization_id,
            },
            "correlationId": change.request_id,
            "asked": change.asked,
            "revision": evidence.revision,
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        self.write(&destination, record)?;
        Run::here().raise(fact(evidence));
        Ok(())
    }

    fn record_restart(
        &self,
        restart: &LaunchSourceRestart,
        phase: LaunchSourceRestartPhase,
    ) -> Result<(), LaunchSourceAuditFailed> {
        let correlation =
            json!([restart.principal_id, restart.request_id, phase.name()]).to_string();
        let name = format!(
            "launch-source-restart-{:x}",
            Sha256::digest(correlation.as_bytes())
        );
        let destination = self.directory.join(format!("{name}.json"));
        let owed: Vec<Value> = restart
            .owed
            .iter()
            .map(|(agent, started, stored)| {
                json!({ "agent": agent.name(), "started": started.name(), "stored": stored.name() })
            })
            .collect();
        let record = json!({
            "recordId": name,
            "kind": "launch_source_restart",
            "target": { "owed": owed },
            "transition": { "phase": phase.name() },
            "cause": "caller_requested",
            "initiator": {
                "kind": restart.caller_kind,
                "principalId": restart.principal_id,
                "surfaceId": restart.surface_id,
                "organizationId": restart.organization_id,
            },
            "correlationId": restart.request_id,
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        self.write(&destination, record)?;
        Run::here().raise(restart_fact(phase));
        Ok(())
    }
}

fn restart_fact(phase: LaunchSourceRestartPhase) -> Fact {
    Fact::new(match phase {
        LaunchSourceRestartPhase::Requested => "agent.restart_requested",
        LaunchSourceRestartPhase::Exec => "agent.restarting",
        LaunchSourceRestartPhase::ExecFailed => "agent.restart_failed",
        LaunchSourceRestartPhase::Cancelled => "agent.restart_cancelled",
    })
}

fn fact(evidence: &LaunchSourceEvidence) -> Fact {
    let (requested, set) = match &evidence.change.setting {
        LaunchSourceSetting::Source(_) => (
            "agent.launch_source_change_requested",
            "agent.launch_source_set",
        ),
        LaunchSourceSetting::Pin(_) => (
            "agent.program_pin_change_requested",
            "agent.program_pin_set",
        ),
    };
    let name = match evidence.phase {
        LaunchSourcePhase::Requested => requested,
        LaunchSourcePhase::Outcome => set,
    };
    let fact = Fact::new(name).id("agent", evidence.change.agent.name());
    match &evidence.change.setting {
        LaunchSourceSetting::Source(choice) => fact.word("to", choice.name()),
        LaunchSourceSetting::Pin(pin) => {
            fact.word("to", if pin.is_some() { "pinned" } else { "unpinned" })
        }
    }
}

const SOURCE_KIND: &str = "launch_source";
const PIN_KIND: &str = "executable_pin";

fn setting_kind(setting: &LaunchSourceSetting) -> &'static str {
    match setting {
        LaunchSourceSetting::Source(_) => SOURCE_KIND,
        LaunchSourceSetting::Pin(_) => PIN_KIND,
    }
}

fn setting_value(setting: &LaunchSourceSetting) -> Value {
    match setting {
        LaunchSourceSetting::Source(choice) => Value::from(choice.name()),
        LaunchSourceSetting::Pin(pin) => pin
            .as_ref()
            .map_or(Value::Null, |pin| Value::from(pin.as_str())),
    }
}

fn setting_named(kind: Option<&str>, value: &Value) -> Option<LaunchSourceSetting> {
    match (kind?, value) {
        (SOURCE_KIND, Value::String(name)) => {
            LaunchSourceChoice::named(name).map(LaunchSourceSetting::Source)
        }
        (PIN_KIND, Value::Null) => Some(LaunchSourceSetting::Pin(None)),
        (PIN_KIND, Value::String(path)) => {
            ExecutablePin::new(Path::new(path)).map(|pin| LaunchSourceSetting::Pin(Some(pin)))
        }
        _ => None,
    }
}

impl DurableLaunchSourceAudit {
    /// Publish `record` at `destination` once. A record already there must
    /// agree with it, apart from its observation time.
    fn write(&self, destination: &Path, record: Value) -> Result<(), LaunchSourceAuditFailed> {
        let agrees = |stored: Option<Value>| {
            stored.is_some_and(|stored| without_time(stored) == without_time(record.clone()))
        };
        if let Some(stored) = Self::stored(destination)? {
            return if agrees(Some(stored)) {
                sync_directory(&self.directory).map_err(|_| LaunchSourceAuditFailed)
            } else {
                Err(LaunchSourceAuditFailed)
            };
        }
        let mut file =
            PrivateTempFile::new_in(&self.directory).map_err(|_| LaunchSourceAuditFailed)?;
        serde_json::to_writer(file.as_file_mut(), &record).map_err(|_| LaunchSourceAuditFailed)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| LaunchSourceAuditFailed)?;
        match file.publish(destination) {
            Ok(()) => {}
            Err(error)
                if error.kind() == ErrorKind::AlreadyExists
                    && agrees(Self::stored(destination)?) => {}
            Err(_) => return Err(LaunchSourceAuditFailed),
        }
        sync_directory(&self.directory).map_err(|_| LaunchSourceAuditFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn private() -> tempfile::TempDir {
        tempfile::tempdir().expect("temporary directory")
    }

    #[derive(Default)]
    struct Recorded {
        records: Mutex<Vec<LaunchSourceEvidence>>,
        fail_from: Option<usize>,
        fail_outcome_of: Option<&'static str>,
        calls: AtomicUsize,
    }

    impl LaunchSourceAudit for Recorded {
        fn record_restart(
            &self,
            _restart: &LaunchSourceRestart,
            _phase: LaunchSourceRestartPhase,
        ) -> Result<(), LaunchSourceAuditFailed> {
            Ok(())
        }

        fn requested(
            &self,
            change: &LaunchSourceChange,
        ) -> Result<Option<LaunchSourceEvidence>, LaunchSourceAuditFailed> {
            Ok(self
                .records
                .lock()
                .unwrap()
                .iter()
                .find(|record| {
                    record.phase == LaunchSourcePhase::Requested
                        && record.change.request_id == change.request_id
                        && record.change.agent == change.agent
                })
                .cloned())
        }

        fn finished(&self, change: &LaunchSourceChange) -> Result<bool, LaunchSourceAuditFailed> {
            Ok(self.records.lock().unwrap().iter().any(|record| {
                record.phase == LaunchSourcePhase::Outcome
                    && record.change.request_id == change.request_id
                    && record.change.agent == change.agent
            }))
        }

        fn record(&self, evidence: &LaunchSourceEvidence) -> Result<(), LaunchSourceAuditFailed> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail_from.is_some_and(|from| call >= from)
                || (evidence.phase == LaunchSourcePhase::Outcome
                    && self.fail_outcome_of == Some(evidence.change.request_id.as_str()))
            {
                return Err(LaunchSourceAuditFailed);
            }
            self.records.lock().unwrap().push(evidence.clone());
            Ok(())
        }
    }

    fn recorded() -> Arc<Recorded> {
        Arc::new(Recorded::default())
    }

    fn change(agent: AgentId, choice: LaunchSourceChoice) -> LaunchSourceChange {
        LaunchSourceChange {
            agent,
            setting: choice.into(),
            asked: None,
            request_id: "request-1".into(),
            organization_id: "org".into(),
            principal_id: "person".into(),
            surface_id: "desktop".into(),
            caller_kind: "person".into(),
        }
    }

    #[test]
    fn config_seeds_the_stored_choice_once_and_the_file_wins_after() {
        let directory = private();
        let path = directory.path().join("agents");
        let first = LaunchSourcePreferences::open(path.clone(), &[AgentId::CLAUDE], recorded())
            .expect("open");
        assert_eq!(
            first.selection().get(AgentId::CLAUDE),
            LaunchSourceChoice::Mock
        );
        first
            .set(change(AgentId::CLAUDE, LaunchSourceChoice::Default))
            .expect("set");
        let again =
            LaunchSourcePreferences::open(path, &[AgentId::CLAUDE], recorded()).expect("reopen");
        assert_eq!(
            again.selection().get(AgentId::CLAUDE),
            LaunchSourceChoice::Default
        );
    }

    #[test]
    fn a_set_is_recorded_before_and_after_stored_wakes_readers_and_a_repeat_changes_nothing() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = recorded();
        let preferences =
            LaunchSourcePreferences::open(path.clone(), &[], audit.clone()).expect("open");
        let mut changes = preferences.changes();
        assert_eq!(
            preferences.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Ok(true)
        );
        assert!(changes.has_changed().expect("sender alive"));
        let records = audit.records.lock().unwrap().clone();
        assert_eq!(
            records
                .iter()
                .map(|record| (record.phase, record.before.clone(), record.after.clone()))
                .collect::<Vec<_>>(),
            vec![
                (
                    LaunchSourcePhase::Requested,
                    LaunchSourceChoice::Default.into(),
                    None
                ),
                (
                    LaunchSourcePhase::Outcome,
                    LaunchSourceChoice::Default.into(),
                    Some(LaunchSourceChoice::Mock.into())
                ),
            ]
        );
        assert_eq!(records[0].change.principal_id, "person");
        changes.mark_unchanged();
        assert_eq!(
            preferences.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Ok(false)
        );
        assert!(!changes.has_changed().expect("sender alive"));
        let reopened = LaunchSourcePreferences::open(path, &[], recorded()).expect("reopen");
        assert_eq!(
            reopened.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Mock
        );
    }

    #[test]
    fn a_requested_record_that_is_not_written_leaves_the_choice_alone() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = Arc::new(Recorded {
            fail_from: Some(0),
            ..Recorded::default()
        });
        let preferences = LaunchSourcePreferences::open(path.clone(), &[], audit).expect("open");
        assert_eq!(
            preferences.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Err(LaunchSourceError::Audit)
        );
        assert_eq!(
            preferences.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Default
        );
        assert!(!path.join(FILE).exists());
    }

    #[test]
    fn an_outcome_record_that_is_not_written_fails_the_command_and_the_change_stands() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = Arc::new(Recorded {
            fail_from: Some(1),
            ..Recorded::default()
        });
        let preferences =
            LaunchSourcePreferences::open(path.clone(), &[], audit.clone()).expect("open");
        assert_eq!(
            preferences.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Err(LaunchSourceError::Audit)
        );
        assert_eq!(
            audit.records.lock().unwrap()[0].phase,
            LaunchSourcePhase::Requested
        );
        let reopened = LaunchSourcePreferences::open(path, &[], recorded()).expect("reopen");
        assert_eq!(preferences.selection(), reopened.selection());
        assert_eq!(
            reopened.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Mock
        );
    }

    #[test]
    fn a_failed_sync_after_the_rename_still_shows_the_stored_file_and_a_repeat_finishes_it() {
        fn failing(_: &Path) -> std::io::Result<()> {
            Err(std::io::Error::other("sync"))
        }
        let directory = private();
        let path = directory.path().join("agents");
        let audit = recorded();
        let failing_sync =
            LaunchSourcePreferences::open_with(path.clone(), &[], audit.clone(), failing)
                .expect("open");
        let changes = failing_sync.changes();
        assert_eq!(
            failing_sync.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Err(LaunchSourceError::Storage)
        );
        assert!(changes.has_changed().expect("sender alive"));
        let reopened =
            LaunchSourcePreferences::open(path.clone(), &[], recorded()).expect("reopen");
        assert_eq!(failing_sync.selection(), reopened.selection());
        assert_eq!(
            reopened.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Mock
        );
        assert_eq!(
            reopened.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Ok(false)
        );
    }

    #[test]
    fn a_request_id_reused_for_another_choice_is_refused_and_a_retry_finishes() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = Arc::new(Recorded {
            fail_from: Some(1),
            ..Recorded::default()
        });
        let preferences = LaunchSourcePreferences::open(path, &[], audit.clone()).expect("open");
        assert_eq!(
            preferences.set(change(AgentId::CODEX, LaunchSourceChoice::Mock)),
            Err(LaunchSourceError::Audit)
        );
        assert_eq!(
            preferences.set(change(AgentId::CODEX, LaunchSourceChoice::Default)),
            Err(LaunchSourceError::RequestReused)
        );
        assert_eq!(
            preferences.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Mock
        );
        let first = audit.records.lock().unwrap()[0].clone();
        assert_eq!(first.before, LaunchSourceChoice::Default.into());
    }

    #[test]
    fn a_retry_of_a_finished_command_never_undoes_a_later_one() {
        let directory = private();
        let path = directory.path().join("agents");
        let preferences = LaunchSourcePreferences::open(path, &[], recorded()).expect("open");
        let first = change(AgentId::CODEX, LaunchSourceChoice::Mock);
        assert_eq!(preferences.set(first.clone()), Ok(true));
        let later = LaunchSourceChange {
            request_id: "request-2".into(),
            ..change(AgentId::CODEX, LaunchSourceChoice::Default)
        };
        assert_eq!(preferences.set(later), Ok(true));
        assert_eq!(preferences.set(first), Ok(false));
        assert_eq!(
            preferences.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Default
        );
    }

    #[test]
    fn an_unfinished_retry_after_a_later_change_is_refused() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = Arc::new(Recorded {
            fail_outcome_of: Some("request-1"),
            ..Recorded::default()
        });
        let preferences = LaunchSourcePreferences::open(path, &[], audit).expect("open");
        let first = change(AgentId::CODEX, LaunchSourceChoice::Mock);
        assert_eq!(
            preferences.set(first.clone()),
            Err(LaunchSourceError::Audit)
        );
        let later = LaunchSourceChange {
            request_id: "request-2".into(),
            ..change(AgentId::CODEX, LaunchSourceChoice::Default)
        };
        assert_eq!(preferences.set(later), Ok(true));
        assert_eq!(
            preferences.set(first),
            Err(LaunchSourceError::RequestReused)
        );
        assert_eq!(
            preferences.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Default
        );
    }

    #[test]
    fn a_retry_never_claims_another_command_s_write() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = recorded();
        let first = change(AgentId::CODEX, LaunchSourceChoice::Mock);
        audit
            .record(&first.evidence(
                LaunchSourcePhase::Requested,
                LaunchSourceChoice::Default.into(),
                None,
                0,
            ))
            .expect("requested");
        let preferences = LaunchSourcePreferences::open(path, &[], audit).expect("open");
        let other = LaunchSourceChange {
            principal_id: "someone-else".into(),
            request_id: "request-2".into(),
            ..change(AgentId::CODEX, LaunchSourceChoice::Mock)
        };
        assert_eq!(preferences.set(other), Ok(true));
        assert_eq!(
            preferences.set(first),
            Err(LaunchSourceError::RequestReused)
        );
    }

    #[test]
    fn durable_records_refuse_a_different_record_for_the_same_command() {
        struct Fixed;
        impl Clock for Fixed {
            fn unix_milliseconds(&self) -> u64 {
                7
            }
        }
        let directory = private();
        let audit =
            DurableLaunchSourceAudit::new(directory.path(), Arc::new(Fixed)).expect("audit");
        let mock = change(AgentId::CODEX, LaunchSourceChoice::Mock);
        audit
            .record(&mock.evidence(
                LaunchSourcePhase::Requested,
                LaunchSourceChoice::Default.into(),
                None,
                0,
            ))
            .expect("first");
        let found = audit.requested(&mock).expect("read").expect("stored");
        assert_eq!(found.before, LaunchSourceChoice::Default.into());
        assert_eq!(found.change.setting, LaunchSourceChoice::Mock.into());
        let default = change(AgentId::CODEX, LaunchSourceChoice::Default);
        assert_eq!(
            audit.record(&default.evidence(
                LaunchSourcePhase::Requested,
                LaunchSourceChoice::Mock.into(),
                None,
                0
            )),
            Err(LaunchSourceAuditFailed)
        );
    }

    #[test]
    fn durable_records_name_the_caller_and_a_retry_keeps_the_first() {
        struct Fixed;
        impl Clock for Fixed {
            fn unix_milliseconds(&self) -> u64 {
                7
            }
        }
        let directory = private();
        let audit =
            DurableLaunchSourceAudit::new(directory.path(), Arc::new(Fixed)).expect("audit");
        let asked = change(AgentId::CODEX, LaunchSourceChoice::Mock);
        let evidence = asked.evidence(
            LaunchSourcePhase::Requested,
            LaunchSourceChoice::Default.into(),
            None,
            0,
        );
        audit.record(&evidence).expect("first");
        audit.record(&evidence).expect("retry");
        let records: Vec<_> =
            std::fs::read_dir(directory.path().join("audit").join("launch-sources"))
                .expect("records")
                .map(|entry| std::fs::read_to_string(entry.expect("entry").path()).expect("read"))
                .collect();
        assert_eq!(records.len(), 1);
        let record: Value = serde_json::from_str(&records[0]).expect("json");
        assert_eq!(record["initiator"]["principalId"], "person");
        assert_eq!(record["transition"]["before"], "default");
        assert_eq!(record["transition"]["requested"], "mock");
        assert_eq!(record["correlationId"], "request-1");
    }

    struct Stopped;
    impl Clock for Stopped {
        fn unix_milliseconds(&self) -> u64 {
            1_766_466_000_000
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_a_launch_source_or_a_pin_is_told_without_its_path() {
        let directory = private();
        let audit =
            DurableLaunchSourceAudit::new(directory.path(), Arc::new(Stopped)).expect("audit");
        let source = change(AgentId::CODEX, LaunchSourceChoice::Mock);
        let pin = LaunchSourceChange {
            setting: LaunchSourceSetting::Pin(ExecutablePin::new(Path::new("/home/me/codex"))),
            request_id: "request-2".into(),
            ..source.clone()
        };
        let evidence = |change: &LaunchSourceChange, phase| {
            change.evidence(phase, LaunchSourceChoice::Default.into(), None, 0)
        };
        let told = nessa_telemetry::testing::told_in(async {
            for change in [&source, &pin] {
                for phase in [LaunchSourcePhase::Requested, LaunchSourcePhase::Outcome] {
                    audit.record(&evidence(change, phase)).expect("kept");
                }
            }
        })
        .await;
        assert_eq!(
            told,
            [
                "agent.launch_source_change_requested",
                "agent.launch_source_set",
                "agent.program_pin_change_requested",
                "agent.program_pin_set"
            ]
        );
        assert_eq!(
            fact(&evidence(&pin, LaunchSourcePhase::Outcome)),
            Fact::new("agent.program_pin_set")
                .id("agent", "codex")
                .word("to", "pinned")
        );
        for (phase, name) in [
            (
                LaunchSourceRestartPhase::Requested,
                "agent.restart_requested",
            ),
            (LaunchSourceRestartPhase::Exec, "agent.restarting"),
            (LaunchSourceRestartPhase::ExecFailed, "agent.restart_failed"),
            (
                LaunchSourceRestartPhase::Cancelled,
                "agent.restart_cancelled",
            ),
        ] {
            assert_eq!(restart_fact(phase).name(), name);
        }
    }

    #[test]
    fn a_restart_record_names_the_caller_and_the_owed_agents_once_per_phase() {
        use crate::agents::application::StartedSource;
        struct Fixed;
        impl Clock for Fixed {
            fn unix_milliseconds(&self) -> u64 {
                7
            }
        }
        let directory = private();
        let audit =
            DurableLaunchSourceAudit::new(directory.path(), Arc::new(Fixed)).expect("audit");
        let restart = LaunchSourceRestart {
            request_id: "restart-1".to_owned(),
            organization_id: "org".to_owned(),
            principal_id: "person".to_owned(),
            surface_id: "window".to_owned(),
            caller_kind: "person".to_owned(),
            owed: vec![(
                AgentId::CODEX,
                StartedSource::Default,
                LaunchSourceChoice::Mock,
            )],
        };
        audit
            .record_restart(&restart, LaunchSourceRestartPhase::Requested)
            .expect("requested");
        audit
            .record_restart(&restart, LaunchSourceRestartPhase::Requested)
            .expect("retry");
        audit
            .record_restart(&restart, LaunchSourceRestartPhase::Cancelled)
            .expect("cancelled");
        let mut records: Vec<Value> =
            std::fs::read_dir(directory.path().join("audit").join("launch-sources"))
                .expect("records")
                .map(|entry| {
                    serde_json::from_str(
                        &std::fs::read_to_string(entry.expect("entry").path()).expect("read"),
                    )
                    .expect("json")
                })
                .collect();
        records.sort_by_key(|record| record["transition"]["phase"].to_string());
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["transition"]["phase"], "cancelled");
        assert_eq!(records[1]["transition"]["phase"], "requested");
        for record in &records {
            assert_eq!(record["kind"], "launch_source_restart");
            assert_eq!(record["initiator"]["principalId"], "person");
            assert_eq!(record["initiator"]["surfaceId"], "window");
            assert_eq!(record["correlationId"], "restart-1");
            assert_eq!(
                record["target"]["owed"],
                json!([{ "agent": "codex", "started": "default", "stored": "mock" }])
            );
        }
        let other = LaunchSourceRestart {
            owed: Vec::new(),
            ..restart
        };
        assert_eq!(
            audit.record_restart(&other, LaunchSourceRestartPhase::Requested),
            Err(LaunchSourceAuditFailed)
        );
    }

    #[test]
    fn an_unreadable_or_foreign_file_runs_every_agent_on_its_own_program() {
        for document in [
            &b"not json"[..],
            b"[]",
            br#"{"claude":true}"#,
            br#"{"claude":"installed"}"#,
        ] {
            assert_eq!(parse(document), Stored::default());
        }
        assert_eq!(
            parse(br#"{"claude":"mock","nobody":"mock","revision":3}"#)
                .selection
                .get(AgentId::CLAUDE),
            LaunchSourceChoice::Mock
        );
    }

    fn pin_change(path: Option<&str>, request_id: &str) -> LaunchSourceChange {
        LaunchSourceChange {
            request_id: request_id.into(),
            setting: LaunchSourceSetting::Pin(
                path.map(|path| ExecutablePin::new(Path::new(path)).expect("pin")),
            ),
            asked: path.map(str::to_owned),
            ..change(AgentId::CLAUDE, LaunchSourceChoice::Default)
        }
    }

    #[test]
    fn spec_runupd_003_a_pin_is_recorded_stored_and_read_back_beside_the_mock_choice() {
        let directory = private();
        let path = directory.path().join("agents");
        let audit = recorded();
        let preferences =
            LaunchSourcePreferences::open(path.clone(), &[AgentId::CLAUDE], audit.clone())
                .expect("open");
        let mut changes = preferences.changes();
        changes.mark_unchanged();
        let long = format!("/{}", "p".repeat(4095));
        assert_eq!(preferences.set(pin_change(Some(&long), "pin-1")), Ok(true));
        assert!(changes.has_changed().expect("sender alive"));
        let pin = ExecutablePin::new(Path::new(&long)).unwrap();
        let records = audit.records.lock().unwrap().clone();
        assert_eq!(
            records
                .iter()
                .map(|record| (record.phase, record.before.clone(), record.after.clone()))
                .collect::<Vec<_>>(),
            vec![
                (
                    LaunchSourcePhase::Requested,
                    LaunchSourceSetting::Pin(None),
                    None
                ),
                (
                    LaunchSourcePhase::Outcome,
                    LaunchSourceSetting::Pin(None),
                    Some(LaunchSourceSetting::Pin(Some(pin.clone())))
                ),
            ]
        );
        let reopened =
            LaunchSourcePreferences::open(path.clone(), &[], recorded()).expect("reopen");
        assert_eq!(reopened.selection().pin(AgentId::CLAUDE), Some(&pin));
        assert_eq!(
            RuntimePins::pin(reopened.as_ref(), AgentId::CLAUDE),
            Some(pin.path().to_owned())
        );
        assert_eq!(RuntimePins::pin(reopened.as_ref(), AgentId::CODEX), None);
        assert_eq!(
            reopened.selection().get(AgentId::CLAUDE),
            LaunchSourceChoice::Mock
        );
        assert_eq!(preferences.set(pin_change(None, "pin-2")), Ok(true));
        let cleared = LaunchSourcePreferences::open(path, &[], recorded()).expect("reopen");
        assert_eq!(cleared.selection().pin(AgentId::CLAUDE), None);
        assert_eq!(
            cleared.selection().get(AgentId::CLAUDE),
            LaunchSourceChoice::Mock
        );
    }

    #[test]
    fn spec_runupd_003_request_reused() {
        let directory = private();
        let preferences =
            LaunchSourcePreferences::open(directory.path().join("agents"), &[], recorded())
                .expect("open");
        assert_eq!(
            preferences.set(pin_change(Some("/opt/a"), "pin-1")),
            Ok(true)
        );
        assert_eq!(
            preferences.set(pin_change(Some("/opt/a"), "pin-1")),
            Ok(false)
        );
        assert_eq!(
            preferences.set(pin_change(Some("/opt/b"), "pin-1")),
            Err(LaunchSourceError::RequestReused)
        );
        assert_eq!(
            preferences.set(LaunchSourceChange {
                request_id: "pin-1".into(),
                ..change(AgentId::CLAUDE, LaunchSourceChoice::Mock)
            }),
            Err(LaunchSourceError::RequestReused)
        );
        assert_eq!(
            preferences
                .selection()
                .pin(AgentId::CLAUDE)
                .map(ExecutablePin::as_str),
            Some("/opt/a")
        );
    }

    #[test]
    fn spec_runupd_003_durable_pin_records_read_back_as_the_pin_asked_for() {
        struct Fixed;
        impl Clock for Fixed {
            fn unix_milliseconds(&self) -> u64 {
                7
            }
        }
        let directory = private();
        let audit =
            DurableLaunchSourceAudit::new(directory.path(), Arc::new(Fixed)).expect("audit");
        let long = format!("/{}", "p".repeat(4095));
        let before = LaunchSourceSetting::Pin(Some(
            ExecutablePin::new(Path::new(&format!("/{}", "q".repeat(4095)))).unwrap(),
        ));
        for asked in [pin_change(Some(&long), "pin-1"), pin_change(None, "pin-2")] {
            audit
                .record(&asked.evidence(LaunchSourcePhase::Requested, before.clone(), None, 4))
                .expect("requested");
            let found = audit.requested(&asked).expect("read").expect("stored");
            assert_eq!(found.change.setting, asked.setting);
            assert_eq!(found.before, before);
            assert_eq!(found.revision, 4);
        }
        let record: Value = serde_json::from_str(
            &std::fs::read_to_string(
                std::fs::read_dir(directory.path().join("audit").join("launch-sources"))
                    .expect("records")
                    .map(|entry| entry.expect("entry").path())
                    .find(|path| {
                        std::fs::read_to_string(path)
                            .expect("read")
                            .contains("\"requested\":null")
                    })
                    .expect("cleared record"),
            )
            .expect("read"),
        )
        .expect("json");
        assert_eq!(record["kind"], "executable_pin");
        assert_eq!(record["transition"]["requested"], Value::Null);
    }

    #[test]
    fn a_stored_pin_that_is_not_an_absolute_path_is_dropped() {
        let stored = parse(
            br#"{"pins":{"claude":"/opt/claude","codex":"relative","nobody":"/x","kiro":7},"revision":2}"#,
        );
        assert_eq!(
            stored
                .selection
                .pin(AgentId::CLAUDE)
                .map(ExecutablePin::as_str),
            Some("/opt/claude")
        );
        assert_eq!(
            stored
                .selection
                .pin(AgentId::parse("nobody").unwrap())
                .map(ExecutablePin::as_str),
            Some("/x")
        );
        assert_eq!(stored.selection.pins().count(), 2);
    }

    #[test]
    fn an_agent_with_no_mock_is_refused() {
        let directory = private();
        let preferences =
            LaunchSourcePreferences::open(directory.path().join("agents"), &[], recorded())
                .expect("open");
        let without_mock = nessa_types::agents::AgentRegistry::compiled()
            .listed()
            .find(|agent| agent.descriptor().mock_command.is_none())
            .map(|agent| agent.id());
        if let Some(agent) = without_mock {
            assert_eq!(
                preferences.set(change(agent, LaunchSourceChoice::Mock)),
                Err(LaunchSourceError::NotOffered)
            );
        }
    }
}
