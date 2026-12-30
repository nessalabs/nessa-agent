use crate::application::{ArtifactBytes, BytesError, ListedBlob};
use crate::domain::BlobName;
use async_trait::async_trait;
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

struct MemoryBlob {
    bytes: Vec<u8>,
    modified_ms: Option<u64>,
}

#[derive(Default)]
pub struct MemoryBytes(Mutex<HashMap<BlobName, MemoryBlob>>);

impl MemoryBytes {
    fn files(&self) -> MutexGuard<'_, HashMap<BlobName, MemoryBlob>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_modified_ms(&self, blob: BlobName, modified_ms: Option<u64>) {
        if let Some(entry) = self.files().get_mut(&blob) {
            entry.modified_ms = modified_ms;
        }
    }
}

#[async_trait]
impl ArtifactBytes for MemoryBytes {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
        let modified_ms = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok());
        self.files().insert(blob, MemoryBlob { bytes, modified_ms });
        Ok(())
    }

    async fn read(
        &self,
        blob: BlobName,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BytesError> {
        let files = self.files();
        let bytes = &files.get(&blob).ok_or(BytesError::Missing)?.bytes;
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let end = start.saturating_add(max_bytes).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
        self.files()
            .remove(&blob)
            .map(|_| ())
            .ok_or(BytesError::Missing)
    }

    async fn list(&self) -> Result<Vec<ListedBlob>, BytesError> {
        Ok(self
            .files()
            .iter()
            .map(|(&blob, entry)| ListedBlob {
                blob,
                modified_ms: entry.modified_ms,
            })
            .collect())
    }
}
