//! One `nessa host` run per host on this computer: two runs from the same
//! laptop share its client key, so one's mint would revoke the other's
//! credential before either registers it.
use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

#[derive(Debug)]
pub struct HostRunLock {
    _file: File,
}

impl HostRunLock {
    /// Hold `host-<alias>.lock` in `directory` (0700) until dropped; another
    /// run holding it refuses this one at once.
    pub fn acquire(directory: &Path, alias: &str) -> Result<Self, String> {
        let path = directory.join(format!("host-{alias}.lock"));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(|error| format!("{} could not be opened: {error}", path.display()))?;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self { _file: file }),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Err(format!(
                    "another nessa host command for {alias} is running on this computer"
                ))
            }
            Err(error) => Err(format!("{} could not be locked: {error}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_run_for_one_host_is_refused_until_the_first_ends() {
        let dir = tempfile::tempdir().unwrap();
        let first = HostRunLock::acquire(dir.path(), "box").unwrap();
        assert!(HostRunLock::acquire(dir.path(), "box")
            .unwrap_err()
            .contains("running"));
        assert!(HostRunLock::acquire(dir.path(), "other").is_ok());
        drop(first);
        assert!(HostRunLock::acquire(dir.path(), "box").is_ok());
    }
}
