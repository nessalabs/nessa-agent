//! The granted folder, walked from a handle one component at a time and
//! never by a resolved path (#1461). Each component is opened no-follow
//! against its parent's handle, so a symlink, `..`, or a name swapped after
//! the walk cannot lead outside: the open through the held parent refuses
//! it. Special files are refused without blocking. This adapter returns
//! facts and I/O errors; every allow and deny is the application's.
use crate::application::{DirectoryFiles, WalkRefusal, WalkedPath};
use std::path::{Component, PathBuf};

pub struct LocalDirectoryFiles;

impl DirectoryFiles for LocalDirectoryFiles {
    fn folder(&self, path: &str) -> Result<String, WalkRefusal> {
        let canonical = std::fs::canonicalize(path).map_err(|_| WalkRefusal::Missing)?;
        if !canonical.is_dir() {
            return Err(WalkRefusal::Special);
        }
        canonical
            .into_os_string()
            .into_string()
            .map_err(|_| WalkRefusal::Unsupported)
    }

    fn place(&self, path: &str) -> Option<String> {
        let path = match path.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => {
                std::env::home_dir()?.join(rest.trim_start_matches('/'))
            }
            _ => PathBuf::from(path),
        };
        let steps_back = |part| matches!(part, Component::ParentDir);
        if !path.is_absolute() || path.components().any(steps_back) {
            return None;
        }
        let there = path.ancestors().find_map(|at| {
            let found = std::fs::canonicalize(at).ok()?;
            let rest = path.strip_prefix(at).ok()?;
            Some(match rest.as_os_str().is_empty() {
                true => found,
                false => found.join(rest),
            })
        })?;
        there.into_os_string().into_string().ok()
    }

    fn walk(&self, root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal> {
        imp::walk(root, path)
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use crate::application::DirectoryEntry;
    use std::ffi::CString;
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::FileExt;

    const DIRECTORY: libc::c_int =
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;

    /// The parent's handle and the final name; no name is the folder itself.
    /// `root` and `parents` are how the parent was reached, to check it is
    /// still there when the effect runs.
    struct Walked {
        root: String,
        parents: Vec<CString>,
        parent: OwnedFd,
        name: Option<CString>,
    }

    fn refusal(error: std::io::Error) -> WalkRefusal {
        match error.raw_os_error() {
            Some(libc::ELOOP | libc::EMLINK) => WalkRefusal::Leaves,
            Some(libc::ENOTDIR) => WalkRefusal::NotFolder,
            Some(libc::ENOENT) => WalkRefusal::Missing,
            Some(libc::EEXIST) => WalkRefusal::Exists,
            Some(libc::ENXIO | libc::EOPNOTSUPP | libc::ENODEV | libc::EISDIR) => {
                WalkRefusal::Special
            }
            _ => WalkRefusal::Io,
        }
    }

    fn open_at(
        parent: &OwnedFd,
        name: &CString,
        flags: libc::c_int,
    ) -> Result<OwnedFd, WalkRefusal> {
        // SAFETY: a valid directory descriptor and a NUL-terminated name.
        let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags, 0o644) };
        if fd < 0 {
            return Err(match refusal(std::io::Error::last_os_error()) {
                WalkRefusal::NotFolder if is_link(parent, name) => WalkRefusal::Leaves,
                refused => refused,
            });
        }
        // SAFETY: `fd` was just opened and is owned here.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    /// Whether `name` in `parent` is a symlink. Some systems refuse a
    /// no-follow folder open of one as "not a folder"; it still leads out.
    fn is_link(parent: &OwnedFd, name: &CString) -> bool {
        stat_at(parent, name).is_ok_and(|stat| stat.st_mode & libc::S_IFMT == libc::S_IFLNK)
    }

    fn stat_at(parent: &OwnedFd, name: &CString) -> Result<libc::stat, WalkRefusal> {
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: a valid directory descriptor, a NUL-terminated name and
        // space for one `stat`.
        let found = unsafe {
            libc::fstatat(
                parent.as_raw_fd(),
                name.as_ptr(),
                stat.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        };
        if found != 0 {
            return Err(refusal(std::io::Error::last_os_error()));
        }
        // SAFETY: fstatat succeeded and filled it.
        Ok(unsafe { stat.assume_init() })
    }

    fn stat(fd: &OwnedFd) -> Result<libc::stat, WalkRefusal> {
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: a valid descriptor and space for one `stat`.
        if unsafe { libc::fstat(fd.as_raw_fd(), stat.as_mut_ptr()) } != 0 {
            return Err(WalkRefusal::Io);
        }
        // SAFETY: fstat succeeded and filled it.
        Ok(unsafe { stat.assume_init() })
    }

    fn component(part: &str) -> Result<CString, WalkRefusal> {
        if part == ".." || part.contains('\0') {
            return Err(WalkRefusal::Leaves);
        }
        CString::new(part).map_err(|_| WalkRefusal::Leaves)
    }

    /// The components of a relative path. An absolute path, `..`, or an
    /// empty name between separators is refused.
    fn parts(path: &str) -> Result<Vec<CString>, WalkRefusal> {
        if path.starts_with('/') {
            return Err(WalkRefusal::Leaves);
        }
        path.split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .map(component)
            .collect()
    }

    /// Open the folder by walking its canonical path from `/`, no-follow,
    /// so a symlink swapped in for any ancestor is refused too.
    fn open_root(root: &str) -> Result<OwnedFd, WalkRefusal> {
        let slash = CString::new("/").expect("no NUL");
        // SAFETY: a NUL-terminated absolute path.
        let fd = unsafe { libc::open(slash.as_ptr(), DIRECTORY) };
        if fd < 0 {
            return Err(WalkRefusal::Io);
        }
        // SAFETY: just opened.
        let mut handle = unsafe { OwnedFd::from_raw_fd(fd) };
        let relative = root.strip_prefix('/').ok_or(WalkRefusal::Leaves)?;
        for part in parts(relative)? {
            handle = open_at(&handle, &part, DIRECTORY)?;
        }
        Ok(handle)
    }

    pub(super) fn walk(root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal> {
        let mut parts = parts(path)?;
        let name = parts.pop();
        let parent = open_parent(root, &parts)?;
        Ok(Box::new(Walked {
            root: root.to_owned(),
            parents: parts,
            parent,
            name,
        }))
    }

    fn open_parent(root: &str, parents: &[CString]) -> Result<OwnedFd, WalkRefusal> {
        let mut parent = open_root(root)?;
        for part in parents {
            parent = open_at(&parent, part, DIRECTORY)?;
        }
        Ok(parent)
    }

    impl Walked {
        /// Whether the held parent is still the one the folder's path
        /// reaches: a folder moved out of it after the walk is refused.
        fn still_inside(&self) -> Result<(), WalkRefusal> {
            let now =
                stat(&open_parent(&self.root, &self.parents).map_err(|_| WalkRefusal::Leaves)?)?;
            let held = stat(&self.parent)?;
            if (now.st_dev, now.st_ino) != (held.st_dev, held.st_ino) {
                return Err(WalkRefusal::Leaves);
            }
            Ok(())
        }
    }

    fn regular(fd: &OwnedFd) -> Result<libc::stat, WalkRefusal> {
        let stat = stat(fd)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFREG {
            return Err(WalkRefusal::Special);
        }
        Ok(stat)
    }

    impl WalkedPath for Walked {
        fn list(&self, max: usize) -> Result<Vec<DirectoryEntry>, WalkRefusal> {
            let directory = match &self.name {
                Some(name) => open_at(&self.parent, name, DIRECTORY)?,
                None => self.parent.try_clone().map_err(|_| WalkRefusal::Io)?,
            };
            self.still_inside()?;
            // SAFETY: the descriptor is a directory; fdopendir takes it over.
            let stream = unsafe { libc::fdopendir(std::os::fd::IntoRawFd::into_raw_fd(directory)) };
            if stream.is_null() {
                return Err(WalkRefusal::Io);
            }
            let mut entries = Vec::new();
            loop {
                // SAFETY: an open directory stream.
                let entry = unsafe { libc::readdir(stream) };
                if entry.is_null() || entries.len() == max {
                    break;
                }
                // SAFETY: readdir returned a valid entry with a NUL-terminated name.
                let (name, kind) = unsafe {
                    (
                        std::ffi::CStr::from_ptr((*entry).d_name.as_ptr())
                            .to_string_lossy()
                            .into_owned(),
                        (*entry).d_type,
                    )
                };
                if name == "." || name == ".." {
                    continue;
                }
                entries.push(DirectoryEntry {
                    name,
                    directory: kind == libc::DT_DIR,
                    file: kind == libc::DT_REG,
                });
            }
            // SAFETY: the stream is closed once.
            unsafe { libc::closedir(stream) };
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(entries)
        }

        fn read(&self, max: u64) -> Result<Vec<u8>, WalkRefusal> {
            let name = self.name.as_ref().ok_or(WalkRefusal::Special)?;
            let fd = open_at(
                &self.parent,
                name,
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )?;
            let stat = regular(&fd)?;
            self.still_inside()?;
            if u64::try_from(stat.st_size).unwrap_or(u64::MAX) > max {
                return Err(WalkRefusal::TooLarge);
            }
            let mut bytes = Vec::new();
            std::fs::File::from(fd)
                .take(max + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| WalkRefusal::Io)?;
            if bytes.len() as u64 > max {
                return Err(WalkRefusal::TooLarge);
            }
            Ok(bytes)
        }

        fn write(&self, bytes: &[u8]) -> Result<(), WalkRefusal> {
            self.put(bytes, 0)
        }

        fn create(&self, bytes: &[u8]) -> Result<(), WalkRefusal> {
            self.put(bytes, libc::O_EXCL)
        }

        fn replace(&self, was: &[u8], bytes: &[u8]) -> Result<(), WalkRefusal> {
            let name = self.name.as_ref().ok_or(WalkRefusal::Special)?;
            let flags = libc::O_RDWR | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;
            let held = open_at(&self.parent, name, flags)?;
            let before = regular(&held)?;
            let file = std::fs::File::from(held);
            let mut now = Vec::new();
            (&file)
                .take(was.len() as u64 + 1)
                .read_to_end(&mut now)
                .map_err(|_| WalkRefusal::Io)?;
            self.still_inside()?;
            let named = stat_at(&self.parent, name)?;
            if now != was || as_saved(&named) != as_saved(&before) {
                return Err(WalkRefusal::Changed);
            }
            if fill(&file, bytes).is_err() {
                let _ = fill(&file, was);
                return Err(WalkRefusal::Io);
            }
            match stat_at(&self.parent, name) {
                Ok(after) if after.st_ino == before.st_ino => Ok(()),
                _ => Err(WalkRefusal::Changed),
            }
        }
    }

    fn fill(file: &std::fs::File, bytes: &[u8]) -> std::io::Result<()> {
        file.write_all_at(bytes, 0)?;
        file.set_len(bytes.len() as u64)?;
        file.sync_all()
    }

    fn as_saved(stat: &libc::stat) -> impl PartialEq {
        let named = (stat.st_dev, stat.st_ino, stat.st_size);
        let written = (stat.st_mtime, stat.st_mtime_nsec);
        (named, written, stat.st_ctime, stat.st_ctime_nsec)
    }

    impl Walked {
        fn put(&self, bytes: &[u8], only: libc::c_int) -> Result<(), WalkRefusal> {
            let name = self.name.as_ref().ok_or(WalkRefusal::Special)?;
            self.still_inside()?;
            // Not truncated at open: a special file is refused before
            // anything is written to it.
            let fd = open_at(
                &self.parent,
                name,
                libc::O_WRONLY
                    | libc::O_CREAT
                    | libc::O_NOFOLLOW
                    | libc::O_NONBLOCK
                    | libc::O_CLOEXEC
                    | only,
            )?;
            regular(&fd)?;
            self.still_inside()?;
            // SAFETY: a regular file opened for writing.
            if unsafe { libc::ftruncate(fd.as_raw_fd(), 0) } != 0 {
                return Err(WalkRefusal::Io);
            }
            let mut file = std::fs::File::from(fd);
            file.write_all(bytes).map_err(|_| WalkRefusal::Io)?;
            file.sync_all().map_err(|_| WalkRefusal::Io)
        }
    }
}

#[cfg(not(unix))]
mod imp {
    use super::*;

    pub(super) fn walk(_: &str, _: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal> {
        Err(WalkRefusal::Unsupported)
    }
}

#[cfg(feature = "own-tests")]
#[cfg(all(test, unix))]
#[path = "../../tests/conversation/directory_files.rs"]
mod tests;
