use super::{setup_error, SystemClock};
use crate::core::RunError;
use nessa_auth_adapters::local::DeviceStore;
use nessa_auth_pairing::application::pairing::PairingStore;
use nessa_conversation_stores::infrastructure::LocalReceiverAuthority;
use nessa_data::local::OpenError;
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn receiver_access(
    namespace: &Path,
    store: &DeviceStore,
    policy_revision: &str,
) -> Result<Arc<LocalReceiverAuthority>, RunError> {
    open_receiver_journal(
        namespace,
        policy_revision,
        receiver_cleanup_owed(store)?,
        &OsJournalFiles,
    )
}

pub(super) fn open_receiver_journal(
    namespace: &Path,
    policy_revision: &str,
    cleanup_owed: bool,
    files: &dyn JournalFiles,
) -> Result<Arc<LocalReceiverAuthority>, RunError> {
    let path = receiver_journal(namespace);
    adopt_legacy_journal(namespace, &path, files)?;
    if cleanup_owed {
        return open_owed_journal(&path, policy_revision);
    }
    if journal_absent(&path, files)? {
        let root = path
            .parent()
            .ok_or_else(|| RunError::Agent("invalid receiver journal path".into()))?;
        files
            .create_directory(root)
            .map_err(|error| RunError::Agent(error.to_string()))?;
    }
    LocalReceiverAuthority::open(&path, policy_revision, Arc::new(SystemClock))
        .map(Arc::new)
        .map_err(|cause| RunError::opening(crate::core::Dataset::ReceiverAccess, &path, cause))
}

pub(super) trait JournalFiles {
    fn metadata(&self, path: &Path) -> io::Result<JournalEntry>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_dir(&self, path: &Path) -> io::Result<()>;
    fn sync_directory(&self, path: &Path) -> io::Result<()>;
    fn create_directory(&self, path: &Path) -> io::Result<()>;
}

pub(super) enum JournalEntry {
    RegularFile,
    Other,
}

pub(super) struct OsJournalFiles;

impl JournalFiles for OsJournalFiles {
    fn metadata(&self, path: &Path) -> io::Result<JournalEntry> {
        let metadata = std::fs::symlink_metadata(path)?;
        Ok(if metadata.is_file() {
            JournalEntry::RegularFile
        } else {
            JournalEntry::Other
        })
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn sync_directory(&self, path: &Path) -> io::Result<()> {
        nessa_local_storage::sync_directory(path)
    }

    fn create_directory(&self, path: &Path) -> io::Result<()> {
        nessa_local_storage::create_directory(path)
    }
}

fn open_owed_journal(
    path: &Path,
    policy_revision: &str,
) -> Result<Arc<LocalReceiverAuthority>, RunError> {
    match LocalReceiverAuthority::open_existing(path, policy_revision, Arc::new(SystemClock)) {
        Ok(authority) => Ok(Arc::new(authority)),
        Err(OpenError::File(error) | OpenError::Directory(error))
            if error.kind() == std::io::ErrorKind::NotFound =>
        {
            Err(RunError::ReceiverJournal(
                crate::core::MissingReceiverJournal::new(path.to_path_buf()),
            ))
        }
        Err(cause) => Err(RunError::opening(
            crate::core::Dataset::ReceiverAccess,
            path,
            cause,
        )),
    }
}

const JOURNAL_SIDECARS: &[&str] = &["-journal", "-wal", "-shm"];

pub(super) fn adopt_legacy_journal(
    namespace: &Path,
    path: &Path,
    files: &dyn JournalFiles,
) -> Result<(), RunError> {
    let legacy_dir = conversation_root(namespace);
    let legacy = legacy_dir.join("receiver-access.sqlite3");
    let legacy_is_file = match files.metadata(&legacy) {
        Ok(JournalEntry::RegularFile) => true,
        Ok(JournalEntry::Other) => false,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(journal_io(&legacy, error)),
    };
    if legacy_is_file && !journal_absent(path, files)? {
        return Ok(());
    }
    let root = path
        .parent()
        .ok_or_else(|| RunError::Agent("invalid receiver journal path".into()))?;
    let mut moved = false;
    if legacy_is_file {
        files
            .create_directory(root)
            .map_err(|error| RunError::Agent(error.to_string()))?;
        files
            .rename(&legacy, path)
            .map_err(|error| journal_io(&legacy, error))?;
        moved = true;
    }
    if journal_absent(path, files)? {
        return Ok(());
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| RunError::Agent("invalid receiver journal path".into()))?;
    for suffix in JOURNAL_SIDECARS {
        moved |= move_regular_file(
            files,
            &legacy_dir.join(format!("{file_name}{suffix}")),
            &root.join(format!("{file_name}{suffix}")),
        )?;
    }
    if moved {
        sync_journal_directory(files, root)?;
        sync_journal_directory(files, namespace)?;
        sync_journal_directory(files, &legacy_dir)?;
    }
    match files.remove_dir(&legacy_dir) {
        Ok(()) => sync_journal_directory(files, namespace)?,
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                || error.kind() == io::ErrorKind::DirectoryNotEmpty => {}
        Err(error) => {
            return Err(RunError::Agent(format!(
                "conversations directory at {}: {error}",
                legacy_dir.display()
            )));
        }
    }
    Ok(())
}

fn sync_journal_directory(files: &dyn JournalFiles, path: &Path) -> Result<(), RunError> {
    files
        .sync_directory(path)
        .map_err(|error| journal_io(path, error))
}

fn journal_io(path: &Path, error: io::Error) -> RunError {
    RunError::Agent(format!("receiver access at {}: {error}", path.display()))
}

fn move_regular_file(files: &dyn JournalFiles, from: &Path, to: &Path) -> Result<bool, RunError> {
    match files.metadata(from) {
        Ok(JournalEntry::RegularFile) => {}
        Ok(JournalEntry::Other) => return Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(journal_io(from, error)),
    }
    files
        .rename(from, to)
        .map_err(|error| journal_io(from, error))?;
    Ok(true)
}

pub(super) fn receiver_cleanup_owed(store: &DeviceStore) -> Result<bool, RunError> {
    let pending = store.pending_pairings().map_err(|error| {
        RunError::Authentication(format!(
            "could not read whether receiver cleanup is owed: {error}"
        ))
    })?;
    Ok(pending.iter().any(|record| record.cleanup_pending()))
}

fn journal_absent(path: &Path, files: &dyn JournalFiles) -> Result<bool, RunError> {
    match files.metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(journal_io(path, error)),
        Ok(_) => Ok(false),
    }
}

pub(in crate::composition) fn receiver_journal(namespace: &Path) -> PathBuf {
    namespace
        .join("receiver-access")
        .join("receiver-access.sqlite3")
}

pub(super) fn prepare_access_grants_path(namespace: &Path) -> Result<PathBuf, RunError> {
    let path = nessa_conversation_stores::infrastructure::access_grants_path(namespace);
    let parent = path
        .parent()
        .ok_or_else(|| setup_error("invalid grant root"))?;
    nessa_local_storage::create_directory(parent).map_err(setup_error)?;
    Ok(path)
}

pub(crate) fn conversation_root(namespace: &Path) -> PathBuf {
    namespace.join("conversations")
}

#[cfg(test)]
mod tests {
    use super::conversation_root;
    use crate::composition::leader::lead_locally;
    use nessa_folder_reader::is_among_nessas_own;

    #[tokio::test]
    async fn spec_database_011_where_nessa_keeps_its_data_is_nessas_own() {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        nessa_local_storage::create_directory(&namespace).unwrap();
        std::fs::create_dir(conversation_root(&namespace)).unwrap();
        let auth = namespace.join("auth");
        let _leader = lead_locally(Some(&namespace), Some(&auth), std::time::Duration::MAX)
            .await
            .unwrap();
        assert!(is_among_nessas_own(&namespace, "any.db"));
    }
}
