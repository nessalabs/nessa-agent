use crate::{platform, temporary_name, unsafe_file, OpenMode};
use std::{
    error::Error,
    ffi::{OsStr, OsString},
    fmt,
    fs::File,
    io,
    path::Path,
};

pub struct PrivateDirectory {
    inner: platform::RetainedDirectory,
}

impl PrivateDirectory {
    pub fn open_root(root: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_root(root)?,
        })
    }

    #[cfg(unix)]
    pub fn open_shared_root(root: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_shared_root(root)?,
        })
    }

    pub fn open_directory(&self, name: &OsStr) -> io::Result<Self> {
        validate_name(name)?;
        let name = Path::new(name).file_name().ok_or_else(unsafe_file)?;
        Ok(Self {
            inner: self.inner.open_directory(name)?,
        })
    }

    #[cfg(unix)]
    pub fn create_path(private_root: &Path, directory: &Path) -> io::Result<Self> {
        let inner = platform::create_private_directory_path_and_then(directory, || {
            platform::RetainedDirectory::open_path(private_root, directory)
        })?;
        Ok(Self { inner })
    }

    #[cfg(unix)]
    pub fn open_path(private_root: &Path, directory: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_path(private_root, directory)?,
        })
    }

    #[cfg(unix)]
    pub fn open_shared_path(directory: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_shared_path(directory)?,
        })
    }

    pub fn open_beneath(root: &Path, directory: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: platform::RetainedDirectory::open_beneath(root, directory)?,
        })
    }

    pub fn entries(&self) -> io::Result<PrivateDirectoryEntries> {
        Ok(PrivateDirectoryEntries {
            inner: self.inner.entries()?,
        })
    }

    pub fn open_file(&self, name: &OsStr, mode: OpenMode) -> io::Result<File> {
        validate_name(name)?;
        self.inner.open_file(name, mode)
    }

    pub fn named_file_is(&self, name: &OsStr, file: &File) -> io::Result<bool> {
        validate_name(name)?;
        self.verify_binding()?;
        let matches = self.inner.named_file_is(name, file)?;
        self.verify_binding()?;
        Ok(matches)
    }

    pub fn remove_file(&self, name: &OsStr, file: &File) -> io::Result<()> {
        validate_name(name)?;
        self.verify_binding()?;
        self.inner.remove_file(name, file)?;
        self.verify_binding()
    }

    pub fn verify_binding(&self) -> io::Result<()> {
        self.inner.verify_binding()
    }

    pub fn sync(&self) -> io::Result<()> {
        self.verify_binding()?;
        self.inner.sync()?;
        self.verify_binding()
    }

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrivateFileType {
    RegularFile,
    Directory,
    Symlink,
    Other,
}

#[derive(Debug)]
pub struct PrivateDirectoryEntry {
    name: OsString,
    file_type: PrivateFileType,
}

impl PrivateDirectoryEntry {
    pub(crate) fn new(name: OsString, file_type: PrivateFileType) -> Self {
        Self { name, file_type }
    }

    pub fn name(&self) -> &OsStr {
        &self.name
    }

    pub fn file_type(&self) -> PrivateFileType {
        self.file_type
    }
}

pub struct PrivateDirectoryEntries {
    inner: platform::RetainedDirectoryEntries,
}

impl Iterator for PrivateDirectoryEntries {
    type Item = io::Result<PrivateDirectoryEntry>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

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

#[derive(Debug)]
pub struct PublishedPrivateFile {
    name: OsString,
    identity: PrivateFileIdentity,
    file: File,
}

impl PublishedPrivateFile {
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    pub fn identity(&self) -> PrivateFileIdentity {
        self.identity
    }

    pub fn as_file(&self) -> &File {
        &self.file
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrivatePublicationStage {
    ValidateDestination,
    VerifyOriginBinding,
    ValidateReservation,
    FlushBeforeRename,
    Rename,
    FlushAfterRename,
    ValidatePublishedDestination,
    VerifyPublishedBinding,
    SyncDirectory,
}

#[derive(Debug)]
pub struct PrivatePublicationFailure {
    stage: PrivatePublicationStage,
    source: io::Error,
    published: Option<PublishedPrivateFile>,
    cleanup: Option<io::Error>,
}

impl PrivatePublicationFailure {
    pub fn stage(&self) -> PrivatePublicationStage {
        self.stage
    }

    pub fn published(&self) -> Option<&PublishedPrivateFile> {
        self.published.as_ref()
    }

    pub fn source_error(&self) -> &io::Error {
        &self.source
    }

    pub fn cleanup_error(&self) -> Option<&io::Error> {
        self.cleanup.as_ref()
    }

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

pub struct PrivateDirectoryTempFile<'directory> {
    directory: &'directory PrivateDirectory,
    file: Option<File>,
    authority: Option<File>,
    name: OsString,
    cleanup_required: bool,
}

impl PrivateDirectoryTempFile<'_> {
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    pub fn as_file(&self) -> &File {
        self.file.as_ref().expect("temporary file is open")
    }

    pub fn as_file_mut(&mut self) -> &mut File {
        self.file.as_mut().expect("temporary file is open")
    }

    pub fn discard(mut self) -> io::Result<()> {
        let result = self.remove_reserved();
        if result.is_ok() {
            self.cleanup_required = false;
        }
        result
    }

    pub fn publish_new(
        self,
        destination: &OsStr,
    ) -> Result<PublishedPrivateFile, PrivatePublicationFailure> {
        self.publish(destination, PublicationKind::New, acknowledge_in_directory)
    }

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
