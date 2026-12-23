use async_trait::async_trait;
use nessa_cloud_contract::DeviceList;
use tokio::sync::oneshot;

use crate::nessa_cloud::domain::{
    CloudAccount, ConnectEnd, GatewayPublicKey, SignInProvider, VerifiedCloudConnection,
};
use crate::nessa_cloud::webhooks::domain::{DeadLetterReason, HookProvider};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    Locked,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevicesUnread {
    SignedOut,
    Unavailable,
}

#[async_trait]
pub trait AccountDevices: Send + Sync {
    async fn read_now(&self) -> Result<DeviceList, DevicesUnread>;
}

pub trait CloudAccess: Send + Sync {
    fn generation(&self) -> Option<u64>;
}

#[async_trait]
pub trait CloudConnectionStore: Send + Sync {
    async fn load(&self, generation: u64) -> Result<Option<VerifiedCloudConnection>, StoreError>;

    async fn save(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
    ) -> Result<(), StoreError>;

    async fn delete(&self, generation: u64) -> Result<(), StoreError>;
}

pub trait CloudEndpoint: Send + Sync {
    fn gateway_public_key(&self) -> GatewayPublicKey;

    fn enroll_url(
        &self,
        redirect_uri: &str,
        state: &str,
        sealing: &str,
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
        answer: &[u8],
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
    HookCreateRequested {
        provider: HookProvider,
        conversation_id: String,
    },
    HookCreated {
        hook_id: String,
        provider: HookProvider,
        conversation_id: String,
    },
    HookCreateFailed {
        provider: HookProvider,
        conversation_id: String,
        cause: &'static str,
    },
    HookRevokeRequested {
        hook_id: String,
    },
    HookSecretGiven {
        hook_id: String,
    },
    HookSecretNotSaved {
        hook_id: String,
    },
    HookRevoked {
        hook_id: String,
    },
    HookGoneFromCloud {
        hook_id: String,
    },
    HookRevokeFailed {
        hook_id: String,
        cause: &'static str,
    },
    HookDeliveryAdmitted {
        hook_id: String,
        conversation_id: String,
        seq: u64,
        execution_id: String,
    },
    HookDeliveryDeadLettered {
        hook_id: String,
        conversation_id: Option<String>,
        seq: u64,
        reason: DeadLetterReason,
    },
    HookDeliveriesMissed {
        first: u64,
        through: u64,
    },
    HookDeadLetterDismissed {
        entry: String,
    },
    HookDeadLetterNotDismissed {
        entry: String,
    },
    PhoneIntroduced {
        invitation: String,
        short_fingerprint: String,
    },
    PhoneIntroductionRefused {
        cause: &'static str,
    },
    DirectoryListed {
        seq: u64,
    },
    DirectoryListFailed {
        cause: &'static str,
    },
    DirectoryRemoved,
    DirectoryRemoveFailed {
        cause: &'static str,
    },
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

#[async_trait]
pub trait CloudDeparture: Send + Sync {
    async fn departing(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
        caller: &CloudCaller,
    );
}

#[async_trait]
pub trait CloudConnectionWatcher: Send + Sync {
    async fn connection_ends(&self) {}

    fn connection_changed(&self);
}
