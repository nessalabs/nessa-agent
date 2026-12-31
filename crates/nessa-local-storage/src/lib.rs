#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io,
    path::{Component, Path, PathBuf},
};
mod audit_log;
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
pub use audit_log::{
    publish_json_line_unsynced, publish_private_bytes_unsynced, write_json_record,
    write_json_record_beneath, write_private_bytes, AuditWriteMode, PrivateAuditDir,
    PublishOutcome,
};
pub use folder_read::open_in_folder;
pub use platform::{
    create_directory, create_directory_beneath, create_directory_exclusive, open, open_beneath,
    publish_new, remove_directory_beneath, remove_file_beneath, replace, replace_beneath,
    sync_directory, sync_directory_beneath, sync_tree, verify_directory, verify_file,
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
    create_private_directory_path, create_shared_directory_path, verify_shared_directory_file,
};
pub use retained_directory::{
    PrivateDirectory, PrivateDirectoryEntries, PrivateDirectoryEntry, PrivateDirectoryTempFile,
    PrivateFileIdentity, PrivateFileType, PrivatePublicationFailure, PrivatePublicationStage,
    PrivateReservationReopenFailure, PublishedPrivateFile,
};
pub use shared_read::{find_shared_read, SharedReadCandidate, SharedReadKind};
#[cfg(windows)]
use windows as platform;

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

pub(crate) fn is_stale_temporary_name(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    let Some(stem) = name
        .strip_prefix(TEMPORARY_PREFIX)
        .and_then(|name| name.strip_suffix(TEMPORARY_SUFFIX))
    else {
        return false;
    };
    !stem.is_empty()
        && stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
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
#[path = "../tests/unit/lib_tests.rs"]
mod tests;
