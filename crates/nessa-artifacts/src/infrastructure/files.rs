use crate::application::{ArtifactBytes, BytesError};
use crate::domain::BlobName;
use async_trait::async_trait;
use nessa_local_storage::{
    create_directory, open_beneath, remove_file_beneath, sync_directory, OpenMode, PrivateTempFile,
};
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::sync::Semaphore;

const BLOBS: &str = "blobs";
const INCOMING: &str = "incoming";
const CONCURRENT: usize = 4;

#[derive(Clone)]
pub struct ArtifactFiles {
    root: PathBuf,
    blocking: Arc<Semaphore>,
}

impl ArtifactFiles {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        for directory in [root.clone(), root.join(BLOBS), root.join(INCOMING)] {
            create_directory(&directory)?;
        }
        PrivateTempFile::clear_stale(&root.join(INCOMING))?;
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
            _ => BytesError::Unavailable(error.to_string()),
        })
    }
}

fn relative(blob: BlobName) -> PathBuf {
    Path::new(BLOBS).join(blob.to_string())
}

#[async_trait]
impl ArtifactBytes for ArtifactFiles {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
        self.run(move |root| {
            let mut file = PrivateTempFile::new_in(&root.join(INCOMING))?;
            file.as_file_mut().write_all(&bytes)?;
            file.as_file().sync_all()?;
            file.publish(&root.join(relative(blob)))?;
            sync_directory(&root.join(BLOBS))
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
            let mut file = open_beneath(root, &relative(blob), OpenMode::Read)?;
            file.seek(SeekFrom::Start(offset))?;
            let mut bytes = Vec::new();
            file.take(max_bytes as u64).read_to_end(&mut bytes)?;
            Ok(bytes)
        })
        .await
    }

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
        self.run(move |root| {
            remove_file_beneath(root, &relative(blob))?;
            sync_directory(&root.join(BLOBS))
        })
        .await
    }

    async fn list(&self) -> Result<Vec<BlobName>, BytesError> {
        self.run(|root| {
            let mut blobs = Vec::new();
            for entry in std::fs::read_dir(root.join(BLOBS))? {
                if let Some(blob) = entry?.file_name().to_str().and_then(BlobName::parse) {
                    blobs.push(blob);
                }
            }
            Ok(blobs)
        })
        .await
    }
}
