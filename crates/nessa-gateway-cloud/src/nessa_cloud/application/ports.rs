use async_trait::async_trait;
use nessa_account_sign_in::domain::DeviceKeys;
use nessa_cloud_client::SignedInClient;
use tokio::sync::oneshot;

use crate::nessa_cloud::domain::{CloudAccount, ConnectEnd, KeptSignIns};
use crate::nessa_cloud::webhooks::domain::{DeadLetterReason, HookProvider};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    Locked,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

pub trait CloudAccess: Send + Sync {
    fn generation(&self) -> Option<u64>;
}

#[async_trait]
pub trait CloudSignInStore: Send + Sync {
    async fn load(&self, generation: u64) -> Result<KeptSignIns, StoreError>;

    async fn save(&self, generation: u64, kept: &KeptSignIns) -> Result<(), StoreError>;
}

#[derive(Clone, Debug)]
pub struct DeviceIdentity {
    pub device: String,
    pub keys: DeviceKeys,
}

#[async_trait]
pub trait DeviceIdentities: Send + Sync {
    async fn own(&self, generation: u64) -> Result<DeviceIdentity, StoreError>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CloudCallbackQuery {
    pub state: Option<String>,
    pub answer: Option<String>,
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
    fn return_to(&self) -> url::Url;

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
    CloudRefused,
    CloudUnreachable,
    StoreFailed,
    VaultLocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudAuditEvent {
    ConnectRequested,
    Connected {
        account: CloudAccount,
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
    SignedOutByCloud {
        account: CloudAccount,
    },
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
    DeviceRemovalRequested {
        device: String,
    },
    DeviceRemoved {
        device: String,
    },
    DeviceNotSignedIn {
        device: String,
    },
    DeviceRemovalUnconfirmed {
        device: String,
        cause: &'static str,
    },
    DeviceRemovalFailed {
        device: String,
        cause: &'static str,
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
    PhoneAllowedByChoice {
        invitation: String,
        short_fingerprint: String,
    },
    PhoneIntroduced {
        invitation: String,
        short_fingerprint: String,
    },
    PhoneIntroductionRefused {
        cause: &'static str,
    },
    DirectoryListed {
        revision: u64,
    },
    DirectoryListFailed {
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

#[derive(Clone)]
pub struct Departing {
    pub generation: u64,
    pub account: String,
    pub device: String,
    pub calls: SignedInClient,
    pub caller: CloudCaller,
}

#[async_trait]
pub trait CloudDeparture: Send + Sync {
    async fn departing(&self, departing: &Departing);
}

#[async_trait]
pub trait CloudConnectionWatcher: Send + Sync {
    async fn connection_ends(&self) {}

    fn connection_changed(&self);
}
