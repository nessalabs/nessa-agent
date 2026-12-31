use super::saved_files::SavedFiles;
use crate::{
    application::{AwayAudit, SetupFiles, SetupRecords, Setups},
    domain::{AwayError, Setup, SetupAnswer, SetupCause, SetupFailure, SetupStands},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::ErrorKind,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredAnswer {
    folder: PathBuf,
    commands: Vec<String>,
    others: Vec<Vec<String>>,
    is_on: bool,
    is_own: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredSetup {
    chat: String,
    folder: PathBuf,
    commands: Vec<String>,
    stands: StoredStands,
    is_noted: bool,
    is_closed: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum StoredStands {
    Running {
        at: usize,
    },
    Done,
    Failed {
        at: usize,
        cause: StoredCause,
        said: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredCause {
    ToolMissing,
    LockFileOld,
    NoNetwork,
    DiskFull,
    TookTooLong,
    NessaStopped,
    Unknown,
}

impl From<SetupCause> for StoredCause {
    fn from(cause: SetupCause) -> Self {
        match cause {
            SetupCause::ToolMissing => Self::ToolMissing,
            SetupCause::LockFileOld => Self::LockFileOld,
            SetupCause::NoNetwork => Self::NoNetwork,
            SetupCause::DiskFull => Self::DiskFull,
            SetupCause::TookTooLong => Self::TookTooLong,
            SetupCause::NessaStopped => Self::NessaStopped,
            SetupCause::Unknown => Self::Unknown,
        }
    }
}

impl From<StoredCause> for SetupCause {
    fn from(cause: StoredCause) -> Self {
        match cause {
            StoredCause::ToolMissing => Self::ToolMissing,
            StoredCause::LockFileOld => Self::LockFileOld,
            StoredCause::NoNetwork => Self::NoNetwork,
            StoredCause::DiskFull => Self::DiskFull,
            StoredCause::TookTooLong => Self::TookTooLong,
            StoredCause::NessaStopped => Self::NessaStopped,
            StoredCause::Unknown => Self::Unknown,
        }
    }
}

impl From<Setup> for StoredSetup {
    fn from(setup: Setup) -> Self {
        let Setup {
            chat,
            folder,
            commands,
            stands,
            is_noted,
            is_closed,
        } = setup;
        let stands = match stands {
            SetupStands::Running { at } => StoredStands::Running { at },
            SetupStands::Done => StoredStands::Done,
            SetupStands::Failed(SetupFailure { at, cause, said }) => StoredStands::Failed {
                at,
                cause: cause.into(),
                said,
            },
        };
        Self {
            chat,
            folder,
            commands,
            stands,
            is_noted,
            is_closed,
        }
    }
}

impl From<StoredSetup> for Setup {
    fn from(stored: StoredSetup) -> Self {
        let StoredSetup {
            chat,
            folder,
            commands,
            stands,
            is_noted,
            is_closed,
        } = stored;
        let stands = match stands {
            StoredStands::Running { at } => SetupStands::Running { at },
            StoredStands::Done => SetupStands::Done,
            StoredStands::Failed { at, cause, said } => SetupStands::Failed(SetupFailure {
                at,
                cause: cause.into(),
                said,
            }),
        };
        Self {
            chat,
            folder,
            commands,
            stands,
            is_noted,
            is_closed,
        }
    }
}

impl From<StoredAnswer> for SetupAnswer {
    fn from(stored: StoredAnswer) -> Self {
        let StoredAnswer {
            folder,
            commands,
            others,
            is_on,
            is_own,
        } = stored;
        Self {
            folder,
            commands,
            others,
            is_on,
            is_own,
        }
    }
}

pub struct FileSetupRecords {
    chats: SavedFiles,
    answers: SavedFiles,
    marks: PathBuf,
}

pub fn setups_in(root: &Path, audit: Arc<dyn AwayAudit>) -> Setups {
    let records = FileSetupRecords::new(&root.join("setups"));
    Setups::new(Arc::new(records), Arc::new(LocalSetupFiles), audit)
}

impl FileSetupRecords {
    pub fn new(root: &Path) -> Self {
        Self {
            chats: SavedFiles::new(root.join("chats")),
            answers: SavedFiles::new(root.join("answers")),
            marks: root.join("marks"),
        }
    }

    fn answer_named(&self, name: &str) -> Result<Option<SetupAnswer>, AwayError> {
        let stored: Option<StoredAnswer> = self.answers.read(name)?;
        Ok(stored.map(Into::into))
    }
}

fn name_of(folder: &Path) -> String {
    hex::encode(Sha256::digest(folder.as_os_str().as_bytes()))
}

impl SetupRecords for FileSetupRecords {
    fn read(&self, chat: &str) -> Result<Option<Setup>, AwayError> {
        let stored: Option<StoredSetup> = self.chats.read(chat)?;
        Ok(stored.map(Into::into))
    }

    fn save(&self, setup: &Setup) -> Result<(), AwayError> {
        let stored = StoredSetup::from(setup.clone());
        self.chats.save(&setup.chat, &stored)
    }

    fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.chats.remove(chat)
    }

    fn mark(&self, chat: &str) -> PathBuf {
        self.marks.join(chat)
    }

    fn answer(&self, folder: &Path) -> Result<Option<SetupAnswer>, AwayError> {
        self.answer_named(&name_of(folder))
    }

    fn save_answer(&self, answer: &SetupAnswer) -> Result<(), AwayError> {
        let stored = StoredAnswer {
            folder: answer.folder.clone(),
            commands: answer.commands.clone(),
            others: answer.others.clone(),
            is_on: answer.is_on,
            is_own: answer.is_own,
        };
        self.answers.save(&name_of(&answer.folder), &stored)
    }

    fn answers(&self) -> Result<(Vec<SetupAnswer>, Vec<String>), AwayError> {
        self.answers.all(|name| self.answer_named(name))
    }
}

pub struct LocalSetupFiles;

impl SetupFiles for LocalSetupFiles {
    fn there<'a>(&self, folder: &Path, names: &[&'a str]) -> Result<Vec<&'a str>, AwayError> {
        let mut there = Vec::new();
        for name in names {
            match std::fs::symlink_metadata(folder.join(name)) {
                Ok(found) if found.is_file() => there.push(*name),
                Ok(_) => {}
                Err(error)
                    if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
                Err(error) => return Err(AwayError::Files(error.to_string())),
            }
        }
        Ok(there)
    }
}
