//! Retained authority for private-file publication and origin-bound cleanup.
//!
//! A [`PrivateDirectory`] keeps the directory object acquired beneath a trusted
//! root. Operations never reacquire authority from a replacement absolute path.
//! Binding checks are acknowledgement checkpoints: callers that can mutate the
//! same parent must still hold their own stable lock across each operation.

use crate::{platform, temporary_name, unsafe_file, OpenMode};
use std::{
    error::Error,
    ffi::{OsStr, OsString},
    fmt,
    fs::File,
    io,
    path::Path,
};

/// A retained handle to private-file storage beneath a caller-trusted root.
/// `open_shared_path` also supports owned service directories with shared read/search bits.
pub struct PrivateDirectory {
    inner: platform::RetainedDirectory,
}

impl PrivateDirectory {
    /// Retain an existing private directory as the caller-trusted root.
    ///
    /// `root` must be absolute, current-user-owned private storage, without a
    /// final symbolic link or reparse point. Ancestry above `root` remains the
    /// caller's trust boundary, including when its parent is publicly writable.
    /// Acquisition opens existing directories only; it creates or repairs nothing.
    /// Lexical trailing separators and `.` components are normalized before the
    /// no-follow open; parent components and ancestor trust are unchanged.
    /// The handle retains the root identity for [`Self::verify_binding`].
    pub fn open_root(root: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_root(root)?,
        })
    }

    /// Retain a caller-selected workspace as the trusted root.
    ///
    /// Like [`Self::open_root`], ancestry above `root` is caller trust, including
    /// publicly writable locators. The final directory must be current-user-owned
    /// and cannot be a symbolic link or group/other writable. Read/search bits are
    /// permitted; acquisition creates or repairs nothing. Binding checks retain
    /// this root's identity and permission contract.
    #[cfg(unix)]
    pub fn open_shared_root(root: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_shared_root(root)?,
        })
    }

    /// Retain one existing private child and this handle's captured ancestry.
    ///
    /// `name` must be a native single-component name. Acquisition requests
    /// read/search access, validates the retained binding, and refuses links or
    /// unsafe storage without creating or changing permissions. The child keeps
    /// the captured root and parent identities after this handle is dropped.
    pub fn open_directory(&self, name: &OsStr) -> io::Result<Self> {
        validate_name(name)?;
        let name = Path::new(name).file_name().ok_or_else(unsafe_file)?;
        Ok(Self {
            inner: self.inner.open_directory(name)?,
        })
    }

    /// Create and retain an absolute private directory in one transaction.
    ///
    /// Every newly created component from `private_root` through `directory`
    /// remains owned by the acquisition until the retained handle and its full
    /// binding chain have been verified. A later failure rolls back only exact,
    /// unchanged, empty components created by this call.
    #[cfg(unix)]
    pub fn create_path(private_root: &Path, directory: &Path) -> io::Result<Self> {
        let inner = platform::create_private_directory_path_and_then(directory, || {
            platform::RetainedDirectory::open_path(private_root, directory)
        })?;
        Ok(Self { inner })
    }

    /// Retain an absolute private directory through trusted locator ancestry.
    ///
    /// Locator ancestors before `private_root` may be owned by root or the
    /// current user and may have ordinary read/execute permissions, but may not
    /// be group/other writable. `private_root`, the final directory, and every
    /// component between them must remain current-user-owned and mode `0700`.
    #[cfg(unix)]
    pub fn open_path(private_root: &Path, directory: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_path(private_root, directory)?,
        })
    }

    /// Retain private-file publication authority in a shared service directory.
    ///
    /// The final directory must belong to the current user, with no group/other
    /// write bits. Ancestors follow the locator ownership rules of `open_path`.
    /// Files opened or published through this handle remain private and unaliased.
    #[cfg(unix)]
    pub fn open_shared_path(directory: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_shared_path(directory)?,
        })
    }

    /// Acquire `directory` once beneath `root` and retain that exact object.
    ///
    /// `root` must be absolute. `directory` must be non-empty, relative, and
    /// contain only normal path components. Every component is private,
    /// non-reparse storage owned by the current OS user.
    pub fn open_beneath(root: &Path, directory: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_beneath(root, directory)?,
        })
    }

    /// Start an independent, non-atomic enumeration of this retained directory.
    pub fn entries(&self) -> io::Result<PrivateDirectoryEntries> {
        Ok(PrivateDirectoryEntries {
            inner: self.inner.entries()?,
        })
    }

    /// Open one native single-component name through the retained directory.
    pub fn open_file(&self, name: &OsStr, mode: OpenMode) -> io::Result<File> {
        validate_name(name)?;
        self.inner.open_file(name, mode)
    }

    /// Report whether `name` currently names the exact open file.
    ///
    /// The name is inspected without following a symbolic link or reparse
    /// point. `false` means absence or a different object; malformed names and
    /// operating-system failures are errors.
    pub fn named_file_is(&self, name: &OsStr, file: &File) -> io::Result<bool> {
        validate_name(name)?;
        self.verify_binding()?;
        let matches = self.inner.named_file_is(name, file)?;
        self.verify_binding()?;
        Ok(matches)
    }

    /// Remove `name` only while it still identifies the supplied open file.
    ///
    /// This is intended for recovery cleanup of a caller-recognized abandoned
    /// temporary. The caller retains the file handle from inspection through
    /// deletion, so a replacement at the same name is refused rather than
    /// removed. On Windows, a mutation-capable handle that pins its name is
    /// refused because the operating system cannot remove that name while the
    /// caller retains the handle. Call [`Self::sync`] before claiming that
    /// deletion is durable.
    pub fn remove_file(&self, name: &OsStr, file: &File) -> io::Result<()> {
        validate_name(name)?;
        self.verify_binding()?;
        self.inner.remove_file(name, file)?;
        self.verify_binding()
    }

    /// Verify that every retained directory still has its original name in its
    /// original parent, including the trusted root path.
    pub fn verify_binding(&self) -> io::Result<()> {
        self.inner.verify_binding()
    }

    /// Verify the binding, sync this retained directory where the OS supports
    /// directory fsync, and verify the binding again.
    ///
    /// Windows performs the two binding validations but has no directory-fsync
    /// equivalent. This is an acknowledgement checkpoint, not a continuous
    /// attachment guarantee and not a claim about arbitrary power loss.
    pub fn sync(&self) -> io::Result<()> {
        self.verify_binding()?;
        self.inner.sync()?;
        self.verify_binding()
    }

    /// Reserve a private temporary file in this exact directory.
    pub fn reserve_temp(&self) -> io::Result<PrivateDirectoryTempFile<'_>> {
        for _ in 0..10 {
            let name = temporary_name()?;
            match self.inner.reserve_temp(&name) {
                Ok(authority) => {
                    let file = match self.inner.open_reserved(&name, &authority) {
                        Ok(file) => file,
                        Err(source) => {
                            let cleanup = self.inner.remove_reserved(&name, &authority);
                            drop(authority);
                            return Err(PrivateReservationReopenFailure::wrap(
                                source,
                                cleanup.err(),
                            ));
                        }
                    };
                    return Ok(PrivateDirectoryTempFile {
                        directory: self,
                        file: Some(file),
                        authority: Some(authority),
                        name,
                        cleanup_required: true,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not reserve private temporary file",
        ))
    }
}

#[derive(Debug)]
pub struct PrivateReservationReopenFailure {
    source: io::Error,
    cleanup: Option<io::Error>,
}

impl PrivateReservationReopenFailure {
    fn wrap(source: io::Error, cleanup: Option<io::Error>) -> io::Error {
        let kind = cleanup.as_ref().unwrap_or(&source).kind();
        io::Error::new(kind, Self { source, cleanup })
    }

    pub fn source_error(&self) -> &io::Error {
        &self.source
    }

    pub fn from_io(error: &io::Error) -> Option<&Self> {
        error.get_ref()?.downcast_ref()
    }

    pub fn cleanup_error(&self) -> Option<&io::Error> {
        self.cleanup.as_ref()
    }
}

impl fmt::Display for PrivateReservationReopenFailure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "reopening the reserved private file failed: {}",
            self.source
        )?;
        if let Some(cleanup) = &self.cleanup {
            write!(output, "; reservation cleanup also failed: {cleanup}")?;
        }
        Ok(())
    }
}

impl Error for PrivateReservationReopenFailure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// The kind observed for a directory entry without following that entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrivateFileType {
    /// A regular file.
    RegularFile,
    /// A directory.
    Directory,
    /// A symbolic link or Windows reparse point.
    Symlink,
    /// Any other native file kind.
    Other,
}

/// One native directory name and the type observed during enumeration.
#[derive(Debug)]
pub struct PrivateDirectoryEntry {
    name: OsString,
    file_type: PrivateFileType,
}

impl PrivateDirectoryEntry {
    pub(crate) fn new(name: OsString, file_type: PrivateFileType) -> Self {
        Self { name, file_type }
    }

    /// Return the native, unmodified entry name.
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    /// Return the entry type observed by this non-atomic enumeration.
    pub fn file_type(&self) -> PrivateFileType {
        self.file_type
    }
}

/// An independent cursor over a retained private directory.
pub struct PrivateDirectoryEntries {
    inner: platform::RetainedDirectoryEntries,
}

impl Iterator for PrivateDirectoryEntries {
    type Item = io::Result<PrivateDirectoryEntry>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

/// Opaque identity of an opened native file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrivateFileIdentity {
    volume: u64,
    file: [u8; 16],
}

impl PrivateFileIdentity {
    #[cfg(any(unix, test))]
    pub(crate) fn from_u64s(volume: u64, file: u64) -> Self {
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&file.to_ne_bytes());
        Self {
            volume,
            file: bytes,
        }
    }

    #[cfg(windows)]
    pub(crate) fn from_windows(volume: u64, file: [u8; 16]) -> Self {
        Self { volume, file }
    }
}

/// A file whose destination rename occurred, with the still-open file handle.
#[derive(Debug)]
pub struct PublishedPrivateFile {
    name: OsString,
    identity: PrivateFileIdentity,
    file: File,
}

impl PublishedPrivateFile {
    /// Return the exact destination name supplied to publication.
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    /// Return the identity read from the open file handle.
    pub fn identity(&self) -> PrivateFileIdentity {
        self.identity
    }

    /// Return the file handle that crossed the rename.
    pub fn as_file(&self) -> &File {
        &self.file
    }
}

/// The exact publication checkpoint that failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrivatePublicationStage {
    /// The requested destination was not a safe native single-component name.
    ValidateDestination,
    /// The retained directory was no longer bound to its original names.
    VerifyOriginBinding,
    /// The reservation name no longer referred to its open file handle.
    ValidateReservation,
    /// Flushing the reservation before rename failed.
    FlushBeforeRename,
    /// The destination rename failed, so no publication is known.
    Rename,
    /// Flushing the already-renamed file handle failed.
    FlushAfterRename,
    /// The destination name did not resolve to the renamed open file.
    ValidatePublishedDestination,
    /// A binding acknowledgement after rename failed.
    VerifyPublishedBinding,
    /// Syncing the retained directory failed after rename.
    SyncDirectory,
}

/// A publication failure with the rename fact and cleanup failure kept separate.
#[derive(Debug)]
pub struct PrivatePublicationFailure {
    stage: PrivatePublicationStage,
    source: io::Error,
    published: Option<PublishedPrivateFile>,
    cleanup: Option<io::Error>,
}

impl PrivatePublicationFailure {
    /// Return the checkpoint whose primary operation failed.
    pub fn stage(&self) -> PrivatePublicationStage {
        self.stage
    }

    /// Return the published file when the rename already occurred.
    pub fn published(&self) -> Option<&PublishedPrivateFile> {
        self.published.as_ref()
    }

    /// Return the primary failure.
    pub fn source_error(&self) -> &io::Error {
        &self.source
    }

    /// Return an independent origin-reservation cleanup failure.
    pub fn cleanup_error(&self) -> Option<&io::Error> {
        self.cleanup.as_ref()
    }

    /// Consume the failure without losing published-file ownership.
    pub fn into_parts(
        self,
    ) -> (
        PrivatePublicationStage,
        io::Error,
        Option<PublishedPrivateFile>,
        Option<io::Error>,
    ) {
        (self.stage, self.source, self.published, self.cleanup)
    }
}

impl fmt::Display for PrivatePublicationFailure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "private publication failed at {:?}: {}",
            self.stage, self.source
        )?;
        if let Some(cleanup) = &self.cleanup {
            write!(output, "; reservation cleanup also failed: {cleanup}")?;
        }
        Ok(())
    }
}

impl Error for PrivatePublicationFailure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// An origin-bound private temporary file.
pub struct PrivateDirectoryTempFile<'directory> {
    directory: &'directory PrivateDirectory,
    file: Option<File>,
    authority: Option<File>,
    name: OsString,
    cleanup_required: bool,
}

impl PrivateDirectoryTempFile<'_> {
    /// Return the reservation's native name.
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    /// Borrow the reserved file.
    pub fn as_file(&self) -> &File {
        self.file.as_ref().expect("temporary file is open")
    }

    /// Mutably borrow the writable payload.
    ///
    /// The shared publication owner validates that this file still identifies
    /// the original reservation before flushing or renaming. Integration tests
    /// `publish_new_refuses_foreign_writable_payload_before_effect` and
    /// `replacement_refuses_foreign_writable_payload_before_effect` cover refusal;
    /// `same_original_writable_clone_remains_accepted_for_both_operations`
    /// covers valid writable clones.
    pub fn as_file_mut(&mut self) -> &mut File {
        self.file.as_mut().expect("temporary file is open")
    }

    /// Remove this reservation through its originating directory authority.
    pub fn discard(mut self) -> io::Result<()> {
        let result = self.remove_reserved();
        if result.is_ok() {
            self.cleanup_required = false;
        }
        result
    }

    /// Publish beneath the originating directory without replacing a name.
    ///
    /// Rename success immediately disarms reservation cleanup. Any later error
    /// retains a [`PublishedPrivateFile`] so callers can reconcile the external
    /// effect without blindly reusing a sequence or filename.
    pub fn publish_new(
        self,
        destination: &OsStr,
    ) -> Result<PublishedPrivateFile, PrivatePublicationFailure> {
        self.publish(destination, PublicationKind::New, acknowledge_in_directory)
    }

    /// Atomically replace one name in the originating retained directory.
    ///
    /// Rename success disarms reservation cleanup. The returned handle retains
    /// the published identity even when a later acknowledgement step fails.
    /// Windows flushes the file but has no directory-fsync guarantee.
    pub fn replace(
        self,
        destination: &OsStr,
    ) -> Result<PublishedPrivateFile, PrivatePublicationFailure> {
        self.publish(
            destination,
            PublicationKind::Replace,
            acknowledge_in_directory,
        )
    }

    fn publish(
        mut self,
        destination: &OsStr,
        kind: PublicationKind,
        acknowledge: impl FnOnce(
            PublishedPrivateFile,
            &Self,
        ) -> Result<PublishedPrivateFile, PrivatePublicationFailure>,
    ) -> Result<PublishedPrivateFile, PrivatePublicationFailure> {
        if let Err(error) = validate_name(destination) {
            return Err(self.fail_before(PrivatePublicationStage::ValidateDestination, error));
        }
        if let Err(error) = self.directory.verify_binding() {
            return Err(self.fail_before(PrivatePublicationStage::VerifyOriginBinding, error));
        }
        let file = self.file.as_ref().expect("temporary file is open");
        let authority = self
            .authority
            .as_ref()
            .expect("reservation authority is open");
        match self.directory.named_file_is(&self.name, authority) {
            Ok(true) => {}
            Ok(false) => {
                return Err(
                    self.fail_before(PrivatePublicationStage::ValidateReservation, unsafe_file())
                );
            }
            Err(error) => {
                return Err(self.fail_before(PrivatePublicationStage::ValidateReservation, error));
            }
        }
        let identity = match self.directory.inner.file_identity(authority) {
            Ok(identity) => identity,
            Err(error) => {
                return Err(self.fail_before(PrivatePublicationStage::ValidateReservation, error));
            }
        };
        match self.directory.inner.file_identity(file) {
            Ok(payload_identity) if payload_identity == identity => {}
            Ok(_) => {
                return Err(
                    self.fail_before(PrivatePublicationStage::ValidateReservation, unsafe_file())
                );
            }
            Err(error) => {
                return Err(self.fail_before(PrivatePublicationStage::ValidateReservation, error));
            }
        }
        if let Err(error) = file.sync_all() {
            return Err(self.fail_before(PrivatePublicationStage::FlushBeforeRename, error));
        }
        let renamed = match kind {
            PublicationKind::New => {
                self.directory
                    .inner
                    .publish_new(&self.name, destination, authority)
            }
            PublicationKind::Replace => {
                self.directory
                    .inner
                    .replace(&self.name, destination, authority)
            }
        };
        if let Err(error) = renamed {
            return Err(self.fail_before(PrivatePublicationStage::Rename, error));
        }

        // The name now belongs to the destination. Cleanup must never delete a
        // published record, including when an acknowledgement check below fails.
        self.cleanup_required = false;
        let published = PublishedPrivateFile {
            name: destination.to_owned(),
            identity,
            file: self.file.take().expect("temporary file is open"),
        };

        acknowledge(published, &self)
    }

    fn fail_before(
        &mut self,
        stage: PrivatePublicationStage,
        source: io::Error,
    ) -> PrivatePublicationFailure {
        let cleanup = match self.remove_reserved() {
            Ok(()) => {
                self.cleanup_required = false;
                None
            }
            Err(error) => Some(error),
        };
        PrivatePublicationFailure {
            stage,
            source,
            published: None,
            cleanup,
        }
    }

    fn remove_reserved(&self) -> io::Result<()> {
        self.directory
            .inner
            .remove_reserved(&self.name, self.authority.as_ref().ok_or_else(unsafe_file)?)
    }
}

impl Drop for PrivateDirectoryTempFile<'_> {
    fn drop(&mut self) {
        if self.cleanup_required {
            // Drop is best-effort and makes no cleanup-success claim.
            let _ = self.remove_reserved();
        }
    }
}

enum PublicationKind {
    New,
    Replace,
}

fn acknowledge_in_directory(
    published: PublishedPrivateFile,
    reservation: &PrivateDirectoryTempFile<'_>,
) -> Result<PublishedPrivateFile, PrivatePublicationFailure> {
    let directory = reservation.directory;
    acknowledge_publication(
        published,
        |published| published.file.sync_all(),
        |published| match directory
            .inner
            .named_file_is(&published.name, &published.file)?
        {
            true => Ok(()),
            false => Err(unsafe_file()),
        },
        || directory.verify_binding(),
        || directory.inner.sync(),
        || directory.verify_binding(),
    )
}

fn fail_after(
    stage: PrivatePublicationStage,
    source: io::Error,
    published: PublishedPrivateFile,
) -> PrivatePublicationFailure {
    PrivatePublicationFailure {
        stage,
        source,
        published: Some(published),
        cleanup: None,
    }
}

fn acknowledge_publication(
    published: PublishedPrivateFile,
    flush: impl FnOnce(&PublishedPrivateFile) -> io::Result<()>,
    validate_destination: impl FnOnce(&PublishedPrivateFile) -> io::Result<()>,
    verify_binding: impl FnOnce() -> io::Result<()>,
    sync_directory: impl FnOnce() -> io::Result<()>,
    verify_synced_binding: impl FnOnce() -> io::Result<()>,
) -> Result<PublishedPrivateFile, PrivatePublicationFailure> {
    if let Err(error) = flush(&published) {
        return Err(fail_after(
            PrivatePublicationStage::FlushAfterRename,
            error,
            published,
        ));
    }
    if let Err(error) = validate_destination(&published) {
        return Err(fail_after(
            PrivatePublicationStage::ValidatePublishedDestination,
            error,
            published,
        ));
    }
    if let Err(error) = verify_binding() {
        return Err(fail_after(
            PrivatePublicationStage::VerifyPublishedBinding,
            error,
            published,
        ));
    }
    if let Err(error) = sync_directory() {
        return Err(fail_after(
            PrivatePublicationStage::SyncDirectory,
            error,
            published,
        ));
    }
    if let Err(error) = verify_synced_binding() {
        return Err(fail_after(
            PrivatePublicationStage::VerifyPublishedBinding,
            error,
            published,
        ));
    }
    Ok(published)
}

pub(crate) fn validate_name(name: &OsStr) -> io::Result<()> {
    let path = Path::new(name);
    let mut components = path.components();
    if matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none()
    {
        platform::validate_native_name(name)
    } else {
        Err(unsafe_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        panic::AssertUnwindSafe,
    };
    use tempfile::TempDir;

    #[test]
    fn reopening_failure_retains_primary_and_reservation_cleanup_causes() {
        let error = PrivateReservationReopenFailure::wrap(
            io::Error::from(io::ErrorKind::NotFound),
            Some(io::Error::from(io::ErrorKind::PermissionDenied)),
        );
        let facts = error
            .get_ref()
            .unwrap()
            .downcast_ref::<PrivateReservationReopenFailure>()
            .unwrap();
        assert_eq!(facts.source_error().kind(), io::ErrorKind::NotFound);
        assert_eq!(
            facts.cleanup_error().unwrap().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn wrapping_a_reopen_failure_keeps_unsafe_storage_distinct_from_replacement_only() {
        let replaced = PrivateReservationReopenFailure::wrap(crate::replaced_file(), None);
        assert!(crate::is_replaced_file(&replaced));
        assert!(crate::is_unsafe_file(&replaced));
        let compound = PrivateReservationReopenFailure::wrap(
            crate::replaced_file(),
            Some(io::Error::from(io::ErrorKind::NotFound)),
        );
        assert!(!crate::is_replaced_file(&compound));
        assert!(crate::is_unsafe_file(&compound));
        let unsafe_cleanup = PrivateReservationReopenFailure::wrap(
            io::Error::from(io::ErrorKind::NotFound),
            Some(crate::unsafe_file()),
        );
        assert!(crate::is_unsafe_file(&unsafe_cleanup));
        assert!(!crate::is_replaced_file(&unsafe_cleanup));
        #[cfg(unix)]
        assert!(crate::is_unsafe_file(
            &PrivateReservationReopenFailure::wrap(io::Error::from_raw_os_error(libc::ELOOP), None,)
        ));
    }

    #[derive(Clone, Copy, Eq, PartialEq)]
    enum AcknowledgementCheckpoint {
        Flush,
        ValidateDestination,
        VerifyBinding,
        SyncDirectory,
        VerifySyncedBinding,
    }

    fn injected(
        checkpoint: AcknowledgementCheckpoint,
        failing: AcknowledgementCheckpoint,
    ) -> io::Result<()> {
        if checkpoint == failing {
            Err(io::Error::other("injected acknowledgement failure"))
        } else {
            Ok(())
        }
    }

    fn published_fixture() -> PublishedPrivateFile {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("published");
        std::fs::write(&path, b"published bytes").unwrap();
        PublishedPrivateFile {
            name: OsString::from("record"),
            identity: PrivateFileIdentity::from_u64s(1, 2),
            file: File::open(path).unwrap(),
        }
    }

    #[test]
    fn every_post_rename_failure_retains_name_identity_and_open_handle_without_cleanup() {
        for (checkpoint, expected_stage) in [
            (
                AcknowledgementCheckpoint::Flush,
                PrivatePublicationStage::FlushAfterRename,
            ),
            (
                AcknowledgementCheckpoint::ValidateDestination,
                PrivatePublicationStage::ValidatePublishedDestination,
            ),
            (
                AcknowledgementCheckpoint::VerifyBinding,
                PrivatePublicationStage::VerifyPublishedBinding,
            ),
            (
                AcknowledgementCheckpoint::SyncDirectory,
                PrivatePublicationStage::SyncDirectory,
            ),
            (
                AcknowledgementCheckpoint::VerifySyncedBinding,
                PrivatePublicationStage::VerifyPublishedBinding,
            ),
        ] {
            let failure = acknowledge_publication(
                published_fixture(),
                |_| injected(AcknowledgementCheckpoint::Flush, checkpoint),
                |_| injected(AcknowledgementCheckpoint::ValidateDestination, checkpoint),
                || injected(AcknowledgementCheckpoint::VerifyBinding, checkpoint),
                || injected(AcknowledgementCheckpoint::SyncDirectory, checkpoint),
                || injected(AcknowledgementCheckpoint::VerifySyncedBinding, checkpoint),
            )
            .unwrap_err();

            assert_eq!(failure.stage(), expected_stage);
            assert_eq!(
                failure.source_error().to_string(),
                "injected acknowledgement failure"
            );
            assert!(failure.cleanup_error().is_none());
            let published = failure.published().expect("rename fact is retained");
            assert_eq!(published.name(), OsStr::new("record"));
            assert_eq!(published.identity(), PrivateFileIdentity::from_u64s(1, 2));
            assert!(published.as_file().metadata().unwrap().is_file());
        }
    }
    fn native_fixture() -> (TempDir, PrivateDirectory) {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("root");
        crate::create_directory(&root).unwrap();
        crate::create_private_directory_tree_beneath(&root, Path::new("records")).unwrap();
        let directory = PrivateDirectory::open_beneath(&root, Path::new("records")).unwrap();
        (temporary, directory)
    }

    #[test]
    fn native_replacement_failed_acknowledgement_retains_published_identity() {
        for kind in [PublicationKind::New, PublicationKind::Replace] {
            let (_temporary, directory) = native_fixture();
            if matches!(kind, PublicationKind::Replace) {
                let mut old = directory
                    .open_file(OsStr::new("record"), OpenMode::CreateNew)
                    .unwrap();
                old.write_all(b"old").unwrap();
            }
            let mut reservation = directory.reserve_temp().unwrap();
            reservation.as_file_mut().write_all(b"new").unwrap();
            let identity = directory
                .inner
                .file_identity(reservation.authority.as_ref().unwrap())
                .unwrap();
            let failure = reservation
                .publish(OsStr::new("record"), kind, |published, reservation| {
                    assert!(
                        !reservation.cleanup_required,
                        "rename disarms origin cleanup before acknowledgement"
                    );
                    let directory = reservation.directory;
                    assert_eq!(published.identity(), identity);
                    assert!(directory
                        .named_file_is(published.name(), published.as_file())
                        .unwrap());
                    Err(fail_after(
                        PrivatePublicationStage::VerifyPublishedBinding,
                        io::Error::other("lost acknowledgement"),
                        published,
                    ))
                })
                .unwrap_err();
            assert_eq!(
                failure.stage(),
                PrivatePublicationStage::VerifyPublishedBinding
            );
            assert!(failure.cleanup_error().is_none());
            assert_eq!(failure.published().unwrap().identity(), identity);
            drop(failure);
            let mut bytes = Vec::new();
            directory
                .open_file(OsStr::new("record"), OpenMode::Read)
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            assert_eq!(bytes, b"new");
            assert_eq!(directory.entries().unwrap().count(), 1);
        }
    }

    #[test]
    fn native_publication_panic_after_rename_keeps_destination() {
        for kind in [PublicationKind::New, PublicationKind::Replace] {
            let (_temporary, directory) = native_fixture();
            if matches!(kind, PublicationKind::Replace) {
                drop(
                    directory
                        .open_file(OsStr::new("record"), OpenMode::CreateNew)
                        .unwrap(),
                );
            }
            let mut reservation = directory.reserve_temp().unwrap();
            reservation.as_file_mut().write_all(b"new").unwrap();
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                reservation.publish(OsStr::new("record"), kind, |_, _| panic!("caller lost"))
            }));
            assert!(result.is_err());
            let mut bytes = Vec::new();
            directory
                .open_file(OsStr::new("record"), OpenMode::Read)
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            assert_eq!(bytes, b"new");
            assert_eq!(directory.entries().unwrap().count(), 1);
        }
    }
}
