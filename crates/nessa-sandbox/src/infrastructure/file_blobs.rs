//! Snapshots as files in one folder, for the local-process provider and the
//! fake Machines API in tests. Addresses are `file://` URLs, which the runner
//! reads and writes directly.
use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::{
    application::{PresignedDownload, PresignedUpload, SandboxError, SnapshotBlobs},
    domain::SnapshotRef,
};

pub struct FileSnapshotBlobs {
    folder: PathBuf,
}

impl FileSnapshotBlobs {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    pub fn path(&self, id: &str) -> Result<PathBuf, SandboxError> {
        let plain = !id.is_empty()
            && id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if !plain {
            return Err(SandboxError::InvalidSpec(format!(
                "snapshot id {id:?} is not a plain name"
            )));
        }
        Ok(self.folder.join(format!("{id}.archive")))
    }
}

pub fn file_url(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// The path of a `file://` URL this module made.
pub fn url_path(url: &str) -> Option<&Path> {
    url.strip_prefix("file://").map(Path::new)
}

#[async_trait]
impl SnapshotBlobs for FileSnapshotBlobs {
    async fn upload(&self, id: &str, max_bytes: u64) -> Result<PresignedUpload, SandboxError> {
        tokio::fs::create_dir_all(&self.folder)
            .await
            .map_err(|error| SandboxError::Unavailable(format!("snapshot folder: {error}")))?;
        Ok(PresignedUpload {
            url: file_url(&self.path(id)?),
            expires_at_ms: u64::MAX,
            max_bytes,
        })
    }

    async fn download(&self, snapshot: &SnapshotRef) -> Result<PresignedDownload, SandboxError> {
        let path = self.path(&snapshot.id)?;
        match tokio::fs::metadata(&path).await {
            Ok(_) => Ok(PresignedDownload {
                url: file_url(&path),
                expires_at_ms: u64::MAX,
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(SandboxError::NotFound)
            }
            Err(error) => Err(SandboxError::Unavailable(format!("snapshot: {error}"))),
        }
    }

    async fn delete(&self, snapshot: &SnapshotRef) -> Result<(), SandboxError> {
        match tokio::fs::remove_file(self.path(&snapshot.id)?).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(SandboxError::Unavailable(format!("snapshot: {error}"))),
        }
    }
}
