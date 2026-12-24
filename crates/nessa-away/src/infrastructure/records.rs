use crate::{
    application::{AwayList, AwayRecords},
    domain::{AwayError, AwayMachine, AwayRecord, FarSession},
};
use nessa_away_core::{Away, Machine, Site, Work};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs,
    io::{ErrorKind, Read, Write},
    path::PathBuf,
};

const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredWork {
    Home,
    Going,
    There,
    Returning,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredMachine {
    NotHeld,
    Held,
    Theirs,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredSite {
    Making,
    Ready,
    Leaving,
    Gone,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredFar {
    conversation: String,
    open: bool,
    model: String,
    mode: String,
    key: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    thread: String,
    project: PathBuf,
    within: PathBuf,
    branch: String,
    folder: PathBuf,
    made_by: String,
    made_at_ms: u64,
    used_at_ms: u64,
    files: StoredWork,
    machine: StoredMachine,
    trips: u32,
    machine_id: String,
    machine_made: bool,
    far: Option<StoredFar>,
    running: Option<String>,
    spoken_in: Option<String>,
    trouble: Option<String>,
    failures: u32,
    far_folder: u32,
    arrived: u32,
    notices: Vec<String>,
    waits_until_ms: u64,
    site: StoredSite,
}

impl From<&AwayRecord> for Stored {
    fn from(record: &AwayRecord) -> Self {
        Self {
            thread: record.thread.clone(),
            project: record.project.clone(),
            within: record.within.clone(),
            branch: record.branch.clone(),
            folder: record.folder.clone(),
            made_by: record.made_by.clone(),
            made_at_ms: record.made_at_ms,
            used_at_ms: record.used_at_ms,
            files: match record.away.work() {
                Work::Home => StoredWork::Home,
                Work::Going => StoredWork::Going,
                Work::There => StoredWork::There,
                Work::Returning => StoredWork::Returning,
            },
            machine: match record.away.machine() {
                Machine::NotHeld => StoredMachine::NotHeld,
                Machine::Held => StoredMachine::Held,
                Machine::Theirs => StoredMachine::Theirs,
            },
            trips: record.away.trips(),
            machine_id: record.machine.id.clone(),
            machine_made: record.machine.made,
            far: record.far.as_ref().map(|far| StoredFar {
                conversation: far.conversation.clone(),
                open: far.open,
                model: far.model.clone(),
                mode: far.mode.clone(),
                key: far.key.clone(),
            }),
            running: record.running.clone(),
            spoken_in: record.spoken_in.clone(),
            trouble: record.trouble.clone(),
            failures: record.failures,
            far_folder: record.far_folder,
            arrived: record.arrived,
            notices: record.notices.clone(),
            waits_until_ms: record.waits_until_ms,
            site: match record.site {
                Site::Making => StoredSite::Making,
                Site::Ready => StoredSite::Ready,
                Site::Leaving => StoredSite::Leaving,
                Site::Gone => StoredSite::Gone,
            },
        }
    }
}

impl TryFrom<Stored> for AwayRecord {
    type Error = AwayError;

    fn try_from(stored: Stored) -> Result<Self, AwayError> {
        let work = match stored.files {
            StoredWork::Home => Work::Home,
            StoredWork::Going => Work::Going,
            StoredWork::There => Work::There,
            StoredWork::Returning => Work::Returning,
        };
        let machine = match stored.machine {
            StoredMachine::NotHeld => Machine::NotHeld,
            StoredMachine::Held => Machine::Held,
            StoredMachine::Theirs => Machine::Theirs,
        };
        Ok(Self {
            thread: stored.thread,
            project: stored.project,
            within: stored.within,
            branch: stored.branch,
            folder: stored.folder,
            made_by: stored.made_by,
            made_at_ms: stored.made_at_ms,
            used_at_ms: stored.used_at_ms,
            away: Away::restored(work, machine, stored.trips)
                .ok_or_else(|| record("its files are on no machine"))?,
            machine: AwayMachine {
                id: stored.machine_id,
                made: stored.machine_made,
            },
            far: stored.far.map(|far| FarSession {
                conversation: far.conversation,
                open: far.open,
                model: far.model,
                mode: far.mode,
                key: far.key,
            }),
            running: stored.running,
            spoken_in: stored.spoken_in,
            trouble: stored.trouble,
            failures: stored.failures,
            far_folder: stored.far_folder,
            arrived: stored.arrived,
            notices: stored.notices,
            waits_until_ms: stored.waits_until_ms,
            site: match stored.site {
                StoredSite::Making => Site::Making,
                StoredSite::Ready => Site::Ready,
                StoredSite::Leaving => Site::Leaving,
                StoredSite::Gone => Site::Gone,
            },
        })
    }
}

fn record(error: impl ToString) -> AwayError {
    AwayError::Record(error.to_string())
}

fn file_name(thread: &str) -> Result<String, AwayError> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    if thread.is_empty() || thread.len() > 128 || !thread.bytes().all(plain) {
        return Err(record("a thread's id can't name a file"));
    }
    Ok(format!("{thread}.json"))
}

pub struct FileAwayRecords {
    root: PathBuf,
}

impl FileAwayRecords {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn directory(&self) -> Result<Option<PrivateDirectory>, AwayError> {
        match PrivateDirectory::open_root(&self.root) {
            Ok(directory) => Ok(Some(directory)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(record(error)),
        }
    }
}

impl AwayRecords for FileAwayRecords {
    fn list(&self) -> Result<AwayList, AwayError> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(AwayList::default()),
            Err(error) => return Err(record(error)),
        };
        let mut list = AwayList::default();
        for entry in entries {
            let path = entry.map_err(record)?.path();
            if path.extension().and_then(OsStr::to_str) != Some("json") {
                continue;
            }
            let thread = path.file_stem().unwrap_or_default().to_string_lossy();
            match self.read(&thread) {
                Ok(record) => list.records.extend(record),
                Err(error) => list.unreadable.push(format!("{thread}: {error}")),
            }
        }
        list.records.sort_by_key(|record| record.made_at_ms);
        Ok(list)
    }

    fn read(&self, thread: &str) -> Result<Option<AwayRecord>, AwayError> {
        let name = file_name(thread)?;
        let Some(directory) = self.directory()? else {
            return Ok(None);
        };
        let file = match directory.open_file(OsStr::new(&name), OpenMode::ReadNonblocking) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(record(error)),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES)
            .read_to_end(&mut bytes)
            .map_err(record)?;
        let stored: Stored = serde_json::from_slice(&bytes).map_err(record)?;
        if stored.thread != thread {
            return Err(record("it names another thread"));
        }
        stored.try_into().map(Some)
    }

    fn save(&self, away: &AwayRecord) -> Result<(), AwayError> {
        let name = file_name(&away.thread)?;
        let bytes = serde_json::to_vec_pretty(&Stored::from(away)).map_err(record)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(record("it is too long to be read again"));
        }
        create_directory(&self.root).map_err(record)?;
        let directory = PrivateDirectory::open_root(&self.root).map_err(record)?;
        let next = directory.reserve_temp().map_err(record)?;
        next.as_file().write_all(&bytes).map_err(record)?;
        next.as_file().sync_all().map_err(record)?;
        next.replace(OsStr::new(&name)).map_err(record).map(|_| ())
    }

    fn remove(&self, thread: &str) -> Result<(), AwayError> {
        match fs::remove_file(self.root.join(file_name(thread)?)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(record(error)),
            _ => Ok(()),
        }
    }
}
