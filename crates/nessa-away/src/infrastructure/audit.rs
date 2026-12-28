use crate::{
    application::AwayAudit,
    domain::{AwayError, AwayEvent},
};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use serde::Serialize;
use std::{
    ffi::OsStr,
    io::{Read, Seek, SeekFrom, Write},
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
        if file.seek(SeekFrom::End(0))? > 0 {
            let mut last = [0];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last != *b"\n" {
                encoded.insert(0, b'\n');
            }
        }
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

#[cfg(test)]
mod tests {
    use super::{AwayAudit, AwayEvent, FileAwayAudit};
    use serde_json::Value;

    #[test]
    fn spec_chatmove_011_a_note_after_a_half_written_one_can_be_read() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("audit");
        let audit = FileAwayAudit::new(root.clone());
        let event = |at_ms| AwayEvent {
            at_ms,
            thread: "chat".into(),
            machine: "here".into(),
            action: "copy_held".into(),
            before: "a".into(),
            after: "b".into(),
            cause: "c".into(),
            failure: None,
            initiator: "owner".into(),
        };
        audit.record(&event(1)).unwrap();
        let file = root.join("events.jsonl");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, [&whole[..], &whole[..9]].concat()).unwrap();
        audit.record(&event(2)).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let read = text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok());
        let times: Vec<_> = read.map(|line| line["at_ms"].clone()).collect();
        assert_eq!(times, [1, 2]);
    }
}
