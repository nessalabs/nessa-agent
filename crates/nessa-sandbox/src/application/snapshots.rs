use std::fmt;

use async_trait::async_trait;

use crate::{
    application::{PresignedUpload, RunnerSnapshot, SandboxError},
    domain::{InstanceKey, SecretRef, SnapshotRef},
};

#[async_trait]
pub trait SnapshotBlobs: Send + Sync + 'static {
    async fn upload(&self, id: &str, max_bytes: u64) -> Result<PresignedUpload, SandboxError>;
    async fn download(&self, snapshot: &SnapshotRef) -> Result<PresignedDownload, SandboxError>;
    async fn delete(&self, snapshot: &SnapshotRef) -> Result<(), SandboxError>;
}

#[derive(Clone, Eq, PartialEq)]
pub struct PresignedDownload {
    pub url: String,
    pub expires_at_ms: u64,
}

impl fmt::Debug for PresignedDownload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PresignedDownload")
            .field("url", &"<signed>")
            .field("expires_at_ms", &self.expires_at_ms)
            .finish()
    }
}

#[async_trait]
pub trait RunnerArchives: Send + Sync + 'static {
    async fn archive(
        &self,
        key: &InstanceKey,
        upload: &PresignedUpload,
        max_bytes: u64,
    ) -> Result<RunnerSnapshot, SandboxError>;
}

#[async_trait]
pub trait SecretSource: Send + Sync + 'static {
    async fn reveal(&self, secret: &SecretRef) -> Result<SecretValue, SandboxError>;
}

#[derive(Clone, Eq, PartialEq)]
pub struct SecretValue(zeroize::Zeroizing<String>);

impl SecretValue {
    pub fn new(value: impl Into<String>) -> Self {
        Self(zeroize::Zeroizing::new(value.into()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue(<hidden>)")
    }
}
