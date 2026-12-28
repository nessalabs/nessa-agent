use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 64 * 1024;

pub(super) struct RecordFailed;

pub(super) struct CommandRecords {
    directory: PathBuf,
    prefix: &'static str,
}

impl CommandRecords {
    pub(super) fn new(
        namespace: &Path,
        folder: &str,
        prefix: &'static str,
    ) -> Result<Self, RecordFailed> {
        let directory = namespace.join("audit").join(folder);
        create_directory(&directory).map_err(|_| RecordFailed)?;
        Ok(Self { directory, prefix })
    }

    pub(super) fn name(&self, key: &Value) -> String {
        format!(
            "{}-{:x}",
            self.prefix,
            Sha256::digest(key.to_string().as_bytes())
        )
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.join(format!("{name}.json"))
    }

    pub(super) fn read(&self, name: &str) -> Result<Option<Value>, RecordFailed> {
        let file = match open(&self.path(name), OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(RecordFailed),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| RecordFailed)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| RecordFailed)
    }

    pub(super) fn write(&self, name: &str, record: &Value) -> Result<(), RecordFailed> {
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| RecordFailed)?;
        serde_json::to_writer(file.as_file_mut(), record).map_err(|_| RecordFailed)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| RecordFailed)?;
        file.publish(&self.path(name)).map_err(|_| RecordFailed)?;
        sync_directory(&self.directory).map_err(|_| RecordFailed)
    }
}
