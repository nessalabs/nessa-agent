#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod checkpoints;

pub use checkpoints::S3DocCheckpoints;

use async_trait::async_trait;
use nessa_artifacts::{
    application::{ArtifactBytes, BytesError, ListedBlob},
    domain::BlobName,
};
use nessa_aws::s3::{S3Bucket, S3Error, MAX_MULTIPART_PART};
use std::{sync::Arc, time::Duration};
use tokio::sync::Semaphore;

const DEFAULT_PREFIX: &str = "blobs";
const DEFAULT_CONCURRENT: usize = 32;
pub const DEFAULT_SWEEP_GRACE: Duration = Duration::from_secs(10 * 60);
pub const MULTIPART_THRESHOLD: usize = 8 * 1024 * 1024;
pub const MULTIPART_PART_SIZE: usize = 8 * 1024 * 1024;

/// S3-compatible `ArtifactBytes` adapter for multi-tenant Nessa Cloud cells (ADR 3132).
///
/// Keys are sharded across a 2-level hex prefix (`<prefix>/<b0..2>/<b2..4>/<blob>`) to spread
/// S3 request partitions evenly across high-throughput workloads.
#[derive(Clone)]
pub struct S3ArtifactBytes {
    bucket: Arc<S3Bucket>,
    prefix: String,
    in_flight: Arc<Semaphore>,
    sweep_grace: Duration,
    multipart_threshold: usize,
    multipart_part_size: usize,
}

pub(crate) fn validate_prefix(raw: impl Into<String>, default: &str) -> Result<String, S3Error> {
    let trimmed = raw.into().trim_matches('/').to_owned();
    let prefix = if trimmed.is_empty() {
        default.to_owned()
    } else {
        trimmed
    };
    let valid = prefix
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..")
        && prefix.bytes().all(|byte| byte.is_ascii_graphic());
    if !valid {
        return Err(S3Error::Key(prefix));
    }
    Ok(prefix)
}

impl S3ArtifactBytes {
    pub fn new(bucket: Arc<S3Bucket>) -> Self {
        Self::with_prefix(bucket, DEFAULT_PREFIX)
    }

    pub fn with_prefix(bucket: Arc<S3Bucket>, prefix: impl Into<String>) -> Self {
        let prefix = prefix.into().trim_matches('/').to_owned();
        let prefix = if prefix.is_empty() {
            DEFAULT_PREFIX.to_owned()
        } else {
            prefix
        };
        Self {
            bucket,
            prefix,
            in_flight: Arc::new(Semaphore::new(DEFAULT_CONCURRENT)),
            sweep_grace: DEFAULT_SWEEP_GRACE,
            multipart_threshold: MULTIPART_THRESHOLD,
            multipart_part_size: MULTIPART_PART_SIZE,
        }
    }

    pub fn try_with_prefix(
        bucket: Arc<S3Bucket>,
        prefix: impl Into<String>,
    ) -> Result<Self, S3Error> {
        let prefix = validate_prefix(prefix, DEFAULT_PREFIX)?;
        Ok(Self {
            bucket,
            prefix,
            in_flight: Arc::new(Semaphore::new(DEFAULT_CONCURRENT)),
            sweep_grace: DEFAULT_SWEEP_GRACE,
            multipart_threshold: MULTIPART_THRESHOLD,
            multipart_part_size: MULTIPART_PART_SIZE,
        })
    }

    pub fn with_concurrency(mut self, max_concurrent: usize) -> Self {
        self.in_flight = Arc::new(Semaphore::new(max_concurrent.max(1)));
        self
    }

    pub fn with_sweep_grace(mut self, grace: Duration) -> Self {
        self.sweep_grace = grace;
        self
    }

    pub fn with_multipart(mut self, threshold: usize, part_size: usize) -> Self {
        self.multipart_threshold = threshold;
        self.multipart_part_size = part_size.max(1);
        self
    }

    pub fn key_for(&self, blob: BlobName) -> String {
        let name = blob.to_string();
        format!("{}/{}/{}/{}", self.prefix, &name[0..2], &name[2..4], name)
    }

    fn list_prefix(&self) -> String {
        format!("{}/", self.prefix)
    }

    async fn permit(&self) -> Result<tokio::sync::OwnedSemaphorePermit, BytesError> {
        self.in_flight
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| BytesError::Unavailable("s3 semaphore closed".into()))
    }

    async fn abort_multipart(&self, key: &str, upload_id: &str) {
        if let Err(error) = self.bucket.abort_multipart_upload(key, upload_id).await {
            tracing::warn!(%key, %upload_id, %error, "failed to abort s3 multipart upload");
        }
    }

    async fn put_multipart(&self, key: &str, bytes: Vec<u8>) -> Result<(), BytesError> {
        let part_count = bytes.len().div_ceil(self.multipart_part_size);
        if part_count > usize::from(MAX_MULTIPART_PART) {
            return Err(BytesError::Unavailable(
                "artifact exceeds s3 multipart part limit".into(),
            ));
        }
        let upload_id = self
            .bucket
            .create_multipart_upload(key)
            .await
            .map_err(map_s3_error)?;
        let mut parts = Vec::with_capacity(part_count);
        for (idx, chunk) in bytes.chunks(self.multipart_part_size).enumerate() {
            let part_number = (idx + 1) as u16;
            match self
                .bucket
                .upload_part(key, &upload_id, part_number, chunk.to_vec())
                .await
            {
                Ok(part) => parts.push(part),
                Err(error) => {
                    self.abort_multipart(key, &upload_id).await;
                    return Err(map_s3_error(error));
                }
            }
        }
        if let Err(error) = self
            .bucket
            .complete_multipart_upload(key, &upload_id, &parts)
            .await
        {
            self.abort_multipart(key, &upload_id).await;
            return Err(map_s3_error(error));
        }
        Ok(())
    }
}

fn map_s3_error(error: S3Error) -> BytesError {
    match error {
        S3Error::Refused { status: 404 } => BytesError::Missing,
        other => BytesError::Unavailable(other.to_string()),
    }
}

#[async_trait]
impl ArtifactBytes for S3ArtifactBytes {
    async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
        let _permit = self.permit().await?;
        let key = self.key_for(blob);
        if bytes.len() > self.multipart_threshold {
            self.put_multipart(&key, bytes).await
        } else {
            self.bucket.put(&key, bytes).await.map_err(map_s3_error)
        }
    }

    async fn read(
        &self,
        blob: BlobName,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BytesError> {
        let _permit = self.permit().await?;
        let key = self.key_for(blob);
        self.bucket
            .get_range(&key, offset, max_bytes)
            .await
            .map_err(map_s3_error)?
            .ok_or(BytesError::Missing)
    }

    async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
        let _permit = self.permit().await?;
        let key = self.key_for(blob);
        self.bucket.delete(&key).await.map_err(map_s3_error)
    }

    async fn list(&self) -> Result<Vec<ListedBlob>, BytesError> {
        let _permit = self.permit().await?;
        let objects = self
            .bucket
            .list(&self.list_prefix())
            .await
            .map_err(map_s3_error)?;
        let blobs = objects
            .into_iter()
            .filter_map(|object| {
                let blob = object.key.rsplit('/').next().and_then(BlobName::parse)?;
                (object.key == self.key_for(blob)).then_some(ListedBlob {
                    blob,
                    modified_ms: Some(object.modified_ms),
                })
            })
            .collect();
        Ok(blobs)
    }

    fn sweep_grace(&self) -> Duration {
        self.sweep_grace
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_aws::{AwsKeys, SecretValue, StaticKeys};
    use std::time::Duration;

    fn dummy_bucket() -> Arc<S3Bucket> {
        let creds = Arc::new(StaticKeys(AwsKeys {
            access_key: "test".into(),
            secret_key: SecretValue::new("test"),
            session_token: None,
            expires_at_ms: None,
        }));
        Arc::new(
            S3Bucket::new(
                "test-bucket",
                "us-east-1",
                Some("http://127.0.0.1:4566"),
                creds,
                Duration::from_secs(5),
            )
            .unwrap(),
        )
    }

    #[test]
    fn try_with_prefix_validates_segments() {
        let bucket = dummy_bucket();
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "/blobs/").is_ok());
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "").is_ok());
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "a/b").is_ok());
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "blobs/../secret").is_err());
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "blobs/./x").is_err());
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "blobs//nested").is_err());
        assert!(S3ArtifactBytes::try_with_prefix(bucket.clone(), "blobs with space").is_err());
        assert!(S3DocCheckpoints::try_with_prefix(bucket.clone(), "cp/../bad").is_err());
        assert!(S3DocCheckpoints::try_with_prefix(bucket, "/checkpoints/").is_ok());
    }

    #[test]
    fn s3_artifact_bytes_checks_exact_key() {
        let s3 = S3ArtifactBytes::new(dummy_bucket());
        let blob = BlobName::fresh();
        let valid_key = s3.key_for(blob);
        let misplaced_key = format!("blobs/00/00/{blob}");
        let check = |key: &str| {
            let parsed = key.rsplit('/').next().and_then(BlobName::parse)?;
            (key == s3.key_for(parsed)).then_some(parsed)
        };
        assert_eq!(check(&valid_key), Some(blob));
        if misplaced_key != valid_key {
            assert_eq!(check(&misplaced_key), None);
        }
    }
}
