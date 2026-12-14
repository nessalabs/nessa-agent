use async_trait::async_trait;

use crate::nessa_cloud::application::StoreError;
use crate::nessa_cloud::domain::{AdmissionToken, GatewayPublicKey};
use crate::nessa_cloud::webhooks::domain::{
    DeadLetterReason, HookCreator, HookId, HookProvider, HookSigningSecret, HooksStateSnapshot,
    InboxKeyPair, InboxKeyRing, QuotaSummary,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecryptedWebhookRequest {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeOpenError {
    UnknownKey,
    DecryptionFailed,
    InvalidEnvelope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureProblem {
    Missing,
    Duplicate,
    Invalid,
    StaleTimestamp,
}

impl SignatureProblem {
    pub fn into_reason(self) -> DeadLetterReason {
        match self {
            Self::Missing => DeadLetterReason::MissingSignature,
            Self::Duplicate => DeadLetterReason::DuplicateSignature,
            Self::Invalid => DeadLetterReason::InvalidSignature,
            Self::StaleTimestamp => DeadLetterReason::StaleTimestamp,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubEventRef {
    pub repository: String,
    pub number: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedWebhookTurn {
    pub event_id: String,
    pub formatted_text: String,
    pub github_refs: Vec<GithubEventRef>,
}

#[async_trait]
pub trait WebhookTargetResolver: Send + Sync {
    async fn resolve_github_conversation(
        &self,
        creator: &HookCreator,
        refs: &[GithubEventRef],
    ) -> Option<String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntropyUnavailable;

pub trait HooksKeyMaterial: Send + Sync {
    fn generate_inbox_keypair(&self, now_seconds: u64) -> Result<InboxKeyPair, EntropyUnavailable>;

    fn generate_signing_secret(&self) -> Result<HookSigningSecret, EntropyUnavailable>;

    fn open_envelope(
        &self,
        keys: &InboxKeyRing,
        gateway_key: GatewayPublicKey,
        delivery: &SealedInboxDelivery,
    ) -> Result<DecryptedWebhookRequest, EnvelopeOpenError>;

    fn verify_and_extract(
        &self,
        provider: HookProvider,
        secret: &HookSigningSecret,
        hook_id: &HookId,
        seq: u64,
        received_at_seconds: u64,
        request: &DecryptedWebhookRequest,
    ) -> Result<ExtractedWebhookTurn, SignatureProblem>;
}

#[async_trait]
pub trait HooksVaultStore: Send + Sync {
    async fn load_keys(&self, generation: u64) -> Result<Option<InboxKeyRing>, StoreError>;

    async fn save_keys(&self, generation: u64, keys: &InboxKeyRing) -> Result<(), StoreError>;

    async fn load_state(&self, generation: u64) -> Result<HooksStateSnapshot, StoreError>;

    async fn save_state(
        &self,
        generation: u64,
        state: &HooksStateSnapshot,
    ) -> Result<(), StoreError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisteredRemoteHook {
    pub hook_id: HookId,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlPlaneError {
    QuotaExceeded,
    TokenRejected,
    InvalidResponse,
    UpstreamUnavailable,
}

#[async_trait]
pub trait HooksControlClient: Send + Sync {
    async fn register_hook(
        &self,
        hooks_url: &str,
        inbox_public_key_hex: &str,
        admission_token: &AdmissionToken,
        required_signature_header: &str,
    ) -> Result<RegisteredRemoteHook, ControlPlaneError>;

    async fn revoke_hook(&self, hooks_url: &str, hook_id: &HookId)
        -> Result<(), ControlPlaneError>;

    async fn fetch_quota(&self, hooks_url: &str)
        -> Result<Option<QuotaSummary>, ControlPlaneError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedInboxDelivery {
    pub seq: u64,
    pub received_at_seconds: u64,
    pub key_id: [u8; 8],
    pub hook_id: String,
    pub ciphertext: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamError {
    Offline,
    Protocol,
}

#[async_trait]
pub trait HooksInboxStream: Send {
    async fn next_delivery(&mut self) -> Result<SealedInboxDelivery, StreamError>;

    async fn ack_sequences(&mut self, sequences: &[u64]) -> Result<(), StreamError>;
}

#[async_trait]
pub trait HooksStreamConnector: Send + Sync {
    async fn connect(
        &self,
        hooks_url: &str,
        after_seq: u64,
    ) -> Result<Box<dyn HooksInboxStream>, StreamError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnAdmissionError {
    UnauthorizedCreator,
    ConversationUnavailable,
    TransientUnavailable,
}

#[async_trait]
pub trait HooksTurnAdmitter: Send + Sync {
    async fn admit_turn(
        &self,
        hook_id: &HookId,
        creator: &HookCreator,
        conversation_id: &str,
        event_id: &str,
        text: String,
    ) -> Result<String, TurnAdmissionError>;
}
