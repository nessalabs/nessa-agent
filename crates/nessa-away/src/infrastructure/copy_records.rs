use super::saved_files::SavedFiles;
use crate::{
    application::CopyRecords,
    domain::{AwayError, OwnCopy},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    chat: String,
    project: PathBuf,
    within: PathBuf,
    from: String,
    branch: String,
    folder: PathBuf,
    made_by: String,
    made_at_ms: u64,
    is_made: bool,
}

pub struct FileCopyRecords(SavedFiles);

impl FileCopyRecords {
    pub fn new(root: PathBuf) -> Self {
        Self(SavedFiles::new(root))
    }
}

impl CopyRecords for FileCopyRecords {
    fn all(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.0.all(|chat| self.read(chat))
    }

    fn read(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        Ok(self.0.read(chat)?.map(|stored: Stored| OwnCopy {
            chat: stored.chat,
            project: stored.project,
            within: stored.within,
            from: stored.from,
            branch: stored.branch,
            folder: stored.folder,
            made_by: stored.made_by,
            made_at_ms: stored.made_at_ms,
            is_made: stored.is_made,
        }))
    }

    fn save(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        let OwnCopy {
            chat,
            project,
            within,
            from,
            branch,
            folder,
            made_by,
            made_at_ms,
            is_made,
        } = copy.clone();
        let stored = Stored {
            chat,
            project,
            within,
            from,
            branch,
            folder,
            made_by,
            made_at_ms,
            is_made,
        };
        self.0.save(&copy.chat, &stored)
    }

    fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.0.remove(chat)
    }
}
