use crate::application::{ArtifactBytes, BytesError, ListedBlob};
use crate::domain::BlobName;
use async_trait::async_trait;
use nessa_local_storage::{
    create_directory, is_replaced_file, open_beneath, remove_file_beneath, sync_directory, OpenMode,
};
use std::{
    collections::HashSet,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::Semaphore;

const BLOBS: &str = "blobs";
const CONCURRENT: usize = 16;

#[derive(Default)]
struct SyncedShards {
    level1: HashSet<[u8; 2]>,
    level2: HashSet<[u8; 4]>,
}

#[derive(Clone)]
pub struct ArtifactFiles {
    root: PathBuf,
    blocking: Arc<Semaphore>,
    synced: Arc<Mutex<SyncedShards>>,
}

impl ArtifactFiles {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        for directory in [root.clone(), root.join(BLOBS)] {
            create_directory(&directory)?;
        }
        let synced = Arc::new(Mutex::new(SyncedShards::default()));
        migrate_flat_blobs(&root, &synced)?;
        Ok(Self {
            root,
            blocking: Arc::new(Semaphore::new(CONCURRENT)),
            synced,
        })
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path, &Mutex<SyncedShards>) -> io::Result<T> + Send + 'static,
    ) -> Result<T, BytesError> {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| BytesError::Unavailable("closed".into()))?;
        let root = self.root.clone();
        let synced = Arc::clone(&self.synced);
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&root, &synced)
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

// Guarantees every writer waits until both shard parent directories are created and fsynced
// before acknowledging a blob write; failed syncs are not recorded so retries re-sync.
fn ensure_shard_dirs(
    root: &Path,
    blob: BlobName,
    synced: &Mutex<SyncedShards>,
) -> io::Result<PathBuf> {
    let name = blob.to_string();
    let bytes = name.as_bytes();
    let key1 = [bytes[0], bytes[1]];
    let key2 = [bytes[0], bytes[1], bytes[2], bytes[3]];
    let blobs = root.join(BLOBS);
    let level1 = blobs.join(&name[0..2]);
    let level2 = level1.join(&name[2..4]);
    let mut state = synced.lock().unwrap_or_else(PoisonError::into_inner);
    if !state.level1.contains(&key1) {
        create_directory(&level1)?;
        sync_directory(&blobs)?;
        state.level1.insert(key1);
    }
    if !state.level2.contains(&key2) {
        create_directory(&level2)?;
        sync_directory(&level1)?;
        state.level2.insert(key2);
    }
    Ok(level2)
}

// One-time boundary conversion from legacy flat `blobs/<blob>` files to 2-level sharded layout.
fn migrate_flat_blobs(root: &Path, synced: &Mutex<SyncedShards>) -> io::Result<()> {
    let blobs = root.join(BLOBS);
    let mut moved_any = false;
    for entry in std::fs::read_dir(&blobs)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(blob) = name.to_str().and_then(BlobName::parse) else {
            continue;
        };
        let target_dir = ensure_shard_dirs(root, blob, synced)?;
        let target = root.join(sharded_relative(blob));
        std::fs::rename(entry.path(), &target)?;
        sync_directory(&target_dir)?;
        moved_any = true;
    }
    if moved_any {
        sync_directory(&blobs)?;
    }
    Ok(())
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
        self.run(move |root, synced| {
            let dir = ensure_shard_dirs(root, blob, synced)?;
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
        self.run(move |root, _| {
            let mut file = open_beneath(root, &sharded_relative(blob), OpenMode::Read)?;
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
        self.run(move |root, _| {
            remove_file_beneath(root, &sharded_relative(blob))?;
            sync_directory(&shard_dir(root, blob))
        })
        .await
    }

    async fn list(&self) -> Result<Vec<ListedBlob>, BytesError> {
        self.run(|root, _| {
            let mut blobs = Vec::new();
            for entry in std::fs::read_dir(root.join(BLOBS))? {
                let entry = entry?;
                let name = entry.file_name();
                let Some(text) = name.to_str() else {
                    continue;
                };
                if !is_shard_dir(text) || !entry.file_type()?.is_dir() {
                    continue;
                }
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
                        let leaf = leaf?;
                        if let Some(blob) = leaf.file_name().to_str().and_then(BlobName::parse) {
                            let modified_ms = leaf
                                .metadata()
                                .ok()
                                .and_then(|meta| meta.modified().ok())
                                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                                .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok());
                            blobs.push(ListedBlob { blob, modified_ms });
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
    async fn open_migrates_flat_blobs_and_uses_sharded_layout() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("artifacts");
        create_directory(&root).unwrap();
        create_directory(&root.join(BLOBS)).unwrap();

        let legacy = BlobName::fresh();
        let flat = Path::new(BLOBS).join(legacy.to_string());
        open_beneath(&root, &flat, OpenMode::CreateNew)
            .unwrap()
            .write_all(b"legacy-bytes")
            .unwrap();

        let files = ArtifactFiles::open(root.clone()).unwrap();
        assert!(!root.join(&flat).exists());
        assert!(root.join(sharded_relative(legacy)).is_file());
        assert_eq!(files.read(legacy, 0, 64).await.unwrap(), b"legacy-bytes");

        let sharded = BlobName::fresh();
        files.put(sharded, b"sharded-bytes".to_vec()).await.unwrap();
        assert!(root.join(sharded_relative(sharded)).is_file());
        assert_eq!(files.read(sharded, 0, 64).await.unwrap(), b"sharded-bytes");

        let entries = files.list().await.unwrap();
        assert!(entries.iter().all(|entry| entry.modified_ms.is_some()));
        let mut listed: Vec<BlobName> = entries.into_iter().map(|entry| entry.blob).collect();
        listed.sort();
        let mut expected = vec![sharded, legacy];
        expected.sort();
        assert_eq!(listed, expected);

        files.remove(sharded).await.unwrap();
        files.remove(legacy).await.unwrap();
        assert!(files.list().await.unwrap().is_empty());
    }
}
