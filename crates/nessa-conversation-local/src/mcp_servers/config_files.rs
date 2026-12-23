use nessa_conversation::mcp_servers::application::StoreLock;
use nessa_conversation::mcp_servers::infrastructure::{ConfigFiles, Published};
use std::io;

pub struct OsConfigFiles {
    path: std::path::PathBuf,
}

impl OsConfigFiles {
    pub fn new(path: std::path::PathBuf) -> Self {
        Self { path }
    }

    fn lock_path(&self) -> std::path::PathBuf {
        let mut name = self.path.as_os_str().to_owned();
        name.push(".lock");
        name.into()
    }

    fn directory(&self) -> io::Result<&std::path::Path> {
        self.path
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no directory"))
    }
}

impl ConfigFiles for OsConfigFiles {
    fn read(&self, limit: usize) -> io::Result<Option<Vec<u8>>> {
        use std::io::Read;
        match std::fs::symlink_metadata(&self.path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Err(io::Error::other("config.json must be a regular file")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
        let file =
            nessa_local_storage::open(&self.path, nessa_local_storage::OpenMode::ReadNonblocking)?;
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }

    fn publish(&self, bytes: &[u8]) -> io::Result<Published> {
        use std::io::Write;
        let directory = self.directory()?;
        let mut file = nessa_local_storage::PrivateTempFile::new_in(directory)?;
        file.as_file_mut().write_all(bytes)?;
        file.as_file().sync_all()?;
        file.persist(&self.path)?;
        Ok(match nessa_local_storage::sync_directory(directory) {
            Ok(()) => Published::Durable,
            Err(_) => Published::NotDurable,
        })
    }

    fn try_lock(&self) -> io::Result<Option<StoreLock>> {
        use std::os::unix::fs::OpenOptionsExt;
        use std::os::unix::io::AsRawFd;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.lock_path())?;
        if !lock.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "config.json.lock must be a regular file",
            ));
        }
        // SAFETY: flock has no memory preconditions; the descriptor is open.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = io::Error::last_os_error();
            return match error.raw_os_error() {
                Some(libc::EWOULDBLOCK) => Ok(None),
                _ => Err(error),
            };
        }
        Ok(Some(Box::new(lock)))
    }
}
