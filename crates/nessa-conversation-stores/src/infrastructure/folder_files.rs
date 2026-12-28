use crate::application::{
    FileChunks, FolderFile, FolderFileRefusal, FolderFiles, FolderPath, PublishFuture,
};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::sessions::PublishedFile;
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
            nessa_telemetry::blocking(move || open_inside(&folder, &path))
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
            nessa_telemetry::blocking(move || folder_path(&folder, &path))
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
        .components()
        .map(|part| part.as_os_str().to_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or(FolderFileRefusal::Unreadable)?
        .join("/");
    Ok(FolderPath { real, inside })
}

fn open_inside(folder: &Path, path: &str) -> Result<FolderFile, FolderFileRefusal> {
    let Inside { folder, real, name } = resolve_inside(folder, path)?;
    let inside = real
        .strip_prefix(&folder)
        .map_err(|_| FolderFileRefusal::OutsideFolder)?;
    let mut file = nessa_local_storage::open_in_folder(&folder, inside).map_err(open_refusal)?;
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

fn open_refusal(error: std::io::Error) -> FolderFileRefusal {
    #[cfg(unix)]
    if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
        return FolderFileRefusal::OutsideFolder;
    }
    match error.kind() {
        ErrorKind::NotFound => FolderFileRefusal::NotFound,
        ErrorKind::InvalidInput => FolderFileRefusal::OutsideFolder,
        _ => FolderFileRefusal::Unreadable,
    }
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
            let (file, chunk) = nessa_telemetry::blocking(move || {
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

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/folder_files.rs"]
mod tests;
