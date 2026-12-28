use crate::domain::AwayError;
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    ffi::OsStr,
    fs,
    io::{ErrorKind, Read, Write},
    path::PathBuf,
};

const MAX_BYTES: u64 = 256 * 1024;

pub(super) fn record(error: impl ToString) -> AwayError {
    AwayError::Record(error.to_string())
}

fn file_name(id: &str) -> Result<String, AwayError> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    if id.is_empty() || id.len() > 128 || !id.bytes().all(plain) {
        return Err(record("a thread's id can't name a file"));
    }
    Ok(format!("{id}.json"))
}

pub(super) struct SavedFiles {
    root: PathBuf,
}

impl SavedFiles {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn all<T>(
        &self,
        read: impl Fn(&str) -> Result<Option<T>, AwayError>,
    ) -> Result<(Vec<T>, Vec<String>), AwayError> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Default::default()),
            Err(error) => return Err(record(error)),
        };
        let (mut readable, mut unreadable) = (Vec::new(), Vec::new());
        for entry in entries {
            let path = entry.map_err(record)?.path();
            if path.extension().and_then(OsStr::to_str) != Some("json") {
                continue;
            }
            let id = path.file_stem().unwrap_or_default().to_string_lossy();
            match read(&id) {
                Ok(one) => readable.extend(one),
                Err(error) => unreadable.push(format!("{id}: {error}")),
            }
        }
        Ok((readable, unreadable))
    }

    pub fn read<T: DeserializeOwned>(&self, id: &str) -> Result<Option<T>, AwayError> {
        let name = file_name(id)?;
        let directory = match PrivateDirectory::open_root(&self.root) {
            Ok(directory) => directory,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(record(error)),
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
        serde_json::from_slice(&bytes).map(Some).map_err(record)
    }

    pub fn save<T: Serialize>(&self, id: &str, one: &T) -> Result<(), AwayError> {
        let name = file_name(id)?;
        let bytes = serde_json::to_vec_pretty(one).map_err(record)?;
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

    pub fn remove(&self, id: &str) -> Result<(), AwayError> {
        match fs::remove_file(self.root.join(file_name(id)?)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(record(error)),
            _ => Ok(()),
        }
    }
}
