use async_trait::async_trait;
use nessa_aws::s3::{S3Bucket, S3Error};
use nessa_docs::{
    application::DocCheckpoints,
    domain::{
        checkpoint_file_name, parse_checkpoint_seq, validate_checkpoint_doc_segment,
        CheckpointError, CheckpointRecord, DocId,
    },
};
use nessa_docs_core::binary_sync::MAX_FRAME_PAYLOAD;
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const DEFAULT_CHECKPOINT_PREFIX: &str = "checkpoints";
const DEFAULT_CONCURRENT: usize = 32;

#[derive(Clone)]
pub struct S3DocCheckpoints {
    bucket: Arc<S3Bucket>,
    prefix: String,
    in_flight: Arc<Semaphore>,
}

impl S3DocCheckpoints {
    pub fn new(bucket: Arc<S3Bucket>) -> Self {
        Self::with_prefix(bucket, DEFAULT_CHECKPOINT_PREFIX)
    }

    pub fn with_prefix(bucket: Arc<S3Bucket>, prefix: impl Into<String>) -> Self {
        let prefix = prefix.into().trim_matches('/').to_owned();
        let prefix = if prefix.is_empty() {
            DEFAULT_CHECKPOINT_PREFIX.to_owned()
        } else {
            prefix
        };
        Self {
            bucket,
            prefix,
            in_flight: Arc::new(Semaphore::new(DEFAULT_CONCURRENT)),
        }
    }

    pub fn try_with_prefix(
        bucket: Arc<S3Bucket>,
        prefix: impl Into<String>,
    ) -> Result<Self, S3Error> {
        let prefix = crate::validate_prefix(prefix, DEFAULT_CHECKPOINT_PREFIX)?;
        Ok(Self {
            bucket,
            prefix,
            in_flight: Arc::new(Semaphore::new(DEFAULT_CONCURRENT)),
        })
    }

    pub fn with_concurrency(mut self, max_concurrent: usize) -> Self {
        self.in_flight = Arc::new(Semaphore::new(max_concurrent.max(1)));
        self
    }

    pub fn key_for(&self, doc: &DocId, seq: u64) -> Result<String, CheckpointError> {
        let segment = validate_checkpoint_doc_segment(doc)?;
        let file = checkpoint_file_name(seq).ok_or(CheckpointError::InvalidSeq)?;
        Ok(format!("{}/{segment}/{file}", self.prefix))
    }

    fn doc_prefix(&self, doc: &DocId) -> Result<String, CheckpointError> {
        let segment = validate_checkpoint_doc_segment(doc)?;
        Ok(format!("{}/{segment}/", self.prefix))
    }

    async fn permit(&self) -> Result<OwnedSemaphorePermit, CheckpointError> {
        self.in_flight
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| CheckpointError::Unavailable("s3 checkpoint semaphore closed".into()))
    }
}

fn map_s3_error(error: S3Error) -> CheckpointError {
    CheckpointError::Unavailable(error.to_string())
}

#[async_trait]
impl DocCheckpoints for S3DocCheckpoints {
    async fn write_checkpoint(
        &self,
        doc: &DocId,
        record: &CheckpointRecord,
    ) -> Result<(), CheckpointError> {
        let _permit = self.permit().await?;
        let key = self.key_for(doc, record.seq())?;
        self.bucket
            .put(&key, record.bytes().to_vec())
            .await
            .map_err(map_s3_error)
    }

    async fn latest_checkpoint(
        &self,
        doc: &DocId,
    ) -> Result<Option<CheckpointRecord>, CheckpointError> {
        for _ in 0..8 {
            let seqs = self.list_checkpoints(doc).await?;
            let Some(&latest) = seqs.last() else {
                return Ok(None);
            };
            let _permit = self.permit().await?;
            let key = self.key_for(doc, latest)?;
            let Some(bytes) = self
                .bucket
                .get_range(&key, 0, MAX_FRAME_PAYLOAD + 1)
                .await
                .map_err(map_s3_error)?
            else {
                continue;
            };
            return CheckpointRecord::new(latest, bytes).map(Some);
        }
        Err(CheckpointError::Unavailable(
            "latest checkpoint concurrently pruned during read".into(),
        ))
    }

    async fn list_checkpoints(&self, doc: &DocId) -> Result<Vec<u64>, CheckpointError> {
        let _permit = self.permit().await?;
        let prefix = self.doc_prefix(doc)?;
        let objects = self.bucket.list(&prefix).await.map_err(map_s3_error)?;
        let mut seqs: Vec<u64> = objects
            .into_iter()
            .filter_map(|obj| obj.key.strip_prefix(&prefix).and_then(parse_checkpoint_seq))
            .collect();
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
        let delete_count = seqs.len() - keep_last;
        let mut deleted = 0usize;
        for &seq in &seqs[..delete_count] {
            let _permit = self.permit().await?;
            let key = self.key_for(doc, seq)?;
            self.bucket.delete(&key).await.map_err(map_s3_error)?;
            deleted += 1;
        }
        Ok(deleted)
    }
}
