use crate::application::{FileChunks, FolderFile, FolderFileRefusal, FolderFiles, PublishFuture};
use nessa_sdk::application::agent_execution::sessions::PublishedFile;
use nessa_sdk::domain::common::value_objects::Sha256Digest;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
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
}

fn open_inside(folder: &Path, path: &str) -> Result<FolderFile, FolderFileRefusal> {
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
    let mut file = open_no_follow(&real).map_err(|error| match error.kind() {
        ErrorKind::NotFound => FolderFileRefusal::NotFound,
        _ => FolderFileRefusal::Unreadable,
    })?;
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
fn open_no_follow(path: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

#[cfg(not(unix))]
fn open_no_follow(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).open(path)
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
