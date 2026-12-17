//! The intent record as files in the provider's data directory: one file per
//! intent, named by the intent's SHA-256, holding the record. A write is
//! flushed, renamed into place and its directory flushed before it returns.
use crate::application::ports::{IntentRecords, RecordUnavailable};
use crate::domain::intent::IntentRecord;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;

/// A record is a comment's node id and a few words; anything larger is not one.
const RECORD_LIMIT: u64 = 4096;

#[derive(Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
enum Saved {
    Sending,
    Posted { comment: String },
}

pub struct IntentFiles {
    directory: PathBuf,
}

impl IntentFiles {
    /// Records under `data/intents`, the directory made private if missing.
    pub fn new(data: PathBuf) -> std::io::Result<Self> {
        let directory = data.join("intents");
        create_directory(&directory)?;
        PrivateTempFile::clear_stale(&directory)?;
        Ok(Self { directory })
    }

    fn path(&self, intent: &str) -> PathBuf {
        let digest = Sha256::digest(intent.as_bytes());
        let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        self.directory.join(name)
    }
}

impl IntentRecords for IntentFiles {
    fn read(&self, intent: &str) -> Result<Option<IntentRecord>, RecordUnavailable> {
        let file = match open(&self.path(intent), OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(RecordUnavailable),
        };
        let mut bytes = Vec::new();
        file.take(RECORD_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| RecordUnavailable)?;
        if bytes.len() as u64 > RECORD_LIMIT {
            return Err(RecordUnavailable);
        }
        match serde_json::from_slice(&bytes).map_err(|_| RecordUnavailable)? {
            Saved::Sending => Ok(Some(IntentRecord::Sending)),
            Saved::Posted { comment } => Ok(Some(IntentRecord::Posted { comment })),
        }
    }

    fn write(&self, intent: &str, record: &IntentRecord) -> Result<(), RecordUnavailable> {
        let saved = match record {
            IntentRecord::Sending => Saved::Sending,
            IntentRecord::Posted { comment } => Saved::Posted {
                comment: comment.clone(),
            },
        };
        let bytes = serde_json::to_vec(&saved).map_err(|_| RecordUnavailable)?;
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| RecordUnavailable)?;
        file.as_file_mut()
            .write_all(&bytes)
            .map_err(|_| RecordUnavailable)?;
        file.as_file().sync_all().map_err(|_| RecordUnavailable)?;
        file.persist(&self.path(intent))
            .map_err(|_| RecordUnavailable)?;
        sync_directory(&self.directory).map_err(|_| RecordUnavailable)
    }
}
