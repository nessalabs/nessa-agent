use async_trait::async_trait;
use tokio::sync::oneshot;

use crate::nessa_cloud::domain::{
    CloudAccount, ConnectEnd, GatewayPublicKey, SignInProvider, VerifiedCloudConnection,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreUnavailable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

pub trait CloudAccess: Send + Sync {
    fn generation(&self) -> Option<u64>;
}

#[async_trait]
pub trait CloudConnectionStore: Send + Sync {
    async fn load(
        &self,
        generation: u64,
    ) -> Result<Option<VerifiedCloudConnection>, StoreUnavailable>;

    async fn save(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
    ) -> Result<(), StoreUnavailable>;

    async fn delete(&self, generation: u64) -> Result<(), StoreUnavailable>;
}

pub trait CloudEndpoint: Send + Sync {
    fn gateway_public_key(&self) -> GatewayPublicKey;

    fn enroll_url(
        &self,
        redirect_uri: &str,
        state: &str,
        provider: Option<SignInProvider>,
    ) -> String;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleProblem {
    Encoding,
    MalformedJson,
    Signature,
    GatewayMismatch,
    ClaimMismatch,
    EndpointMismatch,
    Expired,
    Domain,
}

pub trait CloudTokenVerifier: Send + Sync {
    fn verify_callback_bundle(
        &self,
        encoded_bundle: &str,
        expected_gateway: GatewayPublicKey,
        now_seconds: u64,
    ) -> Result<VerifiedCloudConnection, BundleProblem>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CloudCallbackQuery {
    pub state: Option<String>,
    pub bundle: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudCallbackPage {
    Connected,
    Failed,
}

#[async_trait]
pub trait CloudCallbackListener: Send + Sync {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>>;
}

#[async_trait]
pub trait PendingCloudCallback: Send {
    fn redirect_uri(&self) -> String;

    async fn arrived(&mut self)
        -> Option<(CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>)>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudEndCause {
    BrowserAnswered,
    DeadlinePassed,
    CallbackOpenFailed,
    StoreFailed,
    VaultLocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudAuditEvent {
    ConnectRequested {
        provider: Option<SignInProvider>,
    },
    Connected {
        account: CloudAccount,
        provider: Option<SignInProvider>,
    },
    ConnectEnded {
        end: ConnectEnd,
        cause: CloudEndCause,
    },
    ConnectCancelled {
        by: CloudCaller,
    },
    DisconnectRequested {
        account: CloudAccount,
    },
    Disconnected,
    DisconnectFailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudAuditRecord {
    pub operation_id: String,
    pub caller: CloudCaller,
    pub event: CloudAuditEvent,
}

#[async_trait]
pub trait CloudAudit: Send + Sync {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable>;
}
