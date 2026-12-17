use crate::application::ports::{Claim, IntentRecords, RecordUnavailable};
use crate::domain::intent::IntentRecord;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;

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
        if bytes.is_empty() {
            return Ok(Some(IntentRecord::Sending));
        }
        match serde_json::from_slice(&bytes).map_err(|_| RecordUnavailable)? {
            Saved::Sending => Ok(Some(IntentRecord::Sending)),
            Saved::Posted { comment } => Ok(Some(IntentRecord::Posted { comment })),
        }
    }

    fn claim(&self, intent: &str) -> Result<Claim, RecordUnavailable> {
        let mut file = match open(&self.path(intent), OpenMode::CreateNew) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Ok(Claim::Taken)
            }
            Err(_) => return Err(RecordUnavailable),
        };
        let bytes = serde_json::to_vec(&Saved::Sending).map_err(|_| RecordUnavailable)?;
        file.write_all(&bytes).map_err(|_| RecordUnavailable)?;
        file.sync_all().map_err(|_| RecordUnavailable)?;
        sync_directory(&self.directory).map_err(|_| RecordUnavailable)?;
        Ok(Claim::Mine)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_claim_per_intent_and_an_empty_claim_reads_as_sending() {
        let data = tempfile::tempdir().unwrap();
        let records = IntentFiles::new(data.path().to_path_buf()).unwrap();
        assert_eq!(records.read("a"), Ok(None));
        assert_eq!(records.claim("a"), Ok(Claim::Mine));
        assert_eq!(records.claim("a"), Ok(Claim::Taken));
        assert_eq!(records.read("a"), Ok(Some(IntentRecord::Sending)));
        let posted = IntentRecord::Posted {
            comment: "IC_1".into(),
        };
        records.write("a", &posted).unwrap();
        assert_eq!(records.read("a"), Ok(Some(posted)));
        drop(open(&records.path("b"), OpenMode::CreateNew).unwrap());
        assert_eq!(records.read("b"), Ok(Some(IntentRecord::Sending)));
        assert_eq!(records.claim("b"), Ok(Claim::Taken));
    }
}
