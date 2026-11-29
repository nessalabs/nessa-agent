use std::{
    ffi::{CStr, CString, OsStr, OsString},
    fs::{self, File, Metadata, OpenOptions},
    io,
    mem::MaybeUninit,
    os::{
        fd::{AsRawFd, FromRawFd, IntoRawFd, RawFd},
        unix::{
            ffi::{OsStrExt, OsStringExt},
            fs::{MetadataExt, OpenOptionsExt},
        },
    },
    path::{Component, Path, PathBuf},
    ptr::NonNull,
};

use nessa_local_storage::verify_directory;
use objc2::rc::{autoreleasepool, Retained};
use objc2_foundation::{NSFileManager, NSURL};
use serde::Serialize;

use crate::launch::requires_macos_install;

pub(crate) const APP_INSTALL_DESTINATION: &str = "/Applications/Nessa.app";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallCopyError {
    Existing,
    Failed,
    Uncertain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct FileIdentity {
    dev: u64,
    inode: u64,
}

impl From<&Metadata> for FileIdentity {
    fn from(metadata: &Metadata) -> Self {
        Self {
            dev: metadata.dev(),
            inode: metadata.ino(),
        }
    }
}

#[derive(Debug, Serialize)]
struct LocatedFile {
    path: PathBuf,
    #[serde(flatten)]
    file: FileIdentity,
}

#[derive(Debug, Serialize)]
pub(crate) struct InstallSourceIdentity {
    executable: LocatedFile,
    bundle: LocatedFile,
}

#[derive(Debug)]
pub(crate) struct InstallSource {
    identity: InstallSourceIdentity,
    executable: File,
    bundle: File,
}

impl InstallSource {
    pub(crate) fn capture(executable: &Path) -> Result<Self, InstallCopyError> {
        let executable = fs::canonicalize(executable).map_err(|_| InstallCopyError::Failed)?;
        if !requires_macos_install(&executable) {
            return Err(InstallCopyError::Failed);
        }
        Self::capture_bound(executable, read_only_volume).map_err(|_| InstallCopyError::Failed)
    }

    fn capture_bound(
        path: PathBuf,
        read_only: impl Fn(&File) -> io::Result<bool>,
    ) -> Result<Self, CopyCause> {
        let bundle_path = bundle_containing(&path).ok_or(CopyCause::InvalidSource)?;
        let bundle = open_directory(bundle_path).map_err(|error| CopyStep::Source.io(error))?;
        let executable = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .map_err(|error| CopyStep::Source.io(error))?;
        let identity = InstallSourceIdentity {
            bundle: LocatedFile {
                file: FileIdentity::from(
                    &bundle
                        .metadata()
                        .map_err(|error| CopyStep::Source.io(error))?,
                ),
                path: bundle_path.to_owned(),
            },
            executable: LocatedFile {
                file: FileIdentity::from(
                    &executable
                        .metadata()
                        .map_err(|error| CopyStep::Source.io(error))?,
                ),
                path,
            },
        };
        let source = Self {
            identity,
            executable,
            bundle,
        };
        source.verify(read_only)?;
        Ok(source)
    }

    pub(crate) fn identity(&self) -> &InstallSourceIdentity {
        &self.identity
    }

    pub(crate) fn copy_to_applications(&self) -> InstallCopyReport {
        match user_temp_directory() {
            Ok(temp_root) => copy_bundle(
                self,
                &temp_root,
                Path::new(APP_INSTALL_DESTINATION),
                read_only_volume,
                foundation_copy,
                AttemptDirectory::publish,
            ),
            Err(error) => InstallCopyReport {
                copy: CopyOutcome::Failed(CopyStep::Staging.io(error)),
                cleanup: CleanupOutcome::NotNeeded,
            },
        }
    }

    fn verify(&self, read_only: impl Fn(&File) -> io::Result<bool>) -> Result<(), CopyCause> {
        let InstallSourceIdentity { executable, bundle } = &self.identity;
        if bundle_containing(&executable.path) != Some(bundle.path.as_path()) {
            return Err(CopyCause::SourceChanged);
        }
        for (identity, retained) in [(bundle, &self.bundle), (executable, &self.executable)] {
            let named =
                fs::symlink_metadata(&identity.path).map_err(|error| CopyStep::Source.io(error))?;
            if FileIdentity::from(&named) != identity.file {
                return Err(CopyCause::SourceChanged);
            }
            if !read_only(retained).map_err(|error| CopyStep::Source.io(error))? {
                return Err(CopyCause::WritableSource);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct InstallCopyReport {
    copy: CopyOutcome,
    cleanup: CleanupOutcome,
}

impl InstallCopyReport {
    pub(crate) fn result(&self) -> Result<(), InstallCopyError> {
        if matches!(
            self.cleanup,
            CleanupOutcome::NotConfirmed(_) | CleanupOutcome::Unknown
        ) {
            return Err(InstallCopyError::Uncertain);
        }
        match self.copy {
            CopyOutcome::Published => Ok(()),
            CopyOutcome::Existing(_) => Err(InstallCopyError::Existing),
            CopyOutcome::Failed(_) => Err(InstallCopyError::Failed),
            CopyOutcome::Uncertain(_) => Err(InstallCopyError::Uncertain),
        }
    }

    pub(crate) fn uncertain() -> Self {
        Self {
            copy: CopyOutcome::Uncertain(CopyCause::EffectUnknown),
            cleanup: CleanupOutcome::Unknown,
        }
    }

    pub(crate) fn into_diagnostic(mut self) -> Self {
        match &mut self.copy {
            CopyOutcome::Existing(cause)
            | CopyOutcome::Failed(cause)
            | CopyOutcome::Uncertain(cause) => cause.redact_detail(),
            CopyOutcome::Published => {}
        }
        if let CleanupOutcome::NotConfirmed(cause) = &mut self.cleanup {
            cause.redact_detail();
        }
        self
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "cause", rename_all = "kebab-case")]
enum CopyOutcome {
    Published,
    Existing(CopyCause),
    Failed(CopyCause),
    Uncertain(CopyCause),
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "cause", rename_all = "kebab-case")]
enum CleanupOutcome {
    NotNeeded,
    Removed,
    NotConfirmed(CopyCause),
    Unknown,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum CopyCause {
    InvalidSource,
    SourceChanged,
    WritableSource,
    InvalidDestination,
    DestinationOccupied,
    DifferentFilesystem,
    StagingChanged,
    InvalidStagedBundle,
    DestinationChanged,
    InvalidCopyPath,
    Foundation {
        domain: String,
        code: isize,
    },
    Io {
        step: CopyStep,
        error_kind: String,
        os_error: Option<i32>,
        detail: Option<String>,
    },
    EffectUnknown,
}

impl CopyCause {
    fn redact_detail(&mut self) {
        if let Self::Io { detail, .. } = self {
            *detail = None;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum CopyStep {
    Source,
    Destination,
    Staging,
    Publish,
    VerifyPublication,
    Cleanup,
}

impl CopyStep {
    fn io(self, error: io::Error) -> CopyCause {
        CopyCause::Io {
            step: self,
            error_kind: format!("{:?}", error.kind()),
            os_error: error.raw_os_error(),
            detail: error.get_ref().map(ToString::to_string),
        }
    }
}

fn copy_bundle(
    source: &InstallSource,
    temp_root: &Path,
    destination: &Path,
    read_only: impl Fn(&File) -> io::Result<bool>,
    copy: impl FnOnce(&Path, &Path) -> Result<(), CopyCause>,
    publish: impl FnOnce(&AttemptDirectory, &Path, &Path) -> io::Result<()>,
) -> InstallCopyReport {
    let name = match prepare_destination(temp_root, destination) {
        Ok(name) => name,
        Err(copy) => {
            return InstallCopyReport {
                copy,
                cleanup: CleanupOutcome::NotNeeded,
            }
        }
    };
    let attempt = match AttemptDirectory::create(temp_root) {
        Ok(attempt) => attempt,
        Err((error, cleanup)) => {
            return InstallCopyReport {
                copy: CopyOutcome::Failed(CopyStep::Staging.io(error)),
                cleanup,
            }
        }
    };
    let copy = copy_into_attempt(
        source,
        &attempt,
        &attempt.path.join(name),
        destination,
        read_only,
        copy,
        publish,
    )
    .err()
    .unwrap_or(CopyOutcome::Published);
    let cleanup = attempt.finish();
    InstallCopyReport { copy, cleanup }
}

impl From<CopyCause> for CopyOutcome {
    fn from(cause: CopyCause) -> Self {
        Self::Failed(cause)
    }
}

fn prepare_destination<'a>(
    temp_root: &Path,
    destination: &'a Path,
) -> Result<&'a OsStr, CopyOutcome> {
    let applications = destination.parent().ok_or(CopyCause::InvalidDestination)?;
    let name = destination
        .file_name()
        .ok_or(CopyCause::InvalidDestination)?;
    let applications_meta =
        fs::symlink_metadata(applications).map_err(|error| CopyStep::Destination.io(error))?;
    if !applications_meta.is_dir() {
        return Err(CopyCause::InvalidDestination.into());
    }
    match fs::symlink_metadata(destination) {
        Ok(_) => return Err(CopyOutcome::Existing(CopyCause::DestinationOccupied)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(CopyStep::Destination.io(error).into()),
    }
    verify_directory(temp_root).map_err(|error| CopyStep::Staging.io(error))?;
    if fs::metadata(temp_root)
        .map_err(|error| CopyStep::Staging.io(error))?
        .dev()
        != applications_meta.dev()
    {
        return Err(CopyCause::DifferentFilesystem.into());
    }

    Ok(name)
}

fn copy_into_attempt(
    source: &InstallSource,
    attempt: &AttemptDirectory,
    staged: &Path,
    destination: &Path,
    read_only: impl Fn(&File) -> io::Result<bool>,
    copy: impl FnOnce(&Path, &Path) -> Result<(), CopyCause>,
    publish: impl FnOnce(&AttemptDirectory, &Path, &Path) -> io::Result<()>,
) -> Result<(), CopyOutcome> {
    attempt.verify_binding(CopyStep::Staging)?;
    source.verify(&read_only)?;
    copy(&source.identity.bundle.path, staged)?;
    source.verify(&read_only)?;
    attempt.verify_binding(CopyStep::Staging)?;
    let executable_in_bundle = source
        .identity
        .executable
        .path
        .strip_prefix(&source.identity.bundle.path)
        .map_err(|_| CopyCause::InvalidSource)?;
    if bundle_containing(&staged.join(executable_in_bundle)) != Some(staged) {
        return Err(CopyCause::InvalidStagedBundle.into());
    }
    let name = staged.file_name().ok_or(CopyCause::InvalidStagedBundle)?;
    let staged_name = path_bytes(Path::new(name)).map_err(|error| CopyStep::Staging.io(error))?;
    let staged_directory = open_directory_at(attempt.directory.as_raw_fd(), &staged_name)
        .map_err(|error| CopyStep::Staging.io(error))?;
    let staged_meta = staged_directory
        .metadata()
        .map_err(|error| CopyStep::Staging.io(error))?;
    match publish(attempt, staged, destination) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(CopyOutcome::Existing(CopyStep::Publish.io(error)));
        }
        Err(error) if error.raw_os_error() == Some(libc::EIO) => {
            return Err(CopyOutcome::Uncertain(CopyStep::Publish.io(error)));
        }
        Err(error) => return Err(CopyStep::Publish.io(error).into()),
    }
    let installed = fs::symlink_metadata(destination)
        .map_err(|error| CopyOutcome::Uncertain(CopyStep::VerifyPublication.io(error)))?;
    if !installed.is_dir() || FileIdentity::from(&installed) != FileIdentity::from(&staged_meta) {
        return Err(CopyOutcome::Uncertain(CopyCause::DestinationChanged));
    }
    Ok(())
}

fn bundle_containing(executable: &Path) -> Option<&Path> {
    if !executable.is_absolute()
        || executable
            .components()
            .any(|component| component == Component::ParentDir)
    {
        return None;
    }
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    if macos.file_name()? != "MacOS"
        || contents.file_name()? != "Contents"
        || bundle.extension()? != "app"
    {
        return None;
    }
    for directory in [bundle, contents, macos] {
        if !fs::symlink_metadata(directory).ok()?.is_dir() {
            return None;
        }
    }
    let metadata = fs::symlink_metadata(executable).ok()?;
    (metadata.is_file() && metadata.mode() & 0o111 != 0).then_some(bundle)
}

fn user_temp_directory() -> io::Result<PathBuf> {
    let mut bytes = vec![0u8; libc::PATH_MAX as usize + 1];
    let size = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if size <= 1 || size > bytes.len() || bytes[size - 1] != 0 {
        return Err(io::Error::other(
            "Darwin did not supply a private temporary directory",
        ));
    }
    bytes.truncate(size - 1);
    let path = PathBuf::from(OsString::from_vec(bytes));
    if !path.is_absolute() {
        return Err(io::Error::other(
            "Darwin supplied a relative temporary directory",
        ));
    }
    fs::canonicalize(path)
}

fn read_only_volume(file: &File) -> io::Result<bool> {
    let mut metadata = MaybeUninit::<libc::statfs>::uninit();
    if unsafe { libc::fstatfs(file.as_raw_fd(), metadata.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { metadata.assume_init() }.f_flags & libc::MNT_RDONLY as u32 != 0)
}

struct AttemptDirectory {
    path: PathBuf,
    directory: File,
    clean_on_drop: bool,
}

impl AttemptDirectory {
    fn create(root: &Path) -> Result<Self, (io::Error, CleanupOutcome)> {
        let path =
            make_attempt_directory(root).map_err(|error| (error, CleanupOutcome::NotNeeded))?;
        let directory = open_directory(&path).map_err(|error| (error, CleanupOutcome::Unknown))?;
        Ok(Self {
            path,
            directory,
            clean_on_drop: true,
        })
    }

    fn verify_binding(&self, step: CopyStep) -> Result<(), CopyCause> {
        let held = self.directory.metadata().map_err(|error| step.io(error))?;
        let named = fs::symlink_metadata(&self.path).map_err(|error| step.io(error))?;
        if !named.is_dir() || FileIdentity::from(&held) != FileIdentity::from(&named) {
            return Err(CopyCause::StagingChanged);
        }
        Ok(())
    }

    fn publish(&self, staged: &Path, destination: &Path) -> io::Result<()> {
        let name = staged.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let name = path_bytes(Path::new(name))?;
        let destination = path_bytes(destination)?;
        if unsafe {
            libc::renameatx_np(
                self.directory.as_raw_fd(),
                name.as_ptr(),
                libc::AT_FDCWD,
                destination.as_ptr(),
                libc::RENAME_EXCL,
            )
        } != 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn cleanup(&self) -> Result<(), CopyCause> {
        self.verify_binding(CopyStep::Cleanup)?;
        remove_contents(self.directory.as_raw_fd()).map_err(|error| CopyStep::Cleanup.io(error))?;
        self.verify_binding(CopyStep::Cleanup)?;
        fs::remove_dir(&self.path).map_err(|error| CopyStep::Cleanup.io(error))
    }

    fn finish(mut self) -> CleanupOutcome {
        let cleanup = self.cleanup();
        self.clean_on_drop = false;
        match cleanup {
            Ok(()) => CleanupOutcome::Removed,
            Err(cause) => CleanupOutcome::NotConfirmed(cause),
        }
    }
}

impl Drop for AttemptDirectory {
    fn drop(&mut self) {
        if self.clean_on_drop {
            let _ = self.cleanup();
        }
    }
}

fn open_directory(path: &Path) -> io::Result<File> {
    open_directory_at(libc::AT_FDCWD, &path_bytes(path)?)
}

fn open_directory_at(parent: RawFd, name: &CStr) -> io::Result<File> {
    let fd = unsafe {
        libc::openat(
            parent,
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}

fn remove_contents(parent: RawFd) -> io::Result<()> {
    for name in DirectoryStream::names(parent)? {
        let flags = match open_directory_at(parent, &name) {
            Ok(child) => {
                remove_contents(child.as_raw_fd())?;
                libc::AT_REMOVEDIR
            }
            Err(error) if matches!(error.raw_os_error(), Some(libc::ENOTDIR | libc::ELOOP)) => 0,
            Err(error) => return Err(error),
        };
        if unsafe { libc::unlinkat(parent, name.as_ptr(), flags) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

struct DirectoryStream(NonNull<libc::DIR>);

impl DirectoryStream {
    fn names(parent: RawFd) -> io::Result<Vec<CString>> {
        let directory = open_directory_at(parent, c".")?;
        let stream = NonNull::new(unsafe { libc::fdopendir(directory.as_raw_fd()) })
            .ok_or_else(io::Error::last_os_error)?;
        let _ = directory.into_raw_fd();
        let stream = Self(stream);
        let mut names = Vec::new();
        loop {
            unsafe { *libc::__error() = 0 };
            let entry = unsafe { libc::readdir(stream.0.as_ptr()) };
            if entry.is_null() {
                let error = io::Error::last_os_error();
                return if error.raw_os_error() == Some(0) {
                    Ok(names)
                } else {
                    Err(error)
                };
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            if !matches!(name.to_bytes(), b"." | b"..") {
                names.push(name.to_owned());
            }
        }
    }
}

impl Drop for DirectoryStream {
    fn drop(&mut self) {
        unsafe { libc::closedir(self.0.as_ptr()) };
    }
}

fn path_bytes(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)
}

fn make_attempt_directory(root: &Path) -> io::Result<PathBuf> {
    let template = root.join(".nessa-install-XXXXXX");
    let mut bytes = path_bytes(&template)?.into_bytes_with_nul();
    if unsafe { libc::mkdtemp(bytes.as_mut_ptr().cast()) }.is_null() {
        return Err(io::Error::last_os_error());
    }
    bytes.pop();
    Ok(PathBuf::from(OsString::from_vec(bytes)))
}

fn foundation_copy(source: &Path, destination: &Path) -> Result<(), CopyCause> {
    autoreleasepool(|_| {
        let source = directory_url(source)?;
        let destination = directory_url(destination)?;
        NSFileManager::defaultManager()
            .copyItemAtURL_toURL_error(&source, &destination)
            .map_err(|error| CopyCause::Foundation {
                domain: error.domain().to_string(),
                code: error.code(),
            })
    })
}

fn directory_url(path: &Path) -> Result<Retained<NSURL>, CopyCause> {
    let path = path_bytes(path).map_err(|_| CopyCause::InvalidCopyPath)?;
    let bytes = NonNull::new(path.as_ptr().cast_mut()).ok_or(CopyCause::InvalidCopyPath)?;
    Ok(unsafe {
        NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(bytes, true, None)
    })
}

#[cfg(test)]
#[path = "../../../tests/platform/macos/install.rs"]
mod tests;
