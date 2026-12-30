#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io,
    path::{Component, Path, PathBuf},
};
mod folder_read;
#[cfg(feature = "physical-operation")]
pub mod physical_operation;
#[cfg(feature = "physical-operation")]
pub mod read_workers;
mod retained_directory;
mod shared_read;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;

pub use folder_read::open_in_folder;
pub use platform::publish_new;
pub use platform::{
    create_directory, create_directory_beneath, create_directory_exclusive, open, open_beneath,
    remove_directory_beneath, remove_file_beneath, replace, replace_beneath, sync_directory,
    sync_directory_beneath, verify_directory, verify_file,
};
#[cfg(windows)]
pub use platform::{
    create_pinned_file_at, create_protected_directory_at, create_protected_file_at,
    create_protected_subdirectory_at, create_session_directory_at, open_directory_at, open_file_at,
    open_relative_directory, open_relative_file, open_session_directory_at,
    open_verified_directory_at, open_verified_file_at, reacquire_exclusive_file,
    relative_entry_kind, relative_names, release_directory_writes, release_file_writes,
    remove_handle, rename_handle_at, seal_directory_writes, DirectoryAcl, NativeObjectId,
    RelativeEntryKind,
};
#[cfg(unix)]
pub use platform::{
    create_private_directory_path, create_shared_directory_path, sync_tree,
    verify_shared_directory_file,
};
pub use retained_directory::{
    PrivateDirectory, PrivateDirectoryEntries, PrivateDirectoryEntry, PrivateDirectoryTempFile,
    PrivateFileIdentity, PrivateFileType, PrivatePublicationFailure, PrivatePublicationStage,
    PrivateReservationReopenFailure, PublishedPrivateFile,
};
pub use shared_read::{find_shared_read, SharedReadCandidate, SharedReadKind};

const TEMPORARY_PREFIX: &str = ".nessa-";
const TEMPORARY_SUFFIX: &str = ".tmp";

pub fn is_private_temporary_name(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    let Some(random) = name
        .strip_prefix(TEMPORARY_PREFIX)
        .and_then(|name| name.strip_suffix(TEMPORARY_SUFFIX))
    else {
        return false;
    };
    random.len() == 32
        && random
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn temporary_name() -> io::Result<OsString> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
    let random: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(OsString::from(format!(
        "{TEMPORARY_PREFIX}{random}{TEMPORARY_SUFFIX}"
    )))
}

#[derive(Clone, Copy)]
pub enum OpenMode {
    Read,
    ReadNonblocking,
    ReadWrite,
    OpenOrCreate,
    CreateNew,
}
#[derive(Debug)]
struct UnsafeFile;

impl std::fmt::Display for UnsafeFile {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str("local storage must be private and owned by the current OS user")
    }
}

impl std::error::Error for UnsafeFile {}

fn unsafe_file() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, UnsafeFile)
}

#[derive(Debug)]
struct ReplacedFile;

impl std::fmt::Display for ReplacedFile {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str("local storage file was replaced while it was opened")
    }
}

impl std::error::Error for ReplacedFile {}

fn replaced_file() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, ReplacedFile)
}

pub fn is_replaced_file(error: &io::Error) -> bool {
    if let Some(reopen) = PrivateReservationReopenFailure::from_io(error) {
        return reopen.cleanup_error().is_none() && is_replaced_file(reopen.source_error());
    }
    error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<ReplacedFile>())
        .is_some()
}

pub fn is_unsafe_file(error: &io::Error) -> bool {
    if let Some(reopen) = PrivateReservationReopenFailure::from_io(error) {
        return is_unsafe_file(reopen.source_error())
            || reopen.cleanup_error().is_some_and(is_unsafe_file);
    }
    let named_unsafe = error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<UnsafeFile>())
        .is_some()
        || is_replaced_file(error);
    #[cfg(unix)]
    let refused_path =
        matches!(error.raw_os_error(), Some(code) if code == libc::ELOOP || code == libc::ENOTDIR);
    #[cfg(not(unix))]
    let refused_path = false;
    named_unsafe || refused_path
}

pub fn create_private_directory_tree_beneath(root: &Path, directory: &Path) -> io::Result<()> {
    create_private_directory_tree_with(
        directory,
        |relative| create_directory_beneath(root, relative),
        |relative| sync_directory_beneath(root, relative),
    )
}

fn create_private_directory_tree_with(
    directory: &Path,
    mut create: impl FnMut(&Path) -> io::Result<()>,
    mut sync: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let mut relative = PathBuf::new();
    for component in directory.components() {
        let Component::Normal(name) = component else {
            return Err(unsafe_file());
        };
        let parent = relative.clone();
        relative.push(name);
        create(&relative)?;
        sync(&parent)?;
    }
    if relative.as_os_str().is_empty() {
        return Err(unsafe_file());
    }
    sync(&relative)
}

pub struct PrivateTempFile {
    file: Option<File>,
    path: PathBuf,
    beneath: Option<(PathBuf, PathBuf)>,
    cleanup_required: bool,
}
impl PrivateTempFile {
    pub fn new_in(parent: &Path) -> io::Result<Self> {
        verify_directory(parent)?;
        for _ in 0..10 {
            let path = parent.join(temporary_name()?);
            match platform::open_temporary(&path) {
                Ok(file) => {
                    return Ok(Self {
                        file: Some(file),
                        path,
                        beneath: None,
                        cleanup_required: true,
                    })
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not reserve private temporary file",
        ))
    }
    pub fn new_beneath(root: &Path, directory: &Path) -> io::Result<Self> {
        for _ in 0..10 {
            let relative = directory.join(temporary_name()?);
            match platform::open_temporary_beneath(root, &relative) {
                Ok(file) => {
                    return Ok(Self {
                        file: Some(file),
                        path: root.join(&relative),
                        beneath: Some((root.to_path_buf(), relative)),
                        cleanup_required: true,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not reserve private temporary file",
        ))
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn as_file(&self) -> &File {
        self.file.as_ref().expect("temporary file is open")
    }
    pub fn as_file_mut(&mut self) -> &mut File {
        self.file.as_mut().expect("temporary file is open")
    }
    pub fn close(&mut self) -> io::Result<()> {
        if self.beneath.is_some() {
            return Err(unsafe_file());
        }
        drop(self.file.take());
        Ok(())
    }
    pub fn persist(mut self, destination: &Path) -> io::Result<()> {
        replace(&self.path, destination)?;
        self.cleanup_required = false;
        Ok(())
    }
    pub fn publish(mut self, destination: &Path) -> io::Result<()> {
        publish_new(&self.path, destination)?;
        self.cleanup_required = false;
        Ok(())
    }
    pub fn clear_stale(directory: &Path) -> io::Result<()> {
        platform::clear_stale_temporaries(directory)
    }
    pub fn persist_beneath(mut self, destination: &Path) -> io::Result<()> {
        let (root, relative) = self.beneath.clone().ok_or_else(unsafe_file)?;
        match replace_beneath(&root, &relative, destination) {
            Ok(()) => {
                self.cleanup_required = false;
                Ok(())
            }
            Err(publication) => self.publication_failed(publication),
        }
    }

    pub fn publish_new_beneath(mut self, destination: &Path) -> io::Result<()> {
        let (root, relative) = self.beneath.clone().ok_or_else(unsafe_file)?;
        match platform::publish_new_beneath(&root, &relative, destination) {
            Ok(()) => {
                self.cleanup_required = false;
                Ok(())
            }
            Err(publication) => self.publication_failed(publication),
        }
    }

    fn publication_failed(&mut self, publication: io::Error) -> io::Result<()> {
        match self.remove_reserved() {
            Ok(()) => {
                self.cleanup_required = false;
                drop(self.file.take());
                Err(publication)
            }
            Err(cleanup) => Err(io::Error::new(
                publication.kind(),
                format!(
                    "publication failed: {publication}; anchored temporary cleanup also failed: {cleanup}"
                ),
            )),
        }
    }

    fn remove_reserved(&self) -> io::Result<()> {
        match &self.beneath {
            Some((root, relative)) => platform::remove_reserved_beneath(
                self.file.as_ref().ok_or_else(unsafe_file)?,
                root,
                relative,
            ),
            None => std::fs::remove_file(&self.path),
        }
    }
}
impl Drop for PrivateTempFile {
    fn drop(&mut self) {
        if self.cleanup_required {
            let _ = self.remove_reserved();
        }
        drop(self.file.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn private_directory_tree_syncs_each_name_before_descent_and_the_leaf_before_success() {
        #[derive(Debug, PartialEq, Eq)]
        enum Step {
            Create(PathBuf),
            Sync(PathBuf),
        }
        let steps = std::cell::RefCell::new(Vec::new());

        create_private_directory_tree_with(
            Path::new("audit/refusals"),
            |path| {
                steps.borrow_mut().push(Step::Create(path.to_path_buf()));
                Ok(())
            },
            |path| {
                steps.borrow_mut().push(Step::Sync(path.to_path_buf()));
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(
            steps.into_inner(),
            vec![
                Step::Create(PathBuf::from("audit")),
                Step::Sync(PathBuf::new()),
                Step::Create(PathBuf::from("audit").join("refusals")),
                Step::Sync(PathBuf::from("audit")),
                Step::Sync(PathBuf::from("audit").join("refusals")),
            ]
        );
    }

    #[test]
    fn private_directory_tree_sync_failure_stops_before_creating_a_child() {
        let mut created = Vec::new();

        let error = create_private_directory_tree_with(
            Path::new("audit/refusals"),
            |path| {
                created.push(path.to_path_buf());
                Ok(())
            },
            |_| Err(io::Error::other("injected parent sync failure")),
        )
        .unwrap_err();

        assert_eq!(error.to_string(), "injected parent sync failure");
        assert_eq!(created, [PathBuf::from("audit")]);
    }

    #[test]
    fn anchored_publication_never_replaces_an_existing_record() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        create_directory(&root).unwrap();
        create_private_directory_tree_beneath(&root, Path::new("audit/refusals")).unwrap();
        let destination = Path::new("audit/refusals/record.json");

        let mut first = PrivateTempFile::new_beneath(&root, Path::new("audit/refusals")).unwrap();
        assert!(first.close().is_err());
        first.as_file_mut().write_all(b"first").unwrap();
        first.as_file().sync_all().unwrap();
        first.publish_new_beneath(destination).unwrap();

        let mut second = PrivateTempFile::new_beneath(&root, Path::new("audit/refusals")).unwrap();
        second.as_file_mut().write_all(b"second").unwrap();
        second.as_file().sync_all().unwrap();
        let error = second.publish_new_beneath(destination).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(root.join(destination)).unwrap(), b"first");
    }

    #[cfg(unix)]
    fn redirect_reservation_ancestry(
        temporary: &tempfile::TempDir,
        root: &Path,
        temp: &PrivateTempFile,
    ) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::symlink;

        let relative = &temp.beneath.as_ref().unwrap().1;
        let held = root.join("held-audit");
        std::fs::rename(root.join("audit"), &held).unwrap();
        let outside = temporary.path().join("outside");
        create_directory(&outside).unwrap();
        create_directory(&outside.join("refusals")).unwrap();
        let marker = outside.join(relative.strip_prefix("audit").unwrap());
        std::fs::write(&marker, b"outside").unwrap();
        symlink(&outside, root.join("audit")).unwrap();

        assert_eq!(std::fs::read(&temp.path).unwrap(), b"outside");
        let control = outside.join("refusals/old-cleanup-control.tmp");
        std::fs::write(&control, b"control").unwrap();
        std::fs::remove_file(root.join("audit/refusals/old-cleanup-control.tmp")).unwrap();
        assert!(
            !control.exists(),
            "the negative control did not follow the swapped ancestry"
        );
        (held, marker)
    }

    #[cfg(unix)]
    #[test]
    fn anchored_drop_cannot_follow_replaced_ancestry_to_delete_outside() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        create_directory(&root).unwrap();
        create_private_directory_tree_beneath(&root, Path::new("audit/refusals")).unwrap();
        let mut temp = PrivateTempFile::new_beneath(&root, Path::new("audit/refusals")).unwrap();
        temp.as_file_mut().write_all(b"reserved").unwrap();
        let name = temp.path.file_name().unwrap().to_owned();
        let (held, marker) = redirect_reservation_ancestry(&temporary, &root, &temp);

        drop(temp);

        assert_eq!(std::fs::read(marker).unwrap(), b"outside");
        assert_eq!(
            std::fs::read(held.join("refusals").join(name)).unwrap(),
            b"reserved"
        );
    }

    #[cfg(unix)]
    #[test]
    fn failed_anchored_publication_reports_retained_cleanup_without_outside_delete() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        create_directory(&root).unwrap();
        create_private_directory_tree_beneath(&root, Path::new("audit/refusals")).unwrap();
        let mut temp = PrivateTempFile::new_beneath(&root, Path::new("audit/refusals")).unwrap();
        temp.as_file_mut().write_all(b"reserved").unwrap();
        let name = temp.path.file_name().unwrap().to_owned();
        let (held, marker) = redirect_reservation_ancestry(&temporary, &root, &temp);

        let error = temp
            .persist_beneath(Path::new("audit/refusals/record.json"))
            .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("anchored temporary cleanup also failed"),
            "{error}"
        );
        assert_eq!(std::fs::read(marker).unwrap(), b"outside");
        assert_eq!(
            std::fs::read(held.join("refusals").join(name)).unwrap(),
            b"reserved"
        );
    }

    #[test]
    fn a_publication_is_complete_and_single_linked_the_moment_it_returns() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();
        let destination = directory.join("record");

        let mut temp = PrivateTempFile::new_in(&directory).unwrap();
        temp.as_file_mut().write_all(b"owner").unwrap();
        temp.as_file().sync_all().unwrap();
        let reserved = temp.path.clone();
        publish_new(&reserved, &destination).unwrap();

        let mut text = String::new();
        open(&destination, OpenMode::Read)
            .expect("a published record is readable at once")
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "owner");
        assert!(!reserved.exists(), "the publisher's own name is gone");
    }
    #[cfg(unix)]
    #[test]
    fn a_file_replaced_after_it_was_opened_is_refused_as_replaced() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();
        let path = directory.join("record");
        open(&path, OpenMode::CreateNew)
            .unwrap()
            .write_all(b"first")
            .unwrap();
        let opened = open(&path, OpenMode::Read).unwrap();
        let mut temp = PrivateTempFile::new_in(&directory).unwrap();
        temp.as_file_mut().write_all(b"second").unwrap();
        temp.persist(&path).unwrap();

        let error = verify_file(&opened).unwrap_err();
        assert!(is_replaced_file(&error) && is_unsafe_file(&error));
        let mut text = String::new();
        open(&path, OpenMode::Read)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "second");

        std::fs::hard_link(&path, directory.join("alias")).unwrap();
        let error = open(&path, OpenMode::Read).unwrap_err();
        assert!(is_unsafe_file(&error) && !is_replaced_file(&error));
    }
    #[test]
    fn private_creation_reopen_replace_and_hardlink_rejection() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();
        let path = directory.join("token");
        open(&path, OpenMode::CreateNew)
            .unwrap()
            .write_all(b"first")
            .unwrap();
        assert!(open(&path, OpenMode::CreateNew).is_err());
        let mut temp = PrivateTempFile::new_in(&directory).unwrap();
        temp.as_file_mut().write_all(b"replacement").unwrap();
        temp.as_file().sync_all().unwrap();
        temp.persist(&path).unwrap();
        sync_directory(&directory).unwrap();
        let mut text = String::new();
        open(&path, OpenMode::Read)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "replacement");
        std::fs::hard_link(&path, directory.join("alias")).unwrap();
        assert!(open(&path, OpenMode::Read).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_volume_that_cannot_publish_is_told_apart_from_a_name_already_taken() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();
        let path = directory.join("record");

        let mut first = PrivateTempFile::new_in(&directory).unwrap();
        first.as_file_mut().write_all(b"owner").unwrap();
        first.publish(&path).unwrap();

        let mut second = PrivateTempFile::new_in(&directory).unwrap();
        second.as_file_mut().write_all(b"impostor").unwrap();
        let taken = second.publish(&path).unwrap_err();
        assert_eq!(
            taken.kind(),
            io::ErrorKind::AlreadyExists,
            "a taken name is the ordinary case and must not read as a broken volume"
        );

        let mut third = PrivateTempFile::new_in(&directory).unwrap();
        third.as_file_mut().write_all(b"nowhere").unwrap();
        let elsewhere = third
            .publish(&directory.join("no-such/record"))
            .unwrap_err();
        assert_eq!(elsewhere.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn publication_never_replaces_a_taken_name_and_stale_temporaries_are_released() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();
        let path = directory.join("record");

        let mut temp = PrivateTempFile::new_in(&directory).unwrap();
        temp.as_file_mut().write_all(b"owner").unwrap();
        temp.as_file().sync_all().unwrap();
        temp.publish(&path).unwrap();
        sync_directory(&directory).unwrap();
        let mut text = String::new();
        open(&path, OpenMode::Read)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "owner");

        let mut second = PrivateTempFile::new_in(&directory).unwrap();
        second.as_file_mut().write_all(b"impostor").unwrap();
        second.as_file().sync_all().unwrap();
        assert_eq!(
            second.publish(&path).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        text.clear();
        open(&path, OpenMode::Read)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "owner");

        let mut abandoned = PrivateTempFile::new_in(&directory).unwrap();
        abandoned
            .as_file_mut()
            .write_all(b"half a thought")
            .unwrap();
        let leftover = abandoned.path.clone();
        abandoned.close().unwrap();
        std::mem::forget(abandoned);
        assert!(leftover.exists());
        PrivateTempFile::clear_stale(&directory).unwrap();
        assert!(!leftover.exists());
        text.clear();
        open(&path, OpenMode::Read)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "owner");
    }

    #[cfg(unix)]
    #[test]
    fn nonblocking_reads_accept_private_files_and_reject_fifos_without_a_writer() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();
        let regular = directory.join("regular");
        open(&regular, OpenMode::CreateNew)
            .unwrap()
            .write_all(b"value")
            .unwrap();

        let mut text = String::new();
        open(&regular, OpenMode::ReadNonblocking)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "value");

        let fifo = directory.join("fifo");
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        assert!(open(&fifo, OpenMode::ReadNonblocking).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn removals_beneath_a_root_cannot_be_redirected_through_a_symbolic_link() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        create_directory(&root).unwrap();

        create_directory_beneath(&root, Path::new("agent/versions")).unwrap();
        let file = Path::new("agent/versions/opencode");
        open(&root.join(file), OpenMode::CreateNew).unwrap();
        remove_file_beneath(&root, file).unwrap();
        assert!(!root.join(file).exists());
        remove_directory_beneath(&root, Path::new("agent/versions")).unwrap();
        assert!(!root.join("agent/versions").exists());

        let outside = temporary.path().join("outside");
        create_directory(&outside).unwrap();
        let treasure = outside.join("keep");
        open(&treasure, OpenMode::CreateNew).unwrap();
        let victim = outside.join("directory");
        create_directory(&victim).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("agent/elsewhere")).unwrap();

        assert!(std::fs::remove_file(root.join("agent/elsewhere/keep")).is_ok());
        assert!(!treasure.exists());
        open(&treasure, OpenMode::CreateNew).unwrap();

        assert!(remove_file_beneath(&root, Path::new("agent/elsewhere/keep")).is_err());
        assert!(treasure.exists(), "the file outside the root survived");
        assert!(remove_directory_beneath(&root, Path::new("agent/elsewhere/directory")).is_err());
        assert!(victim.exists(), "the directory outside the root survived");

        assert!(remove_directory_beneath(&root, Path::new("agent/elsewhere")).is_err());
        assert!(remove_file_beneath(&root, Path::new("../outside/keep")).is_err());
        assert!(remove_file_beneath(&root, Path::new("")).is_err());
        assert!(treasure.exists());
    }

    #[cfg(unix)]
    #[test]
    fn only_shared_read_on_an_owned_object_is_repairable() {
        let root = tempfile::tempdir().unwrap();
        let mode_of = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let file = |name: &str, mode: u32| {
            let path = root.path().join(name);
            std::fs::write(&path, b"{}").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            path
        };

        for mode in [0o644, 0o640, 0o604] {
            let path = file(&format!("shared-{mode:o}"), mode);
            let candidate = find_shared_read(&path, SharedReadKind::File)
                .unwrap()
                .expect("owner-only writes are repairable");
            assert_eq!(
                (candidate.mode_before(), candidate.mode_after()),
                (mode, 0o600)
            );
            assert_eq!(mode_of(&path), mode, "finding changes nothing");
            candidate.tighten().unwrap();
            assert_eq!(mode_of(&path), 0o600);
            open(&path, OpenMode::Read).unwrap();
        }

        let private = file("private", 0o600);
        assert!(find_shared_read(&private, SharedReadKind::File)
            .unwrap()
            .is_none());

        for mode in [0o664, 0o646, 0o666, 0o620] {
            let path = file(&format!("writable-{mode:o}"), mode);
            assert!(is_unsafe_file(
                &find_shared_read(&path, SharedReadKind::File).unwrap_err()
            ));
            assert_eq!(mode_of(&path), mode);
        }

        let target = file("target", 0o644);
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(find_shared_read(&link, SharedReadKind::File).is_err());
        let second_name = root.path().join("second-name");
        std::fs::hard_link(&target, &second_name).unwrap();
        assert!(find_shared_read(&target, SharedReadKind::File).is_err());
        assert_eq!(mode_of(&target), 0o644);

        let directory = root.path().join("shared-directory");
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(find_shared_read(&directory, SharedReadKind::File).is_err());
        let candidate = find_shared_read(&directory, SharedReadKind::Directory)
            .unwrap()
            .expect("an owner-only-writable directory is repairable");
        candidate.tighten().unwrap();
        assert_eq!(mode_of(&directory), 0o700);
        verify_directory(&directory).unwrap();

        let writable_directory = root.path().join("writable-directory");
        std::fs::create_dir(&writable_directory).unwrap();
        std::fs::set_permissions(&writable_directory, std::fs::Permissions::from_mode(0o775))
            .unwrap();
        assert!(find_shared_read(&writable_directory, SharedReadKind::Directory).is_err());
        assert!(find_shared_read(&private, SharedReadKind::Directory).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn existing_shared_directories_are_rejected_without_permission_repair() {
        let root = tempfile::tempdir().unwrap();
        for mode in [0o755, 0o750] {
            let directory = root.path().join(format!("shared-{mode:o}"));
            std::fs::create_dir(&directory).unwrap();
            std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(mode)).unwrap();

            assert!(verify_directory(&directory).is_err());
            assert!(create_directory(&directory).is_err());
            assert_eq!(
                std::fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
                mode
            );
        }

        let private = root.path().join("private");
        create_directory(&private).unwrap();
        assert_eq!(
            std::fs::metadata(private).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[cfg(unix)]
    #[test]
    fn absolute_private_tree_failure_rolls_back_only_new_unchanged_empty_ancestors() {
        let root = tempfile::tempdir().unwrap();
        let existing = root.path().join("existing");
        create_directory(&existing).unwrap();
        let created = existing.join("created-by-attempt");
        let invalid_leaf = "x".repeat(300);

        assert!(create_private_directory_path(&created.join(invalid_leaf)).is_err());
        assert!(existing.is_dir());
        assert!(!created.exists());
    }

    #[cfg(unix)]
    #[test]
    fn clear_stale_preserves_active_writer_temporary_files() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("private");
        create_directory(&directory).unwrap();

        let mut active = PrivateTempFile::new_in(&directory).unwrap();
        active.as_file_mut().write_all(b"in-flight").unwrap();
        let active_path = active.path().to_path_buf();

        let mut abandoned = PrivateTempFile::new_in(&directory).unwrap();
        abandoned.as_file_mut().write_all(b"abandoned").unwrap();
        let abandoned_path = abandoned.path().to_path_buf();
        abandoned.close().unwrap();
        std::mem::forget(abandoned);

        PrivateTempFile::clear_stale(&directory).unwrap();
        assert!(active_path.exists(), "active writer temp file must survive");
        assert!(
            !abandoned_path.exists(),
            "abandoned temp file without open writer must be removed"
        );
        drop(active);
        assert!(!active_path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn sync_directory_and_sync_tree_refuse_symlinks_and_skip_fifos() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("tree");
        create_directory(&directory).unwrap();
        let nested = directory.join("nested");
        create_directory(&nested).unwrap();
        open(&nested.join("data"), OpenMode::CreateNew)
            .unwrap()
            .write_all(b"ok")
            .unwrap();

        let symlink_dir = root.path().join("dir-link");
        std::os::unix::fs::symlink(&directory, &symlink_dir).unwrap();
        assert!(sync_directory(&symlink_dir).is_err());
        assert!(sync_tree(&symlink_dir).is_err());

        let fifo = directory.join("pipe");
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        assert!(sync_directory(&fifo).is_err());
        sync_tree(&directory).unwrap();
    }
}
