use std::{fs::File, io, path::Path};

#[cfg(unix)]
pub fn open_in_folder(folder: &Path, inside: &Path) -> io::Result<File> {
    use std::ffi::CString;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    let mut opened: OwnedFd = File::open(folder)?.into();
    let mut parts = inside.components().peekable();
    while let Some(part) = parts.next() {
        let std::path::Component::Normal(name) = part else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let name = CString::new(name.as_bytes())?;
        let flags = libc::O_RDONLY
            | libc::O_NOFOLLOW
            | libc::O_CLOEXEC
            | match parts.peek() {
                Some(_) => libc::O_DIRECTORY,
                None => libc::O_NONBLOCK,
            };
        let next = unsafe { libc::openat(opened.as_raw_fd(), name.as_ptr(), flags) };
        if next < 0 {
            return Err(io::Error::last_os_error());
        }
        opened = unsafe { OwnedFd::from_raw_fd(next) };
    }
    Ok(File::from(opened))
}

#[cfg(not(unix))]
pub fn open_in_folder(folder: &Path, inside: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .open(folder.join(inside))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_file_is_opened_only_through_real_folders() {
        let folder = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let at = |path: &str| folder.path().join(path);
        std::fs::create_dir(at("real")).unwrap();
        std::fs::write(at("real/a.txt"), "inside").unwrap();
        std::fs::write(outside.path().join("a.txt"), "outside").unwrap();
        symlink(outside.path(), at("swapped")).unwrap();
        symlink(outside.path().join("a.txt"), at("link.txt")).unwrap();
        let open = |path: &str| open_in_folder(folder.path(), Path::new(path));
        let mut text = String::new();
        let mut file = open("real/a.txt").unwrap();
        file.read_to_string(&mut text).unwrap();
        assert_eq!(text, "inside");
        for path in [
            "swapped/a.txt",
            "link.txt",
            "../a.txt",
            "/etc/passwd",
            "gone",
        ] {
            assert!(open(path).is_err(), "{path}");
        }
    }
}
