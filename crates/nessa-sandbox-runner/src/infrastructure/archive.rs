use std::{
    collections::VecDeque,
    ffi::{CString, OsStr, OsString},
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
        unix::fs::MetadataExt,
    },
    path::{Component, Path, PathBuf},
};

use nessa_protocol::sandbox_runner_cli::{tree_digest, EntryKind, TreeEntry};
use sha2::{Digest, Sha256};

use crate::domain::paths::RunnerPaths;

pub const MAX_UNPACK_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_UNPACK_ENTRIES: usize = 200_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: [u8; 32],
    pub tree: [u8; 32],
}

#[derive(Debug)]
pub enum ArchiveError {
    TooLarge { max_bytes: u64 },
    Io(io::Error),
}

impl From<io::Error> for ArchiveError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { max_bytes } => write!(formatter, "archive over {max_bytes} bytes"),
            Self::Io(error) => write!(formatter, "archive: {error}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

#[derive(Debug)]
pub enum RestoreError {
    ShaMismatch,
    UnsafePath(String),
    LimitExceeded(&'static str),
    Io(io::Error),
}

impl From<io::Error> for RestoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for RestoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ShaMismatch => {
                formatter.write_str("the archive's sha256 is not the one asked for")
            }
            Self::UnsafePath(path) => write!(formatter, "the archive names an unsafe path {path}"),
            Self::LimitExceeded(reason) => write!(formatter, "the archive exceeded {reason}"),
            Self::Io(error) => write!(formatter, "restore: {error}"),
        }
    }
}

impl std::error::Error for RestoreError {}

pub fn live_tree_digest(paths: &RunnerPaths) -> io::Result<[u8; 32]> {
    let mut entries = Vec::new();
    for (prefix, root) in paths.archive_roots() {
        walk(&root, prefix, &mut entries)?;
    }
    Ok(tree_digest(entries))
}

pub fn workspace_stamp(paths: &RunnerPaths) -> io::Result<[u8; 32]> {
    let root = paths.workspace();
    let mut hasher = Sha256::new();
    let mut stamped = Vec::new();
    let mut pending = vec![root];
    while let Some(path) = pending.pop() {
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_dir() {
            for child in fs::read_dir(&path)? {
                pending.push(child?.path());
            }
        }
        let mut entry = Sha256::new();
        entry.update(path.as_os_str().as_encoded_bytes());
        for fact in [
            u64::from(metadata.mode()),
            metadata.size(),
            metadata.mtime() as u64,
            metadata.mtime_nsec() as u64,
            metadata.ctime() as u64,
            metadata.ctime_nsec() as u64,
            metadata.ino(),
        ] {
            entry.update(fact.to_be_bytes());
        }
        stamped.push(<[u8; 32]>::from(entry.finalize()));
    }
    stamped.sort_unstable();
    for entry in stamped {
        hasher.update(entry);
    }
    Ok(hasher.finalize().into())
}

fn walk(root: &Path, prefix: &str, entries: &mut Vec<TreeEntry>) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !metadata.is_dir() {
        return Ok(());
    }
    let mut pending = vec![(root.to_path_buf(), prefix.as_bytes().to_vec())];
    while let Some((directory, name)) = pending.pop() {
        let metadata = fs::symlink_metadata(&directory)?;
        entries.push(TreeEntry {
            path: name.clone(),
            kind: EntryKind::Directory,
            mode: metadata.mode(),
            content: None,
        });
        for child in fs::read_dir(&directory)? {
            let child = child?;
            let mut child_name = name.clone();
            child_name.push(b'/');
            child_name.extend_from_slice(child.file_name().as_encoded_bytes());
            let child_path = child.path();
            let metadata = fs::symlink_metadata(&child_path)?;
            let kind = metadata.file_type();
            if kind.is_dir() {
                pending.push((child_path, child_name));
            } else if kind.is_symlink() {
                let target = fs::read_link(&child_path)?;
                entries.push(TreeEntry {
                    path: child_name,
                    kind: EntryKind::Symlink,
                    mode: metadata.mode(),
                    content: Some(Sha256::digest(target.as_os_str().as_encoded_bytes()).into()),
                });
            } else if kind.is_file() {
                entries.push(TreeEntry {
                    path: child_name,
                    kind: EntryKind::File,
                    mode: metadata.mode(),
                    content: Some(file_sha256(&child_path)?),
                });
            }
        }
    }
    Ok(())
}

fn file_sha256(path: &Path) -> io::Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hasher.finalize().into());
        }
        hasher.update(&buffer[..read]);
    }
}

struct Limited {
    file: File,
    written: u64,
    max_bytes: u64,
    hasher: Sha256,
}

impl Write for Limited {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let after = self.written + buffer.len() as u64;
        if after > self.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "over the limit",
            ));
        }
        let written = self.file.write(buffer)?;
        self.written += written as u64;
        self.hasher.update(&buffer[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

pub fn write_archive(
    paths: &RunnerPaths,
    destination: &Path,
    max_bytes: u64,
) -> Result<ArchiveFile, ArchiveError> {
    super::native_store::recover_all(paths)?;
    let tree = live_tree_digest(paths)?;
    let limited = Limited {
        file: File::create(destination)?,
        written: 0,
        max_bytes,
        hasher: Sha256::new(),
    };
    let packed = pack(paths, limited);
    match packed {
        Ok(limited) => Ok(ArchiveFile {
            path: destination.to_path_buf(),
            bytes: limited.written,
            sha256: limited.hasher.finalize().into(),
            tree,
        }),
        Err(error) => {
            let _ = fs::remove_file(destination);
            if error.kind() == io::ErrorKind::FileTooLarge {
                Err(ArchiveError::TooLarge { max_bytes })
            } else {
                Err(ArchiveError::Io(error))
            }
        }
    }
}

fn pack(paths: &RunnerPaths, limited: Limited) -> io::Result<Limited> {
    let encoder = zstd::Encoder::new(limited, 3)?;
    let mut builder = tar::Builder::new(encoder);
    builder.follow_symlinks(false);
    for (prefix, root) in paths.archive_roots() {
        if fs::symlink_metadata(&root).is_ok_and(|metadata| metadata.is_dir()) {
            builder.append_dir_all(prefix, &root)?;
        }
    }
    let encoder = builder.into_inner()?;
    let mut limited = encoder.finish()?;
    limited.flush()?;
    Ok(limited)
}

pub fn archive_sha256(path: &Path) -> io::Result<[u8; 32]> {
    file_sha256(path)
}

struct BoundedDecompress<R> {
    inner: io::Take<R>,
}

impl<R: Read> BoundedDecompress<R> {
    fn new(reader: R, max_bytes: u64) -> Self {
        Self {
            inner: reader.take(max_bytes.saturating_add(1)),
        }
    }
}

impl<R: Read> Read for BoundedDecompress<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        if self.inner.limit() == 0 {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "decompressed archive over limit",
            ));
        }
        Ok(read)
    }
}

fn map_unpack_io(error: io::Error) -> RestoreError {
    if error.kind() == io::ErrorKind::FileTooLarge {
        RestoreError::LimitExceeded("decompressed byte limit")
    } else {
        RestoreError::Io(error)
    }
}

pub fn unpack_archive(
    paths: &RunnerPaths,
    archive: &Path,
    expected_sha256: &[u8; 32],
) -> Result<(), RestoreError> {
    unpack_archive_with_limits(
        paths,
        archive,
        expected_sha256,
        MAX_UNPACK_BYTES,
        MAX_UNPACK_ENTRIES,
    )
}

pub fn unpack_archive_with_limits(
    paths: &RunnerPaths,
    archive: &Path,
    expected_sha256: &[u8; 32],
    max_decompressed_bytes: u64,
    max_entries: usize,
) -> Result<(), RestoreError> {
    if &file_sha256(archive)? != expected_sha256 {
        return Err(RestoreError::ShaMismatch);
    }
    let decoder = zstd::Decoder::new(File::open(archive)?)?;
    let bounded = BoundedDecompress::new(decoder, max_decompressed_bytes);
    let mut tar = tar::Archive::new(bounded);
    let preserve_ownership = paths.is_system();
    let mut count = 0usize;
    let mut extracted_symlinks: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::new();
    for entry in tar.entries().map_err(map_unpack_io)? {
        count += 1;
        if count > max_entries {
            return Err(RestoreError::LimitExceeded("entry count limit"));
        }
        let mut entry = entry.map_err(map_unpack_io)?;
        let named = entry.path().map_err(map_unpack_io)?.into_owned();
        let (base, relative) = place(paths, &named)?;
        let entry_type = entry.header().entry_type();
        let safe_mode = entry.header().mode().map_err(map_unpack_io)? & 0o0777;
        let ownership = if preserve_ownership {
            let uid = entry
                .header()
                .uid()
                .ok()
                .and_then(|v| libc::uid_t::try_from(v).ok());
            let gid = entry
                .header()
                .gid()
                .ok()
                .and_then(|v| libc::gid_t::try_from(v).ok());
            uid.zip(gid)
        } else {
            None
        };

        fs::create_dir_all(&base)?;
        let base_fd = open_base_dir(&base)?;
        let parts: Vec<&OsStr> = relative
            .components()
            .filter_map(|c| match c {
                Component::Normal(part) => Some(part),
                _ => None,
            })
            .collect();

        match entry_type {
            tar::EntryType::Directory => {
                let target_fd = if parts.is_empty() {
                    base_fd
                } else {
                    let parent =
                        open_or_create_parents(base_fd, &parts[..parts.len() - 1], &named)?;
                    let leaf = c_component(parts[parts.len() - 1], &named)?;
                    mkdir_and_open_dir(parent.as_raw_fd(), &leaf, safe_mode, &named)?
                };
                fchmod_fd(target_fd.as_raw_fd(), safe_mode)?;
                if let Some((uid, gid)) = ownership {
                    fchown_fd(target_fd.as_raw_fd(), uid, gid)?;
                }
            }
            tar::EntryType::Regular => {
                if parts.is_empty() {
                    return Err(RestoreError::UnsafePath(named.display().to_string()));
                }
                let parent = open_or_create_parents(base_fd, &parts[..parts.len() - 1], &named)?;
                let leaf = c_component(parts[parts.len() - 1], &named)?;
                unlink_if_exists(parent.as_raw_fd(), &leaf)?;
                let file_fd = open_new_file(parent.as_raw_fd(), &leaf, safe_mode, &named)?;
                let mut file = File::from(file_fd);
                io::copy(&mut entry, &mut file).map_err(map_unpack_io)?;
                fchmod_fd(file.as_raw_fd(), safe_mode)?;
                if let Some((uid, gid)) = ownership {
                    fchown_fd(file.as_raw_fd(), uid, gid)?;
                }
            }
            tar::EntryType::Symlink => {
                if parts.is_empty() {
                    return Err(RestoreError::UnsafePath(named.display().to_string()));
                }
                let target = entry
                    .link_name()
                    .map_err(map_unpack_io)?
                    .ok_or_else(|| RestoreError::UnsafePath(named.display().to_string()))?;
                if !link_stays_inside(&relative, &target) {
                    return Err(RestoreError::UnsafePath(named.display().to_string()));
                }
                let parent = open_or_create_parents(base_fd, &parts[..parts.len() - 1], &named)?;
                let leaf = c_component(parts[parts.len() - 1], &named)?;
                let target_cstr = CString::new(target.as_os_str().as_encoded_bytes())
                    .map_err(|_| RestoreError::UnsafePath(named.display().to_string()))?;
                unlink_if_exists(parent.as_raw_fd(), &leaf)?;
                // SAFETY: parent is an open directory fd and target_cstr/leaf are valid NUL-terminated strings.
                if unsafe {
                    libc::symlinkat(target_cstr.as_ptr(), parent.as_raw_fd(), leaf.as_ptr())
                } != 0
                {
                    return Err(RestoreError::Io(io::Error::last_os_error()));
                }
                if !symlink_resolves_inside(&base, &relative) {
                    let _ = unlink_if_exists(parent.as_raw_fd(), &leaf);
                    return Err(RestoreError::UnsafePath(named.display().to_string()));
                }
                extracted_symlinks.push((base, relative, named));
            }
            _ => {
                return Err(RestoreError::UnsafePath(named.display().to_string()));
            }
        }
    }
    for (base, relative, named) in &extracted_symlinks {
        if !symlink_resolves_inside(base, relative) {
            let _ = fs::remove_file(base.join(relative));
            return Err(RestoreError::UnsafePath(named.display().to_string()));
        }
    }
    Ok(())
}

fn c_component(part: &OsStr, named: &Path) -> Result<CString, RestoreError> {
    CString::new(part.as_encoded_bytes())
        .map_err(|_| RestoreError::UnsafePath(named.display().to_string()))
}

fn open_base_dir(base: &Path) -> Result<OwnedFd, RestoreError> {
    let path = CString::new(base.as_os_str().as_encoded_bytes())
        .map_err(|_| RestoreError::UnsafePath(base.display().to_string()))?;
    // SAFETY: path is a valid NUL-terminated C string; O_RDONLY | O_DIRECTORY | O_CLOEXEC takes no mode.
    let fd = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(RestoreError::Io(io::Error::last_os_error()));
    }
    // SAFETY: fd is a freshly opened valid file descriptor owned by this function.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn open_or_create_parents(
    mut current: OwnedFd,
    parents: &[&OsStr],
    named: &Path,
) -> Result<OwnedFd, RestoreError> {
    for part in parents {
        let leaf = c_component(part, named)?;
        current = mkdir_and_open_dir(current.as_raw_fd(), &leaf, 0o755, named)?;
    }
    Ok(current)
}

fn mkdir_and_open_dir(
    parent_fd: libc::c_int,
    leaf: &CString,
    mode: u32,
    named: &Path,
) -> Result<OwnedFd, RestoreError> {
    // SAFETY: parent_fd is a valid directory fd and leaf is a NUL-terminated C string.
    if unsafe { libc::mkdirat(parent_fd, leaf.as_ptr(), mode as libc::mode_t) } != 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EEXIST) {
            return Err(RestoreError::Io(error));
        }
    }
    // SAFETY: parent_fd is a valid directory fd and leaf is a NUL-terminated C string.
    let fd = unsafe {
        libc::openat(
            parent_fd,
            leaf.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        let error = io::Error::last_os_error();
        if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
            return Err(RestoreError::UnsafePath(named.display().to_string()));
        }
        return Err(RestoreError::Io(error));
    }
    // SAFETY: fd is a freshly opened valid file descriptor owned by this function.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn open_new_file(
    parent_fd: libc::c_int,
    leaf: &CString,
    mode: u32,
    named: &Path,
) -> Result<OwnedFd, RestoreError> {
    // SAFETY: parent_fd is a valid directory fd, leaf is NUL-terminated, and mode is passed as c_uint for O_CREAT.
    let fd = unsafe {
        libc::openat(
            parent_fd,
            leaf.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            mode as libc::c_uint,
        )
    };
    if fd < 0 {
        let error = io::Error::last_os_error();
        if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::EISDIR)) {
            return Err(RestoreError::UnsafePath(named.display().to_string()));
        }
        return Err(RestoreError::Io(error));
    }
    // SAFETY: fd is a freshly opened valid file descriptor owned by this function.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn unlink_if_exists(parent_fd: libc::c_int, leaf: &CString) -> Result<(), RestoreError> {
    // SAFETY: parent_fd is a valid directory fd and leaf is NUL-terminated.
    if unsafe { libc::unlinkat(parent_fd, leaf.as_ptr(), 0) } != 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ENOENT) {
            return Err(RestoreError::Io(error));
        }
    }
    Ok(())
}

fn fchmod_fd(fd: libc::c_int, mode: u32) -> Result<(), RestoreError> {
    let _borrowed: BorrowedFd<'_> = unsafe { BorrowedFd::borrow_raw(fd) };
    // SAFETY: fd is an open file descriptor owned by the caller.
    if unsafe { libc::fchmod(fd, mode as libc::mode_t) } != 0 {
        return Err(RestoreError::Io(io::Error::last_os_error()));
    }
    Ok(())
}

fn fchown_fd(fd: libc::c_int, uid: libc::uid_t, gid: libc::gid_t) -> Result<(), RestoreError> {
    // SAFETY: fd is an open file descriptor owned by the caller.
    if unsafe { libc::fchown(fd, uid, gid) } != 0 {
        return Err(RestoreError::Io(io::Error::last_os_error()));
    }
    Ok(())
}

const MAX_SYMLINK_HOPS: usize = 40;

fn link_stays_inside(entry: &Path, target: &Path) -> bool {
    if target.as_os_str().is_empty() || target.is_absolute() {
        return false;
    }
    let mut depth: i64 = entry
        .parent()
        .map(|parent| {
            parent
                .components()
                .filter(|component| matches!(component, Component::Normal(_)))
                .count() as i64
        })
        .unwrap_or(0);
    let mut seen_normal = false;
    for component in target.components() {
        match component {
            Component::Normal(_) => {
                seen_normal = true;
                depth += 1;
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if seen_normal {
                    return false;
                }
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

enum Step {
    Parent,
    Normal(OsString),
}

fn push_path_steps_front(path: &Path, queue: &mut VecDeque<Step>) -> bool {
    let mut steps = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => steps.push(Step::Parent),
            Component::Normal(part) => steps.push(Step::Normal(part.to_os_string())),
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    for step in steps.into_iter().rev() {
        queue.push_front(step);
    }
    true
}

fn symlink_resolves_inside(base: &Path, relative: &Path) -> bool {
    let Ok(base_canon) = fs::canonicalize(base) else {
        return false;
    };
    let mut queue = VecDeque::new();
    if !push_path_steps_front(relative, &mut queue) {
        return false;
    }
    let mut current = base_canon.clone();
    let mut hops = 0usize;
    while let Some(step) = queue.pop_front() {
        match step {
            Step::Parent => {
                if current == base_canon {
                    return false;
                }
                current.pop();
                if !current.starts_with(&base_canon) {
                    return false;
                }
            }
            Step::Normal(part) => {
                let next = current.join(part);
                match fs::symlink_metadata(&next) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        hops += 1;
                        if hops > MAX_SYMLINK_HOPS {
                            return false;
                        }
                        let Ok(target) = fs::read_link(&next) else {
                            return false;
                        };
                        if target.is_absolute() || !push_path_steps_front(&target, &mut queue) {
                            return false;
                        }
                    }
                    _ => current = next,
                }
            }
        }
    }
    current.starts_with(&base_canon)
}

fn place(paths: &RunnerPaths, named: &Path) -> Result<(PathBuf, PathBuf), RestoreError> {
    let unsafe_path = || RestoreError::UnsafePath(named.display().to_string());
    let mut components = named.components();
    let Some(Component::Normal(first)) = components.next() else {
        return Err(unsafe_path());
    };
    let base = paths
        .archive_roots()
        .into_iter()
        .find(|(prefix, _)| first == *prefix)
        .map(|(_, root)| root)
        .ok_or_else(unsafe_path)?;
    let mut relative = PathBuf::new();
    for component in components {
        match component {
            Component::Normal(part) => relative.push(part),
            Component::CurDir => {}
            _ => return Err(unsafe_path()),
        }
    }
    Ok((base, relative))
}
