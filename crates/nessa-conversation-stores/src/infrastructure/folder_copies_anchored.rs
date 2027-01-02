use crate::application::CopyRefusal;
#[cfg(not(unix))]
use std::fs;
use std::fs::File;
use std::io::{self, Read, Write};
#[cfg(not(unix))]
use std::path::PathBuf;
use std::path::{Component, Path};

use super::{unavailable, unpack_error};

#[cfg(unix)]
pub(super) struct AnchoredDir(std::os::fd::OwnedFd);

#[cfg(unix)]
struct UnlinkGuard<'a> {
    dir: &'a AnchoredDir,
    name: std::ffi::CString,
    armed: bool,
}

#[cfg(unix)]
impl Drop for UnlinkGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            use std::os::fd::AsRawFd;
            unsafe {
                libc::unlinkat(self.dir.0.as_raw_fd(), self.name.as_ptr(), 0);
            }
        }
    }
}

#[cfg(unix)]
fn c_name(name: &std::ffi::OsStr) -> Result<std::ffi::CString, CopyRefusal> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(name.as_bytes()).map_err(|_| CopyRefusal::Invalid)
}

#[cfg(unix)]
impl AnchoredDir {
    pub(super) fn open_root(folder: &Path) -> Result<Self, CopyRefusal> {
        use std::os::fd::FromRawFd;
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(folder.as_os_str().as_bytes())
            .map_err(|_| CopyRefusal::Invalid)?;
        let fd = unsafe {
            libc::open(
                path.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(unavailable(io::Error::last_os_error()));
        }
        Ok(Self(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) }))
    }

    pub(super) fn step_or_create(
        &self,
        part: &std::ffi::OsStr,
    ) -> Result<Option<Self>, CopyRefusal> {
        use std::os::fd::{AsRawFd, FromRawFd};
        let name = c_name(part)?;
        let rc = unsafe { libc::mkdirat(self.0.as_raw_fd(), name.as_ptr(), 0o755) };
        if rc != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(unavailable(error));
            }
        }
        let fd = unsafe {
            libc::openat(
                self.0.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
                return Ok(None);
            }
            return Err(unavailable(error));
        }
        Ok(Some(Self(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) })))
    }

    pub(super) fn entry_exists(&self, part: &std::ffi::OsStr) -> Result<bool, CopyRefusal> {
        use std::os::fd::AsRawFd;
        let name = c_name(part)?;
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        let rc = unsafe {
            libc::fstatat(
                self.0.as_raw_fd(),
                name.as_ptr(),
                &mut stat,
                libc::AT_SYMLINK_NOFOLLOW,
            )
        };
        if rc == 0 {
            Ok(true)
        } else {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::NotFound {
                Ok(false)
            } else {
                Err(unavailable(error))
            }
        }
    }

    fn create_temp(&self, mode: u32) -> Result<(File, UnlinkGuard<'_>), CopyRefusal> {
        use std::os::fd::{AsRawFd, FromRawFd};
        for _ in 0..16 {
            let raw_name = format!(".nessa-copy-{}", uuid::Uuid::new_v4());
            let name = std::ffi::CString::new(raw_name).map_err(|_| CopyRefusal::Invalid)?;
            let fd = unsafe {
                libc::openat(
                    self.0.as_raw_fd(),
                    name.as_ptr(),
                    libc::O_WRONLY
                        | libc::O_CREAT
                        | libc::O_EXCL
                        | libc::O_NOFOLLOW
                        | libc::O_CLOEXEC,
                    mode as libc::c_uint,
                )
            };
            if fd >= 0 {
                let file = unsafe { File::from_raw_fd(fd) };
                let guard = UnlinkGuard {
                    dir: self,
                    name,
                    armed: true,
                };
                return Ok((file, guard));
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(unavailable(error));
            }
        }
        Err(unavailable(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create unique temporary file",
        )))
    }

    pub(super) fn write_noclobber(
        &self,
        part: &std::ffi::OsStr,
        mode: Option<u32>,
        src: &mut impl Read,
        exceeded: &std::sync::atomic::AtomicBool,
    ) -> Result<(), CopyRefusal> {
        use std::os::fd::AsRawFd;
        let target = c_name(part)?;
        let (mut staged, guard) = self.create_temp(0o600)?;
        io::copy(src, &mut staged).map_err(|_| unpack_error(exceeded))?;
        if let Some(mode) = mode {
            let rc = unsafe { libc::fchmod(staged.as_raw_fd(), (mode & 0o777) as libc::mode_t) };
            if rc != 0 {
                return Err(unavailable(io::Error::last_os_error()));
            }
        }
        drop(staged);
        let rc = unsafe {
            libc::linkat(
                self.0.as_raw_fd(),
                guard.name.as_ptr(),
                self.0.as_raw_fd(),
                target.as_ptr(),
                0,
            )
        };
        if rc != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(unavailable(error));
            }
        }
        drop(guard);
        Ok(())
    }

    pub(super) fn read_regular_capped(
        &self,
        part: &std::ffi::OsStr,
        cap: u64,
    ) -> Result<Vec<u8>, CopyRefusal> {
        use std::os::fd::{AsRawFd, FromRawFd};
        let name = c_name(part)?;
        let fd = unsafe {
            libc::openat(
                self.0.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ELOOP) {
                tracing::warn!("a copy's list of excluded files is no plain file");
                return Err(CopyRefusal::Unavailable);
            }
            return Err(unavailable(error));
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let meta = file.metadata().map_err(unavailable)?;
        if !meta.file_type().is_file() {
            tracing::warn!("a copy's list of excluded files is no plain file");
            return Err(CopyRefusal::Unavailable);
        }
        let mut bytes = Vec::new();
        file.take(cap + 1)
            .read_to_end(&mut bytes)
            .map_err(unavailable)?;
        if bytes.len() as u64 > cap {
            return Err(CopyRefusal::TooLarge);
        }
        Ok(bytes)
    }

    pub(super) fn replace_regular(
        &self,
        part: &std::ffi::OsStr,
        bytes: &[u8],
    ) -> Result<(), CopyRefusal> {
        use std::os::fd::AsRawFd;
        let target = c_name(part)?;
        let (mut staged, mut guard) = self.create_temp(0o644)?;
        staged.write_all(bytes).map_err(unavailable)?;
        drop(staged);
        let rc = unsafe {
            libc::renameat(
                self.0.as_raw_fd(),
                guard.name.as_ptr(),
                self.0.as_raw_fd(),
                target.as_ptr(),
            )
        };
        if rc != 0 {
            return Err(unavailable(io::Error::last_os_error()));
        }
        guard.armed = false;
        Ok(())
    }
}

#[cfg(not(unix))]
pub(super) struct AnchoredDir(PathBuf);

#[cfg(not(unix))]
impl AnchoredDir {
    pub(super) fn open_root(folder: &Path) -> Result<Self, CopyRefusal> {
        Ok(Self(folder.to_path_buf()))
    }

    pub(super) fn step_or_create(
        &self,
        part: &std::ffi::OsStr,
    ) -> Result<Option<Self>, CopyRefusal> {
        let next = self.0.join(part);
        match fs::create_dir(&next) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(unavailable(error)),
        }
        let meta = fs::symlink_metadata(&next).map_err(unavailable)?;
        if !meta.file_type().is_dir() {
            return Ok(None);
        }
        Ok(Some(Self(next)))
    }

    pub(super) fn entry_exists(&self, part: &std::ffi::OsStr) -> Result<bool, CopyRefusal> {
        Ok(fs::symlink_metadata(self.0.join(part)).is_ok())
    }

    pub(super) fn write_noclobber(
        &self,
        part: &std::ffi::OsStr,
        _mode: Option<u32>,
        src: &mut impl Read,
        exceeded: &std::sync::atomic::AtomicBool,
    ) -> Result<(), CopyRefusal> {
        let target = self.0.join(part);
        let mut staged = tempfile::Builder::new()
            .prefix(".nessa-copy-")
            .tempfile_in(&self.0)
            .map_err(unavailable)?;
        io::copy(src, &mut staged).map_err(|_| unpack_error(exceeded))?;
        match staged.persist_noclobber(&target) {
            Ok(_) => Ok(()),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(unavailable(error.error)),
        }
    }

    pub(super) fn read_regular_capped(
        &self,
        part: &std::ffi::OsStr,
        cap: u64,
    ) -> Result<Vec<u8>, CopyRefusal> {
        let target = self.0.join(part);
        let meta = fs::symlink_metadata(&target).map_err(unavailable)?;
        if !meta.file_type().is_file() {
            tracing::warn!("a copy's list of excluded files is no plain file");
            return Err(CopyRefusal::Unavailable);
        }
        let file = File::open(&target).map_err(unavailable)?;
        let mut bytes = Vec::new();
        file.take(cap + 1)
            .read_to_end(&mut bytes)
            .map_err(unavailable)?;
        if bytes.len() as u64 > cap {
            return Err(CopyRefusal::TooLarge);
        }
        Ok(bytes)
    }

    pub(super) fn replace_regular(
        &self,
        part: &std::ffi::OsStr,
        bytes: &[u8],
    ) -> Result<(), CopyRefusal> {
        let target = self.0.join(part);
        let mut staged = tempfile::NamedTempFile::new_in(&self.0).map_err(unavailable)?;
        staged.write_all(bytes).map_err(unavailable)?;
        staged
            .persist(&target)
            .map(|_| ())
            .map_err(|error| unavailable(error.error))
    }
}

pub(super) fn dir_beneath(
    folder: &Path,
    relative: &Path,
) -> Result<Option<AnchoredDir>, CopyRefusal> {
    let mut current = AnchoredDir::open_root(folder)?;
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Ok(None);
        };
        let Some(next) = current.step_or_create(name)? else {
            return Ok(None);
        };
        current = next;
    }
    Ok(Some(current))
}
