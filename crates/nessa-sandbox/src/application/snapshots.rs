use std::fmt;

use async_trait::async_trait;

use crate::{
    application::{PresignedUpload, SandboxError},
    domain::{SecretRef, SnapshotRef},
};

/// Where a `RunnerArchive` provider's snapshots live. The runner inside the
/// instance uploads an archive to `upload` and a restored instance downloads
/// it from `download`; the provider only passes the addresses on. The hosted
/// adapter is the deployment's blob store (P2-3); the local one is a folder.
#[async_trait]
pub trait SnapshotBlobs: Send + Sync + 'static {
    /// Where the runner puts the archive of snapshot `id`, at most `max_bytes`.
    async fn upload(&self, id: &str, max_bytes: u64) -> Result<PresignedUpload, SandboxError>;
    /// Where a restored runner reads the archive. `NotFound` once deleted.
    async fn download(&self, snapshot: &SnapshotRef) -> Result<PresignedDownload, SandboxError>;
    /// Deleting a snapshot that is already gone is not an error.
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

/// Reveals the value an `EnvValue::Secret` names, for a provider that starts
/// the runner process itself (local process). A hosted provider never asks:
/// it hands the provider's own secret store the reference.
#[async_trait]
pub trait SecretSource: Send + Sync + 'static {
    async fn reveal(&self, secret: &SecretRef) -> Result<SecretValue, SandboxError>;
}

/// A secret's value. Its `Debug` shows nothing.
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
