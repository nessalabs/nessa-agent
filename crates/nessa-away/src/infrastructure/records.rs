use super::saved_files::{record, SavedFiles};
use crate::{
    application::{AwayList, AwayRecords},
    domain::{AwayError, AwayMachine, AwayRecord, FarSession},
};
use nessa_away_core::{Away, Machine, Site, Work};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredWork {
    Home,
    Going,
    There,
    Returning,
}

impl From<Work> for StoredWork {
    fn from(work: Work) -> Self {
        match work {
            Work::Home => Self::Home,
            Work::Going => Self::Going,
            Work::There => Self::There,
            Work::Returning => Self::Returning,
        }
    }
}

impl From<StoredWork> for Work {
    fn from(stored: StoredWork) -> Self {
        match stored {
            StoredWork::Home => Self::Home,
            StoredWork::Going => Self::Going,
            StoredWork::There => Self::There,
            StoredWork::Returning => Self::Returning,
        }
    }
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
            files: record.away.work().into(),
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
            away: Away::restored(stored.files.into(), machine, stored.trips)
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

pub struct FileAwayRecords {
    files: SavedFiles,
}

impl FileAwayRecords {
    pub fn new(root: PathBuf) -> Self {
        Self {
            files: SavedFiles::new(root),
        }
    }
}

impl AwayRecords for FileAwayRecords {
    fn list(&self) -> Result<AwayList, AwayError> {
        let (mut records, unreadable) = self.files.all(|thread| self.read(thread))?;
        records.sort_by_key(|record| record.made_at_ms);
        Ok(AwayList {
            records,
            unreadable,
        })
    }

    fn read(&self, thread: &str) -> Result<Option<AwayRecord>, AwayError> {
        let Some(stored) = self.files.read::<Stored>(thread)? else {
            return Ok(None);
        };
        if stored.thread != thread {
            return Err(record("it names another thread"));
        }
        stored.try_into().map(Some)
    }

    fn save(&self, away: &AwayRecord) -> Result<(), AwayError> {
        self.files.save(&away.thread, &Stored::from(away))
    }

    fn remove(&self, thread: &str) -> Result<(), AwayError> {
        self.files.remove(thread)
    }
}
