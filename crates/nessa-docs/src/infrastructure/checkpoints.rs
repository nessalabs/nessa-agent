use crate::{
    application::DocCheckpoints,
    domain::{
        checkpoint_file_name, parse_checkpoint_seq, validate_checkpoint_doc_segment,
        CheckpointError, CheckpointRecord, DocId,
    },
};
use async_trait::async_trait;
use nessa_docs_core::binary_sync::MAX_FRAME_PAYLOAD;
use std::path::{Path, PathBuf};
use tokio::{fs, io::AsyncWriteExt};

const LATEST_RETRY_ATTEMPTS: usize = 8;

#[derive(Clone, Debug)]
pub struct LocalDocCheckpoints {
    root: PathBuf,
}

impl LocalDocCheckpoints {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn checkpoints_root(&self) -> PathBuf {
        self.root.join("checkpoints")
    }

    fn doc_dir(&self, doc: &DocId) -> Result<PathBuf, CheckpointError> {
        let segment = validate_checkpoint_doc_segment(doc)?;
        Ok(self.checkpoints_root().join(segment))
    }

    fn checkpoint_path(&self, dir: &Path, seq: u64) -> Result<PathBuf, CheckpointError> {
        let name = checkpoint_file_name(seq).ok_or(CheckpointError::InvalidSeq)?;
        Ok(dir.join(name))
    }
}

fn random_suffix() -> Result<String, CheckpointError> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| CheckpointError::Unavailable(e.to_string()))?;
    Ok(format!("{:016x}", u64::from_be_bytes(bytes)))
}

#[cfg(unix)]
async fn sync_dir(path: &Path) -> Result<(), CheckpointError> {
    let dir = fs::File::open(path)
        .await
        .map_err(|e| CheckpointError::Unavailable(e.to_string()))?;
    dir.sync_all()
        .await
        .map_err(|e| CheckpointError::Unavailable(e.to_string()))
}

#[cfg(not(unix))]
async fn sync_dir(_path: &Path) -> Result<(), CheckpointError> {
    Ok(())
}

#[async_trait]
impl DocCheckpoints for LocalDocCheckpoints {
    async fn write_checkpoint(
        &self,
        doc: &DocId,
        record: &CheckpointRecord,
    ) -> Result<(), CheckpointError> {
        let checkpoints_root = self.checkpoints_root();
        let dir = self.doc_dir(doc)?;
        let root_existed = fs::try_exists(&checkpoints_root)
            .await
            .map_err(|e| CheckpointError::Unavailable(e.to_string()))?;
        let dir_existed = fs::try_exists(&dir)
            .await
            .map_err(|e| CheckpointError::Unavailable(e.to_string()))?;
        fs::create_dir_all(&dir)
            .await
            .map_err(|e| CheckpointError::Unavailable(e.to_string()))?;
        if !root_existed {
            if let Some(parent) = checkpoints_root.parent() {
                if fs::try_exists(parent).await.unwrap_or(false) {
                    sync_dir(parent).await?;
                }
            }
        }
        if !dir_existed {
            sync_dir(&checkpoints_root).await?;
        }
        let target = self.checkpoint_path(&dir, record.seq())?;
        let tmp = dir.join(format!(".tmp.{}.{}", record.seq(), random_suffix()?));
        let write_result = async {
            let mut file = fs::File::create(&tmp).await?;
            file.write_all(record.bytes()).await?;
            file.sync_all().await
        }
        .await;
        if let Err(e) = write_result {
            let _ = fs::remove_file(&tmp).await;
            return Err(CheckpointError::Unavailable(e.to_string()));
        }
        if let Err(e) = fs::rename(&tmp, &target).await {
            let _ = fs::remove_file(&tmp).await;
            return Err(CheckpointError::Unavailable(e.to_string()));
        }
        sync_dir(&dir).await
    }

    async fn latest_checkpoint(
        &self,
        doc: &DocId,
    ) -> Result<Option<CheckpointRecord>, CheckpointError> {
        let dir = self.doc_dir(doc)?;
        for _ in 0..LATEST_RETRY_ATTEMPTS {
            let seqs = self.list_checkpoints(doc).await?;
            let Some(&latest) = seqs.last() else {
                return Ok(None);
            };
            let path = self.checkpoint_path(&dir, latest)?;
            let meta = match fs::metadata(&path).await {
                Ok(meta) => meta,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(CheckpointError::Unavailable(e.to_string())),
            };
            if meta.len() as usize > MAX_FRAME_PAYLOAD {
                return Err(CheckpointError::PayloadTooLarge {
                    size: meta.len() as usize,
                    max: MAX_FRAME_PAYLOAD,
                });
            }
            let bytes = match fs::read(&path).await {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(CheckpointError::Unavailable(e.to_string())),
            };
            return CheckpointRecord::new(latest, bytes).map(Some);
        }
        Err(CheckpointError::Unavailable(
            "latest checkpoint concurrently pruned during read".into(),
        ))
    }

    async fn list_checkpoints(&self, doc: &DocId) -> Result<Vec<u64>, CheckpointError> {
        let dir = self.doc_dir(doc)?;
        let mut entries = match fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(CheckpointError::Unavailable(e.to_string())),
        };
        let mut seqs = Vec::new();
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| CheckpointError::Unavailable(e.to_string()))?
        {
            if let Some(name) = entry.file_name().to_str() {
                if let Some(seq) = parse_checkpoint_seq(name) {
                    seqs.push(seq);
                }
            }
        }
        seqs.sort_unstable();
        Ok(seqs)
    }

    async fn prune_old(&self, doc: &DocId, keep_last: usize) -> Result<usize, CheckpointError> {
        if keep_last == 0 {
            return Err(CheckpointError::InvalidPolicy);
        }
        let seqs = self.list_checkpoints(doc).await?;
        if seqs.len() <= keep_last {
            return Ok(0);
        }
        let dir = self.doc_dir(doc)?;
        let delete_count = seqs.len() - keep_last;
        let mut deleted = 0usize;
        for &seq in &seqs[..delete_count] {
            let path = self.checkpoint_path(&dir, seq)?;
            match fs::remove_file(&path).await {
                Ok(()) => deleted += 1,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(CheckpointError::Unavailable(e.to_string())),
            }
        }
        Ok(deleted)
    }
}
