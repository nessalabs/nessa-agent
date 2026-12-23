//! What happened to each Cloud Box, one line an event
//! (`<namespace>/cloud-boxes-audit/events.jsonl`), synced as it is written.
use crate::workspaces::{
    application::{CloudBoxAudit, CloudBoxAuditEvent, RecoveryAudit, RecoveryEvent},
    domain::{CloudBoxError, CloudBoxId, CloudBoxState, Failure},
};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use nessa_timer::clock;
use serde::Serialize;
use std::{
    ffi::OsStr,
    io::{Seek, SeekFrom, Write},
    path::PathBuf,
    sync::Mutex,
    time::UNIX_EPOCH,
};

pub struct FileCloudBoxAudit {
    root: PathBuf,
    write_lock: Mutex<()>,
}

impl FileCloudBoxAudit {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            write_lock: Mutex::new(()),
        }
    }

    fn append(&self, line: &impl Serialize) -> Result<(), String> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| "audit lock poisoned".to_owned())?;
        create_directory(&self.root).map_err(|error| error.to_string())?;
        let dir = PrivateDirectory::open_root(&self.root).map_err(|error| error.to_string())?;
        let mut encoded = serde_json::to_vec(line).map_err(|error| error.to_string())?;
        encoded.push(b'\n');
        let mut file = dir
            .open_file(OsStr::new("events.jsonl"), OpenMode::OpenOrCreate)
            .map_err(|error| error.to_string())?;
        file.seek(SeekFrom::End(0))
            .map_err(|error| error.to_string())?;
        file.write_all(&encoded)
            .map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())
    }
}

#[derive(Serialize)]
struct StoredEvent<'a> {
    at_ms: u64,
    box_id: Option<&'a str>,
    cloud: &'a str,
    key: Option<&'a str>,
    machine: Option<&'a str>,
    before: Option<&'a str>,
    after: Option<&'a str>,
    action: &'a str,
    cause: &'a str,
    failure: Option<&'a str>,
    initiator: &'a str,
}

fn now_ms() -> u64 {
    clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

impl CloudBoxAudit for FileCloudBoxAudit {
    fn record(&self, event: &CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
        self.append(&StoredEvent {
            at_ms: now_ms(),
            box_id: event.box_id.as_ref().map(CloudBoxId::as_str),
            cloud: event.cloud.as_str(),
            key: event.key.as_deref(),
            machine: event.machine.as_deref(),
            before: event.before.map(CloudBoxState::as_str),
            after: event.after.map(CloudBoxState::as_str),
            action: event.action,
            cause: &event.cause,
            failure: event.failure,
            initiator: &event.initiator,
        })
        .map_err(CloudBoxError::RecordUnavailable)
    }
}

/// A change of the cloud new boxes go to, as kept beside the boxes' own
/// events.
#[derive(Serialize)]
struct StoredChoiceLine<'a> {
    at_ms: u64,
    action: &'static str,
    before: &'a str,
    after: &'a str,
    cause: &'a str,
    initiator: &'a str,
}

impl RecoveryAudit for FileCloudBoxAudit {
    fn record(&self, event: &RecoveryEvent) -> Result<(), Failure> {
        let RecoveryEvent::CloudChosen {
            before,
            after,
            cause,
            by,
        } = event;
        self.append(&StoredChoiceLine {
            at_ms: now_ms(),
            action: "cloud_chosen",
            before: before.as_str(),
            after: after.as_str(),
            cause: cause.as_str(),
            initiator: by,
        })
        .map_err(|_| Failure::Storage)
    }
}
