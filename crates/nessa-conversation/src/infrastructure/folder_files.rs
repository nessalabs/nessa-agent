use crate::application::{
    FileChunks, FolderFile, FolderFileRefusal, FolderFiles, FolderPath, PublishFuture,
};
use nessa_sdk::application::agent_execution::sessions::PublishedFile;
use nessa_sdk::domain::common::value_objects::Sha256Digest;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const CHUNK_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, Default)]
pub struct LocalFolderFiles;

impl FolderFiles for LocalFolderFiles {
    fn open<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderFile, FolderFileRefusal> {
        let folder = folder.to_path_buf();
        let path = path.to_owned();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || open_inside(&folder, &path))
                .await
                .map_err(|_| FolderFileRefusal::Unreadable)?
        })
    }

    fn resolve<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a str,
    ) -> PublishFuture<'a, FolderPath, FolderFileRefusal> {
        let folder = folder.to_path_buf();
        let path = path.to_owned();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || folder_path(&folder, &path))
                .await
                .map_err(|_| FolderFileRefusal::Unreadable)?
        })
    }
}

struct Inside {
    folder: PathBuf,
    real: PathBuf,
    name: String,
}

fn resolve_inside(folder: &Path, path: &str) -> Result<Inside, FolderFileRefusal> {
    if path.is_empty() {
        return Err(FolderFileRefusal::NotFound);
    }
    let folder = folder
        .canonicalize()
        .map_err(|_| FolderFileRefusal::Unreadable)?;
    let asked = Path::new(path);
    let asked: PathBuf = if asked.is_absolute() {
        asked.to_path_buf()
    } else {
        folder.join(asked)
    };
    let name = asked
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(FolderFileRefusal::NotAFile)?
        .to_owned();
    let real = asked.canonicalize().map_err(|error| match error.kind() {
        ErrorKind::NotFound => FolderFileRefusal::NotFound,
        _ => FolderFileRefusal::Unreadable,
    })?;
    if !real.starts_with(&folder) {
        return Err(FolderFileRefusal::OutsideFolder);
    }
    if !std::fs::metadata(&real)
        .map_err(|_| FolderFileRefusal::Unreadable)?
        .is_file()
    {
        return Err(FolderFileRefusal::NotAFile);
    }
    Ok(Inside { folder, real, name })
}

fn folder_path(folder: &Path, path: &str) -> Result<FolderPath, FolderFileRefusal> {
    let Inside { folder, real, .. } = resolve_inside(folder, path)?;
    let inside = real
        .strip_prefix(&folder)
        .map_err(|_| FolderFileRefusal::OutsideFolder)?
        .to_string_lossy()
        .into_owned();
    let born_at_ms = std::fs::metadata(&real)
        .and_then(|metadata| metadata.created())
        .ok()
        .and_then(|born| born.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|since| u64::try_from(since.as_millis()).ok());
    Ok(FolderPath {
        real,
        inside,
        born_at_ms,
    })
}

fn open_inside(folder: &Path, path: &str) -> Result<FolderFile, FolderFileRefusal> {
    let Inside { folder, real, name } = resolve_inside(folder, path)?;
    let inside = real
        .strip_prefix(&folder)
        .map_err(|_| FolderFileRefusal::OutsideFolder)?;
    let mut file = open_beneath(&folder, inside)?;
    let metadata = file.metadata().map_err(|_| FolderFileRefusal::Unreadable)?;
    if !metadata.is_file() {
        return Err(FolderFileRefusal::NotAFile);
    }
    if metadata.len() > PublishedFile::MAX_BYTES {
        return Err(FolderFileRefusal::TooLarge);
    }
    let (size, digest) = hash(&mut file)?;
    if size == 0 {
        return Err(FolderFileRefusal::Empty);
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| FolderFileRefusal::Unreadable)?;
    Ok(FolderFile {
        name,
        size,
        digest,
        chunks: Box::new(LocalChunks { file: Some(file) }),
    })
}

#[cfg(unix)]
fn open_beneath(folder: &Path, inside: &Path) -> Result<File, FolderFileRefusal> {
    use std::ffi::CString;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    let refusal = |error: std::io::Error| match error.raw_os_error() {
        Some(libc::ENOENT) => FolderFileRefusal::NotFound,
        Some(libc::ELOOP) | Some(libc::ENOTDIR) => FolderFileRefusal::OutsideFolder,
        _ => FolderFileRefusal::Unreadable,
    };
    let mut directory: OwnedFd = File::open(folder).map_err(refusal)?.into();
    let parts: Vec<_> = inside.components().collect();
    for (index, part) in parts.iter().enumerate() {
        let std::path::Component::Normal(name) = part else {
            return Err(FolderFileRefusal::OutsideFolder);
        };
        let name = CString::new(name.as_bytes()).map_err(|_| FolderFileRefusal::NotFound)?;
        let last = index + 1 == parts.len();
        let flags = libc::O_RDONLY
            | libc::O_NOFOLLOW
            | libc::O_CLOEXEC
            | if last {
                libc::O_NONBLOCK
            } else {
                libc::O_DIRECTORY
            };
        let opened = unsafe { libc::openat(directory.as_raw_fd(), name.as_ptr(), flags) };
        if opened < 0 {
            return Err(refusal(std::io::Error::last_os_error()));
        }
        directory = unsafe { OwnedFd::from_raw_fd(opened) };
    }
    if parts.is_empty() {
        return Err(FolderFileRefusal::NotAFile);
    }
    Ok(File::from(directory))
}

#[cfg(not(unix))]
fn open_beneath(folder: &Path, inside: &Path) -> Result<File, FolderFileRefusal> {
    std::fs::OpenOptions::new()
        .read(true)
        .open(folder.join(inside))
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => FolderFileRefusal::NotFound,
            _ => FolderFileRefusal::Unreadable,
        })
}

fn hash(file: &mut File) -> Result<(u64, Sha256Digest), FolderFileRefusal> {
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = vec![0_u8; CHUNK_BYTES];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| FolderFileRefusal::Unreadable)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > PublishedFile::MAX_BYTES {
            return Err(FolderFileRefusal::TooLarge);
        }
        hasher.update(&buffer[..read]);
    }
    Ok((size, Sha256Digest::from_bytes(hasher.finalize().into())))
}

struct LocalChunks {
    file: Option<File>,
}

impl FileChunks for LocalChunks {
    fn next(&mut self) -> PublishFuture<'_, Option<Vec<u8>>, FolderFileRefusal> {
        Box::pin(async move {
            let Some(mut file) = self.file.take() else {
                return Ok(None);
            };
            let (file, chunk) = tokio::task::spawn_blocking(move || {
                let mut buffer = vec![0_u8; CHUNK_BYTES];
                let read = file.read(&mut buffer);
                (
                    file,
                    read.map(|read| {
                        buffer.truncate(read);
                        buffer
                    }),
                )
            })
            .await
            .map_err(|_| FolderFileRefusal::Unreadable)?;
            let chunk = chunk.map_err(|_| FolderFileRefusal::Unreadable)?;
            if chunk.is_empty() {
                return Ok(None);
            }
            self.file = Some(file);
            Ok(Some(chunk))
        })
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/folder_files.rs"]
mod tests;
