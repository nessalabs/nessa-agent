use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use super::application::{MachineFiles, Visit};
use super::domain::{Entry, FolderRefusal};

pub struct LocalMachineFiles;

impl MachineFiles for LocalMachineFiles {
    fn home(&self) -> Option<PathBuf> {
        std::env::home_dir()
    }

    fn is_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn each(&self, folder: &Path, visit: Visit<'_>) -> Result<(), FolderRefusal> {
        let entries = std::fs::read_dir(folder).map_err(refusal)?;
        for entry in entries {
            let entry = entry.map_err(refusal)?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = entry.path();
            let about = std::fs::metadata(&path).or_else(|_| entry.metadata()).ok();
            let folder = about.as_ref().is_some_and(|about| about.is_dir());
            let changed = about.and_then(|about| about.modified().ok());
            let entry = Entry {
                link: entry.file_type().is_ok_and(|kind| kind.is_symlink()),
                repository: folder && path.join(".git").exists(),
                changed_at_ms: changed
                    .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                    .and_then(|since| u64::try_from(since.as_millis()).ok()),
                name,
                folder,
            };
            if visit(entry).is_break() {
                break;
            }
        }
        Ok(())
    }

    fn make(&self, folder: &Path) -> Result<(), FolderRefusal> {
        std::fs::create_dir(folder).map_err(refusal)
    }

    fn now(&self) -> Instant {
        nessa_timer::clock::os::now()
    }
}

fn refusal(error: std::io::Error) -> FolderRefusal {
    match error.kind() {
        ErrorKind::NotFound => FolderRefusal::Missing,
        ErrorKind::NotADirectory => FolderRefusal::NotAFolder,
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => FolderRefusal::Denied,
        ErrorKind::AlreadyExists => FolderRefusal::Exists,
        ErrorKind::InvalidInput | ErrorKind::InvalidFilename => FolderRefusal::NameRefused,
        _ => FolderRefusal::Unavailable,
    }
}
