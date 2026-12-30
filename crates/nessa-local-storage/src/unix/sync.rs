use std::{
    ffi::CString,
    fs::{File, OpenOptions},
    io,
    os::unix::{
        fs::OpenOptionsExt,
        io::{AsRawFd, FromRawFd},
    },
    path::Path,
};

fn open_sync_directory(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
}

struct DirStream(*mut libc::DIR);
impl Drop for DirStream {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                libc::closedir(self.0);
            }
        }
    }
}

#[cfg(target_os = "linux")]
unsafe fn errno_ptr() -> *mut libc::c_int {
    libc::__errno_location()
}

#[cfg(target_vendor = "apple")]
unsafe fn errno_ptr() -> *mut libc::c_int {
    libc::__error()
}

pub(super) fn read_directory_names(dir: &File) -> io::Result<Vec<CString>> {
    let dot = CString::new(".").expect("literal dot has no interior nul");
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            dot.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let raw = unsafe { libc::fdopendir(fd) };
    if raw.is_null() {
        let error = io::Error::last_os_error();
        unsafe {
            libc::close(fd);
        }
        return Err(error);
    }
    let stream = DirStream(raw);
    let mut names = Vec::new();
    loop {
        unsafe {
            *errno_ptr() = 0;
        }
        let entry = unsafe { libc::readdir(stream.0) };
        if entry.is_null() {
            let err = unsafe { *errno_ptr() };
            if err != 0 {
                return Err(io::Error::from_raw_os_error(err));
            }
            break;
        }
        let name = unsafe { std::ffi::CStr::from_ptr((*entry).d_name.as_ptr()) };
        let bytes = name.to_bytes();
        if bytes == b"." || bytes == b".." {
            continue;
        }
        names.push(CString::from(name));
    }
    Ok(names)
}

pub(super) fn fstatat_nofollow(dir: &File, name: &CString) -> io::Result<Option<libc::stat>> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
    if unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(error)
        };
    }
    Ok(Some(unsafe { stat.assume_init() }))
}

fn sync_directory_tree(dir: &File) -> io::Result<()> {
    for name in read_directory_names(dir)? {
        let Some(stat) = fstatat_nofollow(dir, &name)? else {
            continue;
        };
        match stat.st_mode & libc::S_IFMT {
            libc::S_IFDIR => {
                let fd = unsafe {
                    libc::openat(
                        dir.as_raw_fd(),
                        name.as_ptr(),
                        libc::O_RDONLY
                            | libc::O_DIRECTORY
                            | libc::O_NOFOLLOW
                            | libc::O_NONBLOCK
                            | libc::O_CLOEXEC,
                    )
                };
                if fd < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::NotFound {
                        continue;
                    }
                    return Err(error);
                }
                let child = unsafe { File::from_raw_fd(fd) };
                sync_directory_tree(&child)?;
            }
            libc::S_IFREG => {
                let fd = unsafe {
                    libc::openat(
                        dir.as_raw_fd(),
                        name.as_ptr(),
                        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
                    )
                };
                if fd < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::NotFound {
                        continue;
                    }
                    return Err(error);
                }
                let file = unsafe { File::from_raw_fd(fd) };
                if file.metadata()?.is_file() {
                    file.sync_all()?;
                }
            }
            _ => {}
        }
    }
    dir.sync_all()
}

pub fn sync_directory(path: &Path) -> io::Result<()> {
    open_sync_directory(path)?.sync_all()
}

pub fn sync_tree(root: &Path) -> io::Result<()> {
    let dir = open_sync_directory(root)?;
    sync_directory_tree(&dir)
}
