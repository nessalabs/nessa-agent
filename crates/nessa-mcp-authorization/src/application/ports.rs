use async_trait::async_trait;
use uuid::Uuid;

pub use super::super::domain::TokenMaterial;
use super::super::domain::{Deletion, Publication, RemoteObservation, ServerAuth};

pub trait AuthClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

pub trait Entropy: Send + Sync {
    #[allow(clippy::result_unit_err)]
    fn bytes(&self, len: usize) -> Result<Vec<u8>, ()>;
}

#[async_trait]
pub trait AuthorizationRecords: Send + Sync {
    async fn load(&self, server: Uuid) -> Result<Option<ServerAuth>, RecordFailure>;
    async fn store(&self, auth: &ServerAuth) -> Result<(), RecordFailure>;
    async fn load_secret(&self, server: Uuid) -> Result<Option<TokenMaterial>, RecordFailure>;
    async fn store_secret(
        &self,
        server: Uuid,
        secret: &TokenMaterial,
    ) -> Result<Publication, RecordFailure>;
    async fn delete_secret(&self, server: Uuid) -> Result<Deletion, RecordFailure>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordFailure {
    Unavailable,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AdmittedToken {
    pub access_token: String,
    pub generation: u64,
}

impl std::fmt::Debug for AdmittedToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdmittedToken")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionRefusal {
    Unauthorized,
    InsufficientScope,
    Unreachable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthAuditRecord {
    pub server: Uuid,
    pub action: &'static str,
    pub intent: bool,
    pub generation: u64,
    pub resource: String,
    pub phase: String,
}

#[async_trait]
pub trait AuthorizationAudit: Send + Sync {
    async fn record(&self, record: &AuthAuditRecord) -> Result<(), AuditFailure>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditFailure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OAuthResponse {
    pub status: u16,
    pub body: String,
    pub www_authenticate: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OAuthCallFailure {
    NotSent,
    Lost,
}

#[async_trait]
pub trait OAuthHttp: Send + Sync {
    async fn get(&self, url: &str) -> Result<OAuthResponse, OAuthCallFailure>;
    async fn probe(&self, url: &str) -> Result<OAuthResponse, OAuthCallFailure> {
        self.get(url).await
    }
    async fn post_form(&self, url: &str, body: &str) -> Result<OAuthResponse, OAuthCallFailure>;
    async fn post_json(&self, url: &str, body: &str) -> Result<OAuthResponse, OAuthCallFailure>;
}

#[async_trait]
pub trait SessionDrain: Send + Sync {
    async fn drain(&self, server_name: &str);
}

pub trait ResourceLookup: Send + Sync {
    fn resource(&self, server: Uuid) -> Option<String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindingChange {
    ResourceChanged {
        id: Uuid,
        previous_url: String,
        url: String,
    },
    Removed {
        id: Uuid,
        url: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FenceRefusal;

#[async_trait]
pub trait AuthorizationHandoff: Send + Sync {
    async fn fence(&self, changes: &[BindingChange]) -> Result<(), FenceRefusal>;
}

pub struct PermissiveHandoff;

#[async_trait]
impl AuthorizationHandoff for PermissiveHandoff {
    async fn fence(&self, _changes: &[BindingChange]) -> Result<(), FenceRefusal> {
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthorizeAnswer {
    NotRequired,
    PendingConsent {
        attempt_id: String,
        consent_url: String,
        deadline_ms: u64,
    },
    Ready {
        generation: u64,
    },
    StoreUnavailable,
    RegistrationUnsupported,
    DiscoveryFailed,
    AuthorizationIncomplete,
    AuditUnavailable,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevokeAnswer {
    pub settled: bool,
    pub local_drained: bool,
    pub secret_deleted: bool,
    pub remote: Option<RemoteObservation>,
    pub evidence_acknowledged: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedAuthorization {
    pub phase: &'static str,
    pub generation: u64,
    pub token_expired: bool,
    pub refresh_failing: bool,
    pub scope_required: bool,
    pub remote: Option<RemoteObservation>,
    pub domains_digest: Option<String>,
}

#[async_trait]
pub trait ConsentCallback: Send + Sync {
    async fn listen(&self, wait_for: std::time::Duration) -> Result<CallbackBind, ()>;
}

pub struct CallbackBind {
    pub redirect_uri: String,
    pub candidates: tokio::sync::mpsc::Receiver<CallbackQuery>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallbackQuery {
    pub state: String,
    pub code: Option<String>,
    pub denied: bool,
}
