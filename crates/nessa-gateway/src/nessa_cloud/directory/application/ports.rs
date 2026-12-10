use async_trait::async_trait;
use nessa_protocol::nessa_cloud::devices::DeviceRecord;

use crate::nessa_cloud::application::StoreError;
use crate::nessa_cloud::directory::domain::DirectoryRecord;
use crate::nessa_cloud::domain::AdmissionToken;

#[async_trait]
pub trait DirectoryStore: Send + Sync {
    async fn load(&self, generation: u64) -> Result<Option<DirectoryRecord>, StoreError>;

    async fn save(&self, generation: u64, record: &DirectoryRecord) -> Result<(), StoreError>;

    async fn delete(&self, generation: u64) -> Result<(), StoreError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DevicesError {
    Offline,
    StaleSeq { current: u64 },
    Refused(&'static str),
    InvalidResponse,
}

impl DevicesError {
    pub fn cause(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::StaleSeq { .. } => "stale_seq",
            Self::Refused(code) => code,
            Self::InvalidResponse => "invalid_response",
        }
    }
}

#[async_trait]
pub trait DevicesControlClient: Send + Sync {
    async fn put_record(
        &self,
        devices_url: &str,
        token: &AdmissionToken,
        record: &DeviceRecord,
        native_signature: &[u8; 64],
    ) -> Result<u64, DevicesError>;

    async fn delete_record(
        &self,
        devices_url: &str,
        token: &AdmissionToken,
    ) -> Result<(), DevicesError>;
}

pub trait NativeRecordSigner: Send + Sync {
    fn native_key(&self) -> [u8; 32];

    fn sign_record(&self, digest: &[u8; 32]) -> Option<[u8; 64]>;
}
