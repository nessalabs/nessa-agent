use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const GATEWAY_LOG: &str = "gateway.log";

const LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Rotation {
    Kept,
    Rolled,
}

fn previous(log: &Path) -> PathBuf {
    let mut name = log.file_name().unwrap_or_default().to_os_string();
    name.push(".1");
    log.with_file_name(name)
}

pub fn bound(log: &Path) -> io::Result<Rotation> {
    rotate(log, io::stderr().as_fd(), LIMIT)
}

fn rotate(log: &Path, output: BorrowedFd<'_>, limit: u64) -> io::Result<Rotation> {
    let mut file = match OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(log)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Rotation::Kept),
        Err(error) => return Err(error),
    };
    let ours = File::from(output.try_clone_to_owned()?).metadata()?;
    let log_metadata = file.metadata()?;
    if (ours.dev(), ours.ino()) != (log_metadata.dev(), log_metadata.ino())
        || log_metadata.len() < limit
    {
        return Ok(Rotation::Kept);
    }
    let mut kept = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(previous(log))?;
    kept.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.seek(SeekFrom::Start(0))?;
    io::copy(&mut file, &mut kept)?;
    kept.sync_all()?;
    file.set_len(0)?;
    Ok(Rotation::Rolled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn appending(path: &Path) -> File {
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .expect("log")
    }
    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn the_limit_is_the_size_a_start_will_no_longer_leave_alone() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = directory.path().join("gateway.log");
        let stderr = appending(&log);
        for (size, expected) in [
            (0, Rotation::Kept),
            (99, Rotation::Kept),
            (100, Rotation::Rolled),
            (101, Rotation::Rolled),
        ] {
            std::fs::write(&log, "x".repeat(size)).expect("log contents");
            assert_eq!(
                rotate(&log, stderr.as_fd(), 100).expect("rotation"),
                expected,
                "at {size} bytes"
            );
        }
    }

    #[test]
    fn the_emptied_log_is_still_the_file_the_process_is_writing_into() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = directory.path().join("gateway.log");
        std::fs::write(&log, "older run\n".repeat(20)).expect("log contents");
        let mut stderr = appending(&log);
        let inode = stderr.metadata().expect("metadata").ino();

        assert_eq!(
            rotate(&log, stderr.as_fd(), 100).expect("rotation"),
            Rotation::Rolled
        );

        assert_eq!(read(&previous(&log)), "older run\n".repeat(20));
        assert_eq!(read(&log), "");
        writeln!(stderr, "this run").expect("write");
        assert_eq!(read(&log), "this run\n");
        assert_eq!(
            std::fs::metadata(&log).expect("metadata").ino(),
            inode,
            "rotation must not replace the inode the open descriptors hold"
        );
        let names: Vec<_> = std::fs::read_dir(directory.path())
            .expect("directory")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
    }

    #[test]
    fn only_one_previous_file_is_kept() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = directory.path().join("gateway.log");
        let stderr = appending(&log);
        for run in ["first", "second"] {
            std::fs::write(&log, run.repeat(40)).expect("log contents");
            assert_eq!(
                rotate(&log, stderr.as_fd(), 100).expect("rotation"),
                Rotation::Rolled
            );
            let mode = std::fs::metadata(previous(&log))
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "{mode:o}");
        }
        assert_eq!(read(&previous(&log)), "second".repeat(40));
    }

    #[test]
    fn a_log_this_process_is_not_writing_into_is_left_alone() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = directory.path().join("gateway.log");
        std::fs::write(&log, "another process\n".repeat(40)).expect("log contents");
        let elsewhere = appending(&directory.path().join("terminal"));
        assert_eq!(
            rotate(&log, elsewhere.as_fd(), 100).expect("rotation"),
            Rotation::Kept
        );
        assert_eq!(read(&log), "another process\n".repeat(40));
        assert!(!previous(&log).exists());
    }

    #[test]
    fn a_log_that_is_not_there_yet_is_not_a_failure() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = directory.path().join("gateway.log");
        let elsewhere = appending(&directory.path().join("terminal"));
        assert_eq!(
            rotate(&log, elsewhere.as_fd(), 100).expect("rotation"),
            Rotation::Kept
        );
    }

    #[test]
    fn a_link_in_place_of_the_log_is_refused() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let target = directory.path().join("elsewhere");
        std::fs::write(&target, "x".repeat(400)).expect("target");
        let log = directory.path().join("gateway.log");
        std::os::unix::fs::symlink(&target, &log).expect("link");
        let stderr = appending(&target);
        let error = rotate(&log, stderr.as_fd(), 100).expect_err("must refuse a link");
        assert_ne!(error.kind(), io::ErrorKind::NotFound, "{error}");
        assert_eq!(read(&target).len(), 400);
    }
}
