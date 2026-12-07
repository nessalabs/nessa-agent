use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};

use nessa_protocol::sandbox_runner_cli::{tree_digest, EntryKind, TreeEntry};
use sha2::{Digest, Sha256};

use crate::domain::paths::RunnerPaths;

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

pub fn unpack_archive(
    paths: &RunnerPaths,
    archive: &Path,
    expected_sha256: &[u8; 32],
) -> Result<(), RestoreError> {
    if &file_sha256(archive)? != expected_sha256 {
        return Err(RestoreError::ShaMismatch);
    }
    let decoder = zstd::Decoder::new(File::open(archive)?)?;
    let mut tar = tar::Archive::new(decoder);
    tar.set_preserve_permissions(true);
    tar.set_preserve_ownerships(paths.is_system());
    for entry in tar.entries()? {
        let mut entry = entry?;
        let named = entry.path()?.into_owned();
        let (base, relative) = place(paths, &named)?;
        let destination = base.join(&relative);
        refuse_symlinked_parent(&base, &relative)?;
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if entry.header().entry_type().is_dir() && destination.is_dir() {
            let mode = entry.header().mode()?;
            fs::set_permissions(&destination, fs::Permissions::from_mode(mode))?;
            continue;
        }
        entry.unpack(&destination)?;
    }
    Ok(())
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

fn refuse_symlinked_parent(base: &Path, relative: &Path) -> Result<(), RestoreError> {
    let mut at = base.to_path_buf();
    let parents: Vec<_> = relative.components().collect();
    for component in parents.iter().take(parents.len().saturating_sub(1)) {
        at.push(component);
        if fs::symlink_metadata(&at).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            return Err(RestoreError::UnsafePath(relative.display().to_string()));
        }
    }
    Ok(())
}
