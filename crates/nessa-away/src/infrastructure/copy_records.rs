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
    is_made: bool,
}

impl From<OwnCopy> for Stored {
    fn from(copy: OwnCopy) -> Self {
        let OwnCopy {
            chat,
            project,
            within,
            from,
            branch,
            folder,
            made_by,
            is_made,
        } = copy;
        Self {
            chat,
            project,
            within,
            from,
            branch,
            folder,
            made_by,
            is_made,
        }
    }
}

impl From<Stored> for OwnCopy {
    fn from(stored: Stored) -> Self {
        Self {
            chat: stored.chat,
            project: stored.project,
            within: stored.within,
            from: stored.from,
            branch: stored.branch,
            folder: stored.folder,
            made_by: stored.made_by,
            is_made: stored.is_made,
        }
    }
}

fn read(files: &SavedFiles, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
    Ok(files.read(chat)?.map(|stored: Stored| stored.into()))
}

pub struct FileCopyRecords {
    chats: SavedFiles,
    kept: SavedFiles,
}

impl FileCopyRecords {
    pub fn new(root: PathBuf) -> Self {
        Self {
            kept: SavedFiles::new(root.join("kept")),
            chats: SavedFiles::new(root),
        }
    }
}

impl CopyRecords for FileCopyRecords {
    fn all(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.chats.all(|chat| self.read(chat))
    }

    fn read(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        read(&self.chats, chat)
    }

    fn save(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.chats.save(&copy.chat, &Stored::from(copy.clone()))
    }

    fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.chats.remove(chat)
    }

    fn keep(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.kept.save(&copy.chat, &Stored::from(copy.clone()))?;
        self.remove(&copy.chat)
    }

    fn all_kept(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.kept.all(|chat| self.read_kept(chat))
    }

    fn read_kept(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        read(&self.kept, chat)
    }

    fn remove_kept(&self, chat: &str) -> Result<(), AwayError> {
        self.kept.remove(chat)
    }
}
