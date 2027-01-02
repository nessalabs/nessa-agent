use super::repair::{SharedReadRepair, RECORDS};
use nessa_local_storage::SharedReadKind;
use std::{io, io::Read, io::Write, path::Path};

const MAX_SETTINGS_BYTES: u64 = 64 * 1024;

pub(crate) trait Storage: Send + Sync {
    fn read(&self, path: &Path) -> io::Result<String>;
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    fn exclusive(&self, path: &Path) -> io::Result<Option<std::fs::File>>;
}

#[derive(Default)]
pub(crate) struct FileStorage {
    repair: Option<SharedReadRepair>,
}

impl FileStorage {
    pub(crate) fn repairing(config_root: &Path) -> Self {
        Self {
            repair: Some(SharedReadRepair::recording_in(config_root.join(RECORDS))),
        }
    }

    fn repair_folder(&self, folder: &Path) {
        let Some(repair) = &self.repair else {
            return;
        };
        #[cfg(unix)]
        {
            match repair.repair(folder, SharedReadKind::Directory) {
                Ok(_) => {}
                Err(error)
                    if error.kind() == io::ErrorKind::NotFound
                        || nessa_local_storage::is_unsafe_file(&error) => {}
                Err(error) => crate::host_log::warn(format!(
                    "could not make {} private: {error}",
                    folder.display()
                )),
            }
        }
        #[cfg(not(unix))]
        let _ = (repair, folder);
    }

    fn read_private(path: &Path) -> io::Result<String> {
        let file = nessa_local_storage::open(path, nessa_local_storage::OpenMode::ReadNonblocking)?;
        let mut bytes = Vec::new();
        file.take(MAX_SETTINGS_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_SETTINGS_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "settings file exceeds the size limit",
            ));
        }
        String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }
}

impl Storage for FileStorage {
    fn read(&self, path: &Path) -> io::Result<String> {
        let Some(repair) = &self.repair else {
            return Self::read_private(path);
        };
        if let Some(folder) = path.parent() {
            self.repair_folder(folder);
        }
        match Self::read_private(path) {
            Err(refused) if nessa_local_storage::is_unsafe_file(&refused) => {
                match repair.repair(path, SharedReadKind::File) {
                    Ok(true) => Self::read_private(path),
                    Ok(false) => Err(refused),
                    Err(error) if nessa_local_storage::is_unsafe_file(&error) => Err(refused),
                    Err(error) => {
                        crate::host_log::warn(format!(
                            "could not make {} private: {error}",
                            path.display()
                        ));
                        Err(refused)
                    }
                }
            }
            read => read,
        }
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "settings path has no parent")
        })?;
        nessa_local_storage::create_directory(parent)?;
        let mut temporary = nessa_local_storage::PrivateTempFile::new_in(parent)?;
        temporary.as_file_mut().write_all(bytes)?;
        temporary.as_file_mut().flush()?;
        temporary.as_file().sync_all()?;
        temporary.persist(path)?;
        nessa_local_storage::sync_directory(parent)
    }

    fn exclusive(&self, path: &Path) -> io::Result<Option<std::fs::File>> {
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "settings path has no parent")
        })?;
        self.repair_folder(parent);
        nessa_local_storage::create_directory(parent)?;
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".lock");
        let lock = nessa_local_storage::open(
            &parent.join(name),
            nessa_local_storage::OpenMode::OpenOrCreate,
        )?;
        lock.lock()?;
        Ok(Some(lock))
    }
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct MemoryStorage {
    pub(crate) files: std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, Vec<u8>>>,
    pub(crate) read_error: std::sync::Mutex<Option<io::ErrorKind>>,
    pub(crate) write_error: std::sync::Mutex<Option<io::ErrorKind>>,
    pub(crate) exclusive_turns: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl MemoryStorage {
    pub(crate) fn put(&self, path: &Path, bytes: &[u8]) {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
    }

    pub(crate) fn get(&self, path: &Path) -> Option<Vec<u8>> {
        self.files.lock().unwrap().get(path).cloned()
    }
}

#[cfg(test)]
impl Storage for MemoryStorage {
    fn read(&self, path: &Path) -> io::Result<String> {
        if let Some(kind) = self.read_error.lock().unwrap().take() {
            return Err(io::Error::from(kind));
        }
        let files = self.files.lock().unwrap();
        let bytes = files
            .get(path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        String::from_utf8(bytes.clone())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        if let Some(kind) = self.write_error.lock().unwrap().take() {
            return Err(io::Error::from(kind));
        }
        self.put(path, bytes);
        Ok(())
    }

    fn exclusive(&self, _path: &Path) -> io::Result<Option<std::fs::File>> {
        self.exclusive_turns
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(None)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn temporary_directory(name: &str) -> std::path::PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "nessa-settings-{name}-{}-{unique}",
            std::process::id()
        ));
        nessa_local_storage::create_directory(&path).unwrap();
        path
    }

    #[test]
    fn a_second_writer_waits_for_the_first_turn_to_end() {
        let root = temporary_directory("turns");
        let path = root.join("settings.json");
        let first = FileStorage::default().exclusive(&path).unwrap().unwrap();
        let rival = nessa_local_storage::open(
            &root.join("settings.json.lock"),
            nessa_local_storage::OpenMode::OpenOrCreate,
        )
        .unwrap();
        assert!(rival.try_lock().is_err());
        drop(first);
        assert!(rival.try_lock().is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn private_regular_settings_read_and_fifo_rejection_are_bounded() {
        let root = temporary_directory("fifo");
        let regular = root.join("settings.json");
        let mut file =
            nessa_local_storage::open(&regular, nessa_local_storage::OpenMode::CreateNew).unwrap();
        file.write_all(br#"{"stopAgentsOnQuit":false}"#).unwrap();
        drop(file);
        assert_eq!(
            FileStorage::default().read(&regular).unwrap(),
            r#"{"stopAgentsOnQuit":false}"#
        );

        let fifo = root.join("settings.fifo");
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        assert!(FileStorage::default().read(&fifo).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_shared_read_config_folder_and_file_are_made_private_before_reading() {
        use std::os::unix::fs::PermissionsExt;
        let mode_of = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("so.nessa.app");
        std::fs::create_dir(&config).unwrap();
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = config.join("settings.json");
        std::fs::write(&path, br#"{"stopAgentsOnQuit":false}"#).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(FileStorage::default().read(&path).is_err());

        let storage = FileStorage::repairing(&config);
        assert_eq!(
            storage.read(&path).unwrap(),
            r#"{"stopAgentsOnQuit":false}"#
        );
        assert_eq!((mode_of(&config), mode_of(&path)), (0o700, 0o600));
        assert_eq!(
            std::fs::read_dir(config.join(super::super::repair::RECORDS))
                .unwrap()
                .count(),
            4
        );
        storage.write(&path, b"{}").unwrap();

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o664)).unwrap();
        assert!(nessa_local_storage::is_unsafe_file(
            &storage.read(&path).unwrap_err()
        ));
        assert_eq!(mode_of(&path), 0o664);
    }

    #[test]
    fn an_update_repairs_a_shared_read_folder_before_taking_its_turn() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("so.nessa.app");
        std::fs::create_dir(&config).unwrap();
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = config.join("settings.json");
        assert!(FileStorage::default().exclusive(&path).is_err());

        let turn = FileStorage::repairing(&config).exclusive(&path).unwrap();

        assert!(turn.is_some());
        assert_eq!(
            std::fs::metadata(&config).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn a_folder_that_cannot_be_repaired_is_left_alone_and_read_as_before() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("so.nessa.app");
        std::fs::create_dir(&config).unwrap();
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o775)).unwrap();
        let path = config.join("settings.json");
        let mut file =
            nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap();
        file.write_all(b"{}").unwrap();
        drop(file);

        assert_eq!(FileStorage::repairing(&config).read(&path).unwrap(), "{}");
        assert_eq!(
            std::fs::metadata(&config).unwrap().permissions().mode() & 0o777,
            0o775
        );
        assert!(!config.join(super::super::repair::RECORDS).exists());
    }

    #[test]
    fn oversized_settings_are_rejected() {
        let root = temporary_directory("oversized");
        let path = root.join("settings.json");
        let mut file =
            nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap();
        file.write_all(&vec![b'x'; MAX_SETTINGS_BYTES as usize + 1])
            .unwrap();
        drop(file);
        assert_eq!(
            FileStorage::default().read(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
