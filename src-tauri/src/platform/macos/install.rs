//! Physical bundle copy for startup's explicit install action. Startup owns
//! caller attribution, single-flight admission and durable intent/outcome.
//! A verified publication is an observation of the copied directory, not a
//! signature, Gatekeeper, installed-launch or power-loss guarantee.

use std::{
    ffi::{CString, OsString},
    fs::{self, OpenOptions},
    io,
    mem::MaybeUninit,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf},
    ptr::NonNull,
};

use nessa_local_storage::{publish_new, verify_directory};
use objc2::rc::{autoreleasepool, Retained};
use objc2_foundation::{NSFileManager, NSURL};

use crate::launch::requires_macos_install;

pub(crate) const APP_INSTALL_DESTINATION: &str = "/Applications/Nessa.app";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallCopyError {
    /// The destination name was occupied, including a dangling symlink.
    Existing,
    /// The copy was not published.
    Failed,
    /// The destination or this attempt's cleanup could not be confirmed.
    Uncertain,
}

/// Copy the read-only bundle containing the host-captured running executable.
/// Call from an admitted startup install attempt, off the UI thread.
pub(crate) fn copy_app_to_applications(executable: &Path) -> Result<(), InstallCopyError> {
    let executable = fs::canonicalize(executable).map_err(|_| InstallCopyError::Failed)?;
    let bundle = bundle_containing(&executable).ok_or(InstallCopyError::Failed)?;
    if !requires_macos_install(&executable)
        || !read_only_volume(bundle).map_err(|_| InstallCopyError::Failed)?
    {
        return Err(InstallCopyError::Failed);
    }
    let executable_in_bundle = executable
        .strip_prefix(bundle)
        .map_err(|_| InstallCopyError::Failed)?;
    let temp_root = user_temp_directory().map_err(|_| InstallCopyError::Failed)?;
    copy_bundle(
        bundle,
        executable_in_bundle,
        &temp_root,
        Path::new(APP_INSTALL_DESTINATION),
        foundation_copy,
        publish_new,
    )
}

fn copy_bundle(
    bundle: &Path,
    executable_in_bundle: &Path,
    temp_root: &Path,
    destination: &Path,
    copy: impl FnOnce(&Path, &Path) -> Result<(), InstallCopyError>,
    publish: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), InstallCopyError> {
    use InstallCopyError::{Existing, Failed, Uncertain};

    let applications = destination.parent().ok_or(Failed)?;
    let name = destination.file_name().ok_or(Failed)?;
    let applications_meta = fs::symlink_metadata(applications).map_err(|_| Failed)?;
    if !applications_meta.is_dir() {
        return Err(Failed);
    }
    match fs::symlink_metadata(destination) {
        Ok(_) => return Err(Existing),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(Failed),
    }
    verify_directory(temp_root).map_err(|_| Failed)?;
    if fs::metadata(temp_root).map_err(|_| Failed)?.dev() != applications_meta.dev() {
        return Err(Failed);
    }

    let attempt = make_attempt_directory(temp_root).map_err(|_| Failed)?;
    let staged = attempt.join(name);
    let result = (|| {
        copy(bundle, &staged)?;
        bundle_containing(&staged.join(executable_in_bundle)).ok_or(Failed)?;
        let staged_directory = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&staged)
            .map_err(|_| Failed)?;
        let staged_meta = staged_directory.metadata().map_err(|_| Failed)?;

        match publish(&staged, destination) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(Existing),
            Err(error) if error.raw_os_error() == Some(libc::EIO) => return Err(Uncertain),
            Err(_) => return Err(Failed),
        }
        let installed = fs::symlink_metadata(destination).map_err(|_| Uncertain)?;
        if installed.is_dir()
            && (installed.dev(), installed.ino()) == (staged_meta.dev(), staged_meta.ino())
        {
            Ok(())
        } else {
            Err(Uncertain)
        }
    })();
    if let Err(error) = fs::remove_dir_all(&attempt) {
        tracing::warn!(?result, %error, "could not clean up the private install staging directory");
        return Err(Uncertain);
    }
    result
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

fn read_only_volume(path: &Path) -> io::Result<bool> {
    let path = CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)?;
    let mut metadata = MaybeUninit::<libc::statfs>::uninit();
    if unsafe { libc::statfs(path.as_ptr(), metadata.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { metadata.assume_init() }.f_flags & libc::MNT_RDONLY as u32 != 0)
}

fn make_attempt_directory(root: &Path) -> io::Result<PathBuf> {
    let template = root.join(".nessa-install-XXXXXX");
    let mut bytes = CString::new(template.as_os_str().as_bytes())
        .map_err(io::Error::other)?
        .into_bytes_with_nul();
    if unsafe { libc::mkdtemp(bytes.as_mut_ptr().cast()) }.is_null() {
        return Err(io::Error::last_os_error());
    }
    bytes.pop();
    Ok(PathBuf::from(OsString::from_vec(bytes)))
}

fn foundation_copy(source: &Path, destination: &Path) -> Result<(), InstallCopyError> {
    autoreleasepool(|_| {
        let source = directory_url(source)?;
        let destination = directory_url(destination)?;
        NSFileManager::defaultManager()
            .copyItemAtURL_toURL_error(&source, &destination)
            .map_err(|_| InstallCopyError::Failed)
    })
}

fn directory_url(path: &Path) -> Result<Retained<NSURL>, InstallCopyError> {
    let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| InstallCopyError::Failed)?;
    let bytes = NonNull::new(path.as_ptr().cast_mut()).ok_or(InstallCopyError::Failed)?;
    Ok(unsafe {
        NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(bytes, true, None)
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{symlink, PermissionsExt};

    use tempfile::{tempdir, TempDir};

    use super::*;

    struct Fixture {
        _root: TempDir,
        executable: PathBuf,
        staging: PathBuf,
        applications: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let root = tempdir().unwrap();
            let executable = root.path().join("Mounted Nessa.app/Contents/MacOS/Nessa");
            fs::create_dir_all(executable.parent().unwrap()).unwrap();
            fs::write(&executable, b"executable").unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
            let staging = root.path().join("private staging");
            fs::create_dir(&staging).unwrap();
            fs::set_permissions(&staging, fs::Permissions::from_mode(0o700)).unwrap();
            let applications = root.path().join("Applications");
            fs::create_dir(&applications).unwrap();
            Self {
                _root: root,
                executable,
                staging,
                applications,
            }
        }

        fn destination(&self) -> PathBuf {
            self.applications
                .join(Path::new(APP_INSTALL_DESTINATION).file_name().unwrap())
        }

        fn copy(
            &self,
            copy: impl FnOnce(&Path, &Path) -> Result<(), InstallCopyError>,
            publish: impl FnOnce(&Path, &Path) -> io::Result<()>,
        ) -> Result<(), InstallCopyError> {
            let bundle = bundle_containing(&self.executable).unwrap();
            let result = copy_bundle(
                bundle,
                self.executable.strip_prefix(bundle).unwrap(),
                &self.staging,
                &self.destination(),
                copy,
                publish,
            );
            assert_eq!(fs::read_dir(&self.staging).unwrap().count(), 0);
            assert_eq!(fs::read(&self.executable).unwrap(), b"executable");
            result
        }
    }

    #[test]
    fn foundation_copy_publishes_bundle_without_removing_the_source() {
        let fixture = Fixture::new();
        let bundle = bundle_containing(&fixture.executable).unwrap();
        symlink("MacOS/Nessa", bundle.join("Contents/Executable Link")).unwrap();
        let path = CString::new(fixture.executable.as_os_str().as_bytes()).unwrap();
        let name = c"so.nessa.install-fixture";
        let value = b"metadata";
        assert_eq!(
            unsafe {
                libc::setxattr(
                    path.as_ptr(),
                    name.as_ptr(),
                    value.as_ptr().cast(),
                    value.len(),
                    0,
                    0,
                )
            },
            0
        );

        assert_eq!(fixture.copy(foundation_copy, publish_new), Ok(()));
        let destination = fixture.destination();
        let installed = destination.join("Contents/MacOS/Nessa");
        assert_eq!(fs::read(&installed).unwrap(), b"executable");
        assert_eq!(fs::metadata(&installed).unwrap().mode() & 0o777, 0o755);
        assert_eq!(
            fs::read_link(destination.join("Contents/Executable Link")).unwrap(),
            Path::new("MacOS/Nessa")
        );
        for path in [&fixture.executable, &installed] {
            let path = CString::new(path.as_os_str().as_bytes()).unwrap();
            let mut observed = [0u8; 8];
            let size = unsafe {
                libc::getxattr(
                    path.as_ptr(),
                    name.as_ptr(),
                    observed.as_mut_ptr().cast(),
                    observed.len(),
                    0,
                    0,
                )
            };
            assert_eq!(size, value.len() as isize);
            assert_eq!(&observed, value);
        }
    }

    #[test]
    fn preexisting_empty_directory_file_and_dangling_symlink_prevent_copy() {
        let fixture = Fixture::new();
        let destination = fixture.destination();
        let check = || {
            let before = fs::symlink_metadata(&destination).unwrap();
            assert_eq!(
                fixture.copy(|_, _| panic!("copy must not run"), publish_new),
                Err(InstallCopyError::Existing)
            );
            let after = fs::symlink_metadata(&destination).unwrap();
            assert_eq!(before.ino(), after.ino());
            assert_eq!(before.file_type(), after.file_type());
        };
        fs::create_dir(&destination).unwrap();
        check();
        fs::remove_dir(&destination).unwrap();
        fs::write(&destination, b"installed").unwrap();
        check();
        assert_eq!(fs::read(&destination).unwrap(), b"installed");
        fs::remove_file(&destination).unwrap();
        symlink("absent", &destination).unwrap();
        check();
        assert_eq!(fs::read_link(&destination).unwrap(), Path::new("absent"));
    }

    #[test]
    fn copy_failure_cleans_its_private_partial_copy_without_publishing() {
        let fixture = Fixture::new();
        assert_eq!(
            fixture.copy(
                |_, staged| {
                    assert_eq!(
                        fs::metadata(staged.parent().unwrap()).unwrap().mode() & 0o777,
                        0o700
                    );
                    fs::create_dir(staged).unwrap();
                    fs::write(staged.join("partial"), b"partial").unwrap();
                    Err(InstallCopyError::Failed)
                },
                |_, _| panic!("publish must not run")
            ),
            Err(InstallCopyError::Failed)
        );
        assert!(!fixture.destination().exists());
    }

    #[test]
    fn exclusive_rename_leaves_an_empty_directory_that_won_the_race() {
        let fixture = Fixture::new();
        assert_eq!(
            fixture.copy(foundation_copy, |staged, destination| {
                fs::create_dir(destination)?;
                let winner = fs::metadata(destination)?.ino();
                let result = publish_new(staged, destination);
                assert_eq!(fs::metadata(destination)?.ino(), winner);
                result
            }),
            Err(InstallCopyError::Existing)
        );
        assert_eq!(fs::read_dir(fixture.destination()).unwrap().count(), 0);
    }

    #[test]
    fn unverified_publication_preserves_both_the_moved_bundle_and_the_new_occupant() {
        let fixture = Fixture::new();
        let moved = fixture.applications.join("Moved.app");
        assert_eq!(
            fixture.copy(foundation_copy, |staged, destination| {
                publish_new(staged, destination)?;
                fs::rename(destination, &moved)?;
                symlink(&moved, destination)
            }),
            Err(InstallCopyError::Uncertain)
        );
        assert_eq!(fs::read_link(fixture.destination()).unwrap(), moved);
        assert_eq!(
            fs::read(moved.join("Contents/MacOS/Nessa")).unwrap(),
            b"executable"
        );
    }

    #[test]
    fn wrong_bundle_layout_and_executable_symlink_are_refused() {
        let fixture = Fixture::new();
        let wrong = fixture
            .executable
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("Nessa");
        fs::rename(&fixture.executable, &wrong).unwrap();
        assert!(bundle_containing(&wrong).is_none());
        symlink(&wrong, &fixture.executable).unwrap();
        assert!(bundle_containing(&fixture.executable).is_none());
    }

    #[test]
    fn writable_fixture_is_not_a_read_only_install_source() {
        let fixture = Fixture::new();
        assert!(!read_only_volume(bundle_containing(&fixture.executable).unwrap()).unwrap());
    }

    #[test]
    fn unconfirmed_cleanup_does_not_report_success_or_remove_the_published_bundle() {
        let fixture = Fixture::new();
        let bundle = bundle_containing(&fixture.executable).unwrap();
        let destination = fixture.destination();
        assert_eq!(
            copy_bundle(
                bundle,
                fixture.executable.strip_prefix(bundle).unwrap(),
                &fixture.staging,
                &destination,
                foundation_copy,
                |staged, destination| {
                    publish_new(staged, destination)?;
                    let attempt = staged.parent().unwrap();
                    fs::remove_dir(attempt)?;
                    fs::write(attempt, b"replacement")
                },
            ),
            Err(InstallCopyError::Uncertain)
        );
        assert_eq!(
            fs::read(destination.join("Contents/MacOS/Nessa")).unwrap(),
            b"executable"
        );
        let replacement = fs::read_dir(&fixture.staging)
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(fs::read(replacement.path()).unwrap(), b"replacement");
        assert_eq!(fs::read(&fixture.executable).unwrap(), b"executable");
    }
}
