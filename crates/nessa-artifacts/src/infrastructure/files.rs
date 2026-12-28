use crate::application::{ArtifactBytes, BytesError};
use crate::domain::BlobName;
use async_trait::async_trait;
use nessa_local_storage::{
    create_directory, is_replaced_file, open_beneath, remove_file_beneath, sync_directory, OpenMode,
};
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::sync::Semaphore;

const BLOBS: &str = "blobs";
const CONCURRENT: usize = 16;

#[derive(Clone)]
pub struct ArtifactFiles {
    root: PathBuf,
    blocking: Arc<Semaphore>,
}

impl ArtifactFiles {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        for directory in [root.clone(), root.join(BLOBS)] {
            create_directory(&directory)?;
        }
        Ok(Self {
            root,
            blocking: Arc::new(Semaphore::new(CONCURRENT)),
        })
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path) -> io::Result<T> + Send + 'static,
    ) -> Result<T, BytesError> {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| BytesError::Unavailable("closed".into()))?;
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&root)
        })
        .await
        .map_err(|error| BytesError::Unavailable(error.to_string()))?
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => BytesError::Missing,
            _ if is_replaced_file(&error) => BytesError::Missing,
            _ => BytesError::Unavailable(error.to_string()),
        })
    }
}

fn flat_relative(blob: BlobName) -> PathBuf {
    Path::new(BLOBS).join(blob.to_string())
}

fn sharded_relative(blob: BlobName) -> PathBuf {
    let name = blob.to_string();
    Path::new(BLOBS)
        .join(&name[0..2])
        .join(&name[2..4])
        .join(&name)
}

fn shard_dir(root: &Path, blob: BlobName) -> PathBuf {
    let name = blob.to_string();
    root.join(BLOBS).join(&name[0..2]).join(&name[2..4])
}

fn ensure_shard_dirs(root: &Path, blob: BlobName) -> io::Result<PathBuf> {
    let name = blob.to_string();
    let blobs = root.join(BLOBS);
    let level1 = blobs.join(&name[0..2]);
    let level1_new = !level1.exists();
    create_directory(&level1)?;
    if level1_new {
        sync_directory(&blobs)?;
    }
    let level2 = level1.join(&name[2..4]);
    let level2_new = !level2.exists();
    create_directory(&level2)?;
    if level2_new {
        sync_directory(&level1)?;
    }
    Ok(level2)
}

fn is_shard_dir(name: &str) -> bool {
    name.len() == 2
        && name
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[async_trait]
impl ArtifactBytes for ArtifactFiles {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
        self.run(move |root| {
            let dir = ensure_shard_dirs(root, blob)?;
            let mut file = open_beneath(root, &sharded_relative(blob), OpenMode::CreateNew)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            sync_directory(&dir)
        })
        .await
    }

    async fn read(
        &self,
        blob: BlobName,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BytesError> {
        self.run(move |root| {
            let mut file = match open_beneath(root, &sharded_relative(blob), OpenMode::Read) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    open_beneath(root, &flat_relative(blob), OpenMode::Read)?
                }
                Err(error) => return Err(error),
            };
            if i64::try_from(offset).is_err() {
                return Ok(Vec::new());
            }
            file.seek(SeekFrom::Start(offset))?;
            let mut bytes = Vec::new();
            file.take(max_bytes as u64).read_to_end(&mut bytes)?;
            Ok(bytes)
        })
        .await
    }

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
        self.run(
            move |root| match remove_file_beneath(root, &sharded_relative(blob)) {
                Ok(()) => sync_directory(&shard_dir(root, blob)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    remove_file_beneath(root, &flat_relative(blob))?;
                    sync_directory(&root.join(BLOBS))
                }
                Err(error) => Err(error),
            },
        )
        .await
    }

    async fn list(&self) -> Result<Vec<BlobName>, BytesError> {
        self.run(|root| {
            let mut blobs = Vec::new();
            for entry in std::fs::read_dir(root.join(BLOBS))? {
                let entry = entry?;
                let name = entry.file_name();
                let Some(text) = name.to_str() else {
                    continue;
                };
                if let Some(blob) = BlobName::parse(text) {
                    blobs.push(blob);
                } else if is_shard_dir(text) && entry.file_type()?.is_dir() {
                    for sub in std::fs::read_dir(entry.path())? {
                        let sub = sub?;
                        let sub_name = sub.file_name();
                        let Some(sub_text) = sub_name.to_str() else {
                            continue;
                        };
                        if !is_shard_dir(sub_text) || !sub.file_type()?.is_dir() {
                            continue;
                        }
                        for leaf in std::fs::read_dir(sub.path())? {
                            if let Some(blob) = leaf?.file_name().to_str().and_then(BlobName::parse)
                            {
                                blobs.push(blob);
                            }
                        }
                    }
                }
            }
            Ok(blobs)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sharded_put_and_legacy_flat_fallback_both_work() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("artifacts");
        let files = ArtifactFiles::open(root.clone()).unwrap();

        let sharded = BlobName::fresh();
        files.put(sharded, b"sharded-bytes".to_vec()).await.unwrap();
        assert!(root.join(sharded_relative(sharded)).is_file());
        assert!(!root.join(flat_relative(sharded)).exists());
        assert_eq!(files.read(sharded, 0, 64).await.unwrap(), b"sharded-bytes");

        let legacy = BlobName::fresh();
        open_beneath(&root, &flat_relative(legacy), OpenMode::CreateNew)
            .unwrap()
            .write_all(b"legacy-bytes")
            .unwrap();
        assert_eq!(files.read(legacy, 0, 64).await.unwrap(), b"legacy-bytes");

        let mut listed = files.list().await.unwrap();
        listed.sort();
        let mut expected = vec![sharded, legacy];
        expected.sort();
        assert_eq!(listed, expected);

        files.remove(sharded).await.unwrap();
        files.remove(legacy).await.unwrap();
        assert!(files.list().await.unwrap().is_empty());
    }
}
