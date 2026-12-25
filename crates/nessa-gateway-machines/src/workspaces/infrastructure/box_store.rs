use crate::workspaces::{
    application::CloudBoxStore,
    domain::{
        AccountName, BoxMachine, Cloud, CloudBoxError, CloudBoxId, CloudBoxName, CloudBoxRecord,
        CloudBoxUrl, MadeFor, MadeFrom, Power, RefusedFor,
    },
};
use nessa_cloud_box_core::{Life, Phase, Why};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs,
    io::{ErrorKind, Read, Write},
    path::PathBuf,
};
use workspace_sdk::domain::machines::Proven;

const MAX_RECORD_BYTES: u64 = 16 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredMachine {
    id: String,
    proven: Proven,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredWhy {
    PersonAsked,
    NeverGood,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum StoredPhase {
    Asking,
    SettingUp {
        machine: StoredMachine,
    },
    Ready {
        machine: StoredMachine,
    },
    Refused {
        machine: StoredMachine,
        why: StoredRefusedFor,
    },
    Removing {
        machine: Option<StoredMachine>,
        why: StoredWhy,
    },
    Failed,
    Removed,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredPower {
    MayRun,
    Stopping,
    Rests,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredRefusedFor {
    Gone,
    AnotherMachine,
    NotAsAgreed,
    LostItsLabel,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredBox {
    box_id: String,
    name: String,
    cloud: String,
    account: String,
    template: String,
    environment: String,
    #[serde(default)]
    for_a_thread: bool,
    attempt: u32,
    life: StoredPhase,
    url: Option<String>,
    power: StoredPower,
    created_at_ms: u64,
    updated_at_ms: u64,
}

fn stored_machine(machine: &BoxMachine) -> StoredMachine {
    StoredMachine {
        id: machine.id.clone(),
        proven: machine.proven.clone(),
    }
}

fn box_machine(machine: StoredMachine) -> BoxMachine {
    BoxMachine {
        id: machine.id,
        proven: machine.proven,
    }
}

impl From<&CloudBoxRecord> for StoredBox {
    fn from(record: &CloudBoxRecord) -> Self {
        let life = match record.life.phase() {
            Phase::Asking => StoredPhase::Asking,
            Phase::SettingUp(machine) => StoredPhase::SettingUp {
                machine: stored_machine(machine),
            },
            Phase::Ready(machine) => StoredPhase::Ready {
                machine: stored_machine(machine),
            },
            Phase::Refused(machine, why) => StoredPhase::Refused {
                machine: stored_machine(machine),
                why: match why {
                    RefusedFor::Gone => StoredRefusedFor::Gone,
                    RefusedFor::AnotherMachine => StoredRefusedFor::AnotherMachine,
                    RefusedFor::NotAsAgreed => StoredRefusedFor::NotAsAgreed,
                    RefusedFor::LostItsLabel => StoredRefusedFor::LostItsLabel,
                },
            },
            Phase::Removing { machine, why } => StoredPhase::Removing {
                machine: machine.as_ref().map(stored_machine),
                why: match why {
                    Why::PersonAsked => StoredWhy::PersonAsked,
                    Why::NeverGood => StoredWhy::NeverGood,
                },
            },
            Phase::Failed => StoredPhase::Failed,
            Phase::Removed => StoredPhase::Removed,
        };
        Self {
            box_id: record.box_id.as_str().to_owned(),
            name: record.name.as_str().to_owned(),
            cloud: record.cloud.as_str().to_owned(),
            account: record.account.as_str().to_owned(),
            template: record.made_from.template.clone(),
            environment: record.made_from.environment.clone(),
            for_a_thread: record.made_for == MadeFor::Thread,
            attempt: record.life.attempt(),
            life,
            url: record.url.as_ref().map(|url| url.as_str().to_owned()),
            power: match record.power {
                Power::MayRun => StoredPower::MayRun,
                Power::Stopping => StoredPower::Stopping,
                Power::Rests => StoredPower::Rests,
            },
            created_at_ms: record.created_at_ms,
            updated_at_ms: record.updated_at_ms,
        }
    }
}

impl TryFrom<StoredBox> for CloudBoxRecord {
    type Error = CloudBoxError;
    fn try_from(stored: StoredBox) -> Result<Self, Self::Error> {
        let phase = match stored.life {
            StoredPhase::Asking => Phase::Asking,
            StoredPhase::SettingUp { machine } => Phase::SettingUp(box_machine(machine)),
            StoredPhase::Ready { machine } => Phase::Ready(box_machine(machine)),
            StoredPhase::Refused { machine, why } => Phase::Refused(
                box_machine(machine),
                match why {
                    StoredRefusedFor::Gone => RefusedFor::Gone,
                    StoredRefusedFor::AnotherMachine => RefusedFor::AnotherMachine,
                    StoredRefusedFor::NotAsAgreed => RefusedFor::NotAsAgreed,
                    StoredRefusedFor::LostItsLabel => RefusedFor::LostItsLabel,
                },
            ),
            StoredPhase::Removing { machine, why } => Phase::Removing {
                machine: machine.map(box_machine),
                why: match why {
                    StoredWhy::PersonAsked => Why::PersonAsked,
                    StoredWhy::NeverGood => Why::NeverGood,
                },
            },
            StoredPhase::Failed => Phase::Failed,
            StoredPhase::Removed => Phase::Removed,
        };
        Ok(Self {
            box_id: CloudBoxId::parse(stored.box_id)?,
            name: CloudBoxName::new(stored.name)?,
            cloud: Cloud::parse(&stored.cloud)
                .ok_or_else(|| unavailable(format!("unknown cloud `{}`", stored.cloud)))?,
            account: AccountName::parse(stored.account)
                .ok_or_else(|| unavailable("a box's account has no name"))?,
            made_from: MadeFrom {
                template: stored.template,
                environment: stored.environment,
            },
            made_for: if stored.for_a_thread {
                MadeFor::Thread
            } else {
                MadeFor::Person
            },
            life: Life::restored(stored.attempt, phase)
                .ok_or_else(|| unavailable("a box's record names no attempt"))?,
            url: stored.url.map(CloudBoxUrl::new).transpose()?,
            power: match stored.power {
                StoredPower::MayRun => Power::MayRun,
                StoredPower::Stopping => Power::Stopping,
                StoredPower::Rests => Power::Rests,
            },
            created_at_ms: stored.created_at_ms,
            updated_at_ms: stored.updated_at_ms,
        })
    }
}

fn unavailable(detail: impl ToString) -> CloudBoxError {
    CloudBoxError::RecordUnavailable(detail.to_string())
}

pub struct FileCloudBoxStore {
    root: PathBuf,
}

impl FileCloudBoxStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn directory(&self) -> Result<Option<PrivateDirectory>, CloudBoxError> {
        match PrivateDirectory::open_root(&self.root) {
            Ok(directory) => Ok(Some(directory)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }
}

fn file_name(box_id: &CloudBoxId) -> String {
    format!("{box_id}.json")
}

fn read_one(
    directory: &PrivateDirectory,
    box_id: &CloudBoxId,
) -> Result<Option<CloudBoxRecord>, CloudBoxError> {
    let name = file_name(box_id);
    let file = match directory.open_file(OsStr::new(&name), OpenMode::ReadNonblocking) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unavailable(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unavailable)?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(unavailable("a box's record is too large"));
    }
    let stored: StoredBox = serde_json::from_slice(&bytes).map_err(unavailable)?;
    let record = CloudBoxRecord::try_from(stored)?;
    if &record.box_id != box_id {
        return Err(unavailable("a box's record names another box"));
    }
    Ok(Some(record))
}

impl CloudBoxStore for FileCloudBoxStore {
    fn list(&self) -> Result<Vec<CloudBoxRecord>, CloudBoxError> {
        let Some(directory) = self.directory()? else {
            return Ok(Vec::new());
        };
        let mut records = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(unavailable)? {
            let path = entry.map_err(unavailable)?.path();
            if path.extension().and_then(OsStr::to_str) != Some("json") {
                continue;
            }
            let box_id = path
                .file_stem()
                .and_then(OsStr::to_str)
                .and_then(|stem| CloudBoxId::parse(stem).ok())
                .ok_or_else(|| unavailable("a box's file is not named by its id"))?;
            records.extend(read_one(&directory, &box_id)?);
        }
        Ok(records)
    }

    fn read(&self, box_id: &CloudBoxId) -> Result<Option<CloudBoxRecord>, CloudBoxError> {
        match self.directory()? {
            Some(directory) => read_one(&directory, box_id),
            None => Ok(None),
        }
    }

    fn save(&self, record: &CloudBoxRecord) -> Result<(), CloudBoxError> {
        let bytes = serde_json::to_vec_pretty(&StoredBox::from(record)).map_err(unavailable)?;
        create_directory(&self.root).map_err(unavailable)?;
        let directory = PrivateDirectory::open_root(&self.root).map_err(unavailable)?;
        let next = directory.reserve_temp().map_err(unavailable)?;
        next.as_file().write_all(&bytes).map_err(unavailable)?;
        next.as_file().sync_all().map_err(unavailable)?;
        next.replace(OsStr::new(&file_name(&record.box_id)))
            .map_err(unavailable)
            .map(|_| ())
    }
}
