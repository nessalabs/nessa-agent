use async_trait::async_trait;
use nessa_aws::{
    s3::{S3Bucket, S3Error, ServerSideEncryption},
    AwsCredentials,
};
use nessa_docs::{
    application::DocCheckpoints,
    domain::{
        checkpoint_file_name, parse_checkpoint_seq, validate_checkpoint_doc_segment,
        CheckpointError, CheckpointRecord, DocId,
    },
};
use nessa_docs_core::binary_sync::MAX_FRAME_PAYLOAD;
use std::{sync::Arc, time::Duration};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const DEFAULT_CHECKPOINT_PREFIX: &str = "checkpoints";
const DEFAULT_CONCURRENT: usize = 32;
const S3_CALL_TIMEOUT: Duration = Duration::from_secs(30);

fn read_trimmed(read: &impl Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    read(name)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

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

    pub fn with_tenant_prefix(mut self, tenant: impl AsRef<str>) -> Self {
        self.prefix = crate::join_tenant_prefix(tenant.as_ref(), &self.prefix);
        self
    }

    pub fn with_concurrency(mut self, max_concurrent: usize) -> Self {
        self.in_flight = Arc::new(Semaphore::new(max_concurrent.max(1)));
        self
    }

    pub fn from_env_vars(
        read: impl Fn(&str) -> Option<String>,
        credentials: impl FnOnce() -> Result<Arc<dyn AwsCredentials>, String>,
    ) -> Result<Option<Self>, String> {
        let Some(bucket) = read_trimmed(&read, "NESSA_ARTIFACT_BUCKET") else {
            return Ok(None);
        };
        let Some(region) = read_trimmed(&read, "NESSA_ARTIFACT_REGION") else {
            return Err("NESSA_ARTIFACT_REGION is not set".into());
        };
        let endpoint = read_trimmed(&read, "NESSA_ARTIFACT_ENDPOINT")
            .or_else(|| read_trimmed(&read, "AWS_ENDPOINT_URL"));
        let sse = ServerSideEncryption::from_env_vars(&read)?;
        let keys = credentials()?;
        let s3 = S3Bucket::new(&bucket, &region, endpoint.as_deref(), keys, S3_CALL_TIMEOUT)
            .map_err(|error| error.to_string())?
            .with_sse(sse);
        let prefix = match read_trimmed(&read, "NESSA_ARTIFACT_PREFIX")
            .as_deref()
            .map(|value| value.trim_matches('/'))
            .filter(|value| !value.is_empty())
        {
            Some(base) => format!("{base}/{DEFAULT_CHECKPOINT_PREFIX}"),
            None => DEFAULT_CHECKPOINT_PREFIX.to_owned(),
        };
        let checkpoints = Self::with_prefix(Arc::new(s3), prefix);
        Ok(Some(match read_trimmed(&read, "NESSA_DEPLOYMENT_ID") {
            Some(deployment) => checkpoints.with_tenant_prefix(deployment),
            None => checkpoints,
        }))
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_aws::{AwsKeys, SecretValue, StaticKeys};

    fn test_keys() -> Result<Arc<dyn AwsCredentials>, String> {
        Ok(Arc::new(StaticKeys(AwsKeys {
            access_key: "test".into(),
            secret_key: SecretValue::new("test"),
            session_token: None,
            expires_at_ms: None,
        })))
    }

    #[test]
    fn from_env_vars_validates_bucket_region_and_prefix() {
        assert!(S3DocCheckpoints::from_env_vars(|_| None, test_keys)
            .unwrap()
            .is_none());
        assert!(S3DocCheckpoints::from_env_vars(
            |name| match name {
                "NESSA_ARTIFACT_BUCKET" => Some("bucket".into()),
                _ => None,
            },
            test_keys,
        )
        .is_err());
        let configured = S3DocCheckpoints::from_env_vars(
            |name| match name {
                "NESSA_ARTIFACT_BUCKET" => Some("bucket".into()),
                "NESSA_ARTIFACT_REGION" => Some("us-east-1".into()),
                "NESSA_ARTIFACT_PREFIX" => Some("tenant/blobs".into()),
                "NESSA_ARTIFACT_ENDPOINT" => Some("http://127.0.0.1:4566".into()),
                _ => None,
            },
            test_keys,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            configured.key_for(&DocId::new("doc-1"), 7).unwrap(),
            "tenant/blobs/checkpoints/doc-1/c00000000000000000007.yrs"
        );
    }
}
