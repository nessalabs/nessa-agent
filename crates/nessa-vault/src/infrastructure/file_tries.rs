use crate::{
    application::{Tries, TriesChange},
    domain::Failure,
};
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::PathBuf,
};

const MAXIMUM_BYTES: u64 = 256;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    wrong: u32,
    cleared: u64,
}

pub(super) fn changed(tries: Tries, change: TriesChange) -> Tries {
    match change {
        TriesChange::Add => Tries {
            wrong: tries.wrong.saturating_add(1),
            ..tries
        },
        TriesChange::GiveBack(added) if added.cleared == tries.cleared => Tries {
            wrong: tries.wrong.saturating_sub(1),
            ..tries
        },
        TriesChange::GiveBack(_) => tries,
        TriesChange::Clear => Tries {
            wrong: 0,
            cleared: tries.cleared.wrapping_add(1),
        },
    }
}

/// The count beside the vault file. Each change is one step under its own lock,
/// so processes that share a vault share its count.
pub(super) struct FileTries {
    pub(super) directory: PathBuf,
    /// What a count that is gone or damaged stands for.
    pub(super) worst: u32,
}
impl FileTries {
    pub(super) fn read(&self) -> Result<Tries, Failure> {
        let gone = Tries {
            wrong: self.worst,
            cleared: 0,
        };
        let file = match open(&self.directory.join("tries.json"), OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(gone),
            Err(_) => return Err(Failure::Unavailable),
        };
        let mut bytes = Vec::new();
        file.take(MAXIMUM_BYTES)
            .read_to_end(&mut bytes)
            .map_err(|_| Failure::Unavailable)?;
        Ok(
            serde_json::from_slice::<Stored>(&bytes).map_or(gone, |stored| Tries {
                wrong: stored.wrong,
                cleared: stored.cleared,
            }),
        )
    }
    pub(super) fn change(&self, change: TriesChange) -> Result<Tries, Failure> {
        create_directory(&self.directory).map_err(io)?;
        let lock = open(&self.directory.join("tries.lock"), OpenMode::OpenOrCreate).map_err(io)?;
        lock.lock().map_err(io)?;
        let tries = changed(self.read()?, change);
        let bytes = serde_json::to_vec(&Stored {
            wrong: tries.wrong,
            cleared: tries.cleared,
        })
        .map_err(|_| Failure::Unavailable)?;
        let mut temporary = PrivateTempFile::new_in(&self.directory).map_err(io)?;
        temporary.as_file_mut().write_all(&bytes).map_err(io)?;
        temporary.as_file().sync_all().map_err(io)?;
        temporary
            .persist(&self.directory.join("tries.json"))
            .map_err(io)?;
        sync_directory(&self.directory).map_err(io)?;
        Ok(tries)
    }
}
fn io(_: std::io::Error) -> Failure {
    Failure::Unavailable
}
