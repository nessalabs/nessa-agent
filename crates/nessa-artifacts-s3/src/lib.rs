#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod checkpoints;

pub use checkpoints::S3DocCheckpoints;

use async_trait::async_trait;
use nessa_artifacts::{
    application::{ArtifactBytes, BytesError, ListedBlob, ListedPage},
    domain::BlobName,
};
use nessa_aws::{
    s3::{S3Bucket, S3Error, ServerSideEncryption, MAX_MULTIPART_PART},
    AwsCredentials,
};
use std::{sync::Arc, time::Duration};
use tokio::sync::Semaphore;

const DEFAULT_PREFIX: &str = "blobs";
const DEFAULT_CONCURRENT: usize = 32;
pub const DEFAULT_SWEEP_GRACE: Duration = Duration::from_secs(10 * 60);
pub const MULTIPART_THRESHOLD: usize = 8 * 1024 * 1024;
pub const MULTIPART_PART_SIZE: usize = 8 * 1024 * 1024;

pub(crate) fn join_tenant_prefix(tenant: &str, prefix: &str) -> String {
    let tenant = tenant.trim().trim_matches('/');
    if tenant.is_empty() || prefix == tenant || prefix.starts_with(&format!("{tenant}/")) {
        prefix.to_owned()
    } else {
        format!("{tenant}/{prefix}")
    }
}

pub(crate) fn resolve_tenant_prefix(
    prefix: &str,
    explicit_prefix_set: bool,
    read: &impl Fn(&str) -> Option<String>,
) -> String {
    let trimmed = |name: &str| {
        read(name)
            .map(|value| value.trim().trim_matches('/').to_owned())
            .filter(|value| !value.is_empty())
    };
    if let Some(tenant) = trimmed("NESSA_ARTIFACT_TENANT_PREFIX") {
        return join_tenant_prefix(&tenant, prefix);
    }
    if explicit_prefix_set {
        return prefix.to_owned();
    }
    if let Some(deployment) = trimmed("NESSA_DEPLOYMENT_ID") {
        if prefix.starts_with(&format!("d_{deployment}/"))
            || prefix == format!("d_{deployment}")
            || prefix.starts_with(&format!("{deployment}/"))
            || prefix == deployment
        {
            return prefix.to_owned();
        }
        return join_tenant_prefix(&deployment, prefix);
    }
    prefix.to_owned()
}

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

    pub fn from_settings(
        bucket: &str,
        region: &str,
        endpoint: Option<&str>,
        prefix: &str,
        credentials: Arc<dyn AwsCredentials>,
        timeout: Duration,
    ) -> Result<Self, String> {
        let read = |name: &str| std::env::var(name).ok();
        Self::from_settings_with_env(bucket, region, endpoint, prefix, credentials, timeout, read)
    }

    pub fn from_settings_with_env(
        bucket: &str,
        region: &str,
        endpoint: Option<&str>,
        prefix: &str,
        credentials: Arc<dyn AwsCredentials>,
        timeout: Duration,
        read: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let sse = ServerSideEncryption::from_env_vars(&read)?;
        let s3 = S3Bucket::new(bucket, region, endpoint, credentials, timeout)?.with_sse(sse);
        let explicit_prefix_set = !prefix.trim().trim_matches('/').is_empty()
            && prefix.trim().trim_matches('/') != DEFAULT_PREFIX;
        let base = Self::with_prefix(Arc::new(s3), prefix);
        let resolved = resolve_tenant_prefix(&base.prefix, explicit_prefix_set, &read);
        Ok(Self {
            prefix: resolved,
            ..base
        })
    }

    pub fn with_tenant_prefix(mut self, tenant: impl AsRef<str>) -> Self {
        self.prefix = join_tenant_prefix(tenant.as_ref(), &self.prefix);
        self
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

fn listed_blob(object: nessa_aws::s3::Object) -> Option<ListedBlob> {
    let blob = object.key.rsplit('/').next().and_then(BlobName::parse)?;
    Some(ListedBlob {
        blob,
        modified_ms: Some(object.modified_ms),
    })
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
        Ok(objects.into_iter().filter_map(listed_blob).collect())
    }

    async fn list_page(&self, after: Option<&str>, limit: usize) -> Result<ListedPage, BytesError> {
        let _permit = self.permit().await?;
        let max_keys = u32::try_from(limit.max(1)).unwrap_or(1_000);
        let page = self
            .bucket
            .list_page(&self.list_prefix(), Some(max_keys), after)
            .await
            .map_err(map_s3_error)?;
        Ok(ListedPage {
            blobs: page.objects.into_iter().filter_map(listed_blob).collect(),
            next: page.next,
        })
    }

    fn sweep_grace(&self) -> Duration {
        self.sweep_grace
    }
}
