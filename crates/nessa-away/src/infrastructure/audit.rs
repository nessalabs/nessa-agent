use crate::{
    application::AwayAudit,
    domain::{AwayError, AwayEvent},
};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use serde::Serialize;
use std::{
    ffi::OsStr,
    io::{Seek, SeekFrom, Write},
    path::PathBuf,
    sync::Mutex,
};

pub struct FileAwayAudit {
    root: PathBuf,
    writing: Mutex<()>,
}

#[derive(Serialize)]
struct Line<'a> {
    at_ms: u64,
    thread: &'a str,
    machine: &'a str,
    action: &'a str,
    before: &'a str,
    after: &'a str,
    cause: &'a str,
    failure: Option<&'a str>,
    initiator: &'a str,
}

impl FileAwayAudit {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            writing: Mutex::new(()),
        }
    }

    fn append(&self, line: &Line<'_>) -> std::io::Result<()> {
        let _writing = self
            .writing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        create_directory(&self.root)?;
        let mut encoded = serde_json::to_vec(line)?;
        encoded.push(b'\n');
        let mut file = PrivateDirectory::open_root(&self.root)?
            .open_file(OsStr::new("events.jsonl"), OpenMode::OpenOrCreate)?;
        file.seek(SeekFrom::End(0))?;
        file.write_all(&encoded)?;
        file.sync_all()
    }
}

impl AwayAudit for FileAwayAudit {
    fn record(&self, event: &AwayEvent) -> Result<(), AwayError> {
        self.append(&Line {
            at_ms: event.at_ms,
            thread: &event.thread,
            machine: &event.machine,
            action: &event.action,
            before: &event.before,
            after: &event.after,
            cause: &event.cause,
            failure: event.failure.as_deref(),
            initiator: &event.initiator,
        })
        .map_err(|error| AwayError::Unrecorded(error.to_string()))
    }
}
