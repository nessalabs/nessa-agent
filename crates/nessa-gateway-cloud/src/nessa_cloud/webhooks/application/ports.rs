use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::Holding;

use crate::nessa_cloud::application::{CloudError, StoreError};
use crate::nessa_cloud::webhooks::domain::{
    DeadLetterReason, HookCreator, HookId, HookProvider, HookSigningSecret, HooksState, InboxOwner,
    UnfinishedHook,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingWebhook {
    pub webhook: String,
    pub order: u64,
    pub hook: String,
    pub received_at_ms: u64,
    pub locked: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub inbox: String,
    pub webhooks: Vec<WaitingWebhook>,
    pub last: u64,
    pub lost_through: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeHook {
    pub hook_id: HookId,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InboxProblem {
    LimitReached,
    Paused,
    Gone,
    Refused,
    SignedOut,
    Unreachable,
    Unconfirmed,
}

impl InboxProblem {
    pub fn changed_nothing(self) -> bool {
        matches!(self, Self::LimitReached | Self::Paused | Self::Refused)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::LimitReached => "limit_reached",
            Self::Paused => "paused",
            Self::Gone => "gone",
            Self::Refused => "refused",
            Self::SignedOut => "signed_out",
            Self::Unreachable => "unreachable",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BellSilent {
    SignedOut,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingAbout {
    Anything,
    Webhooks,
    Invitations,
    Unknown,
}

pub trait InvitationNews: Send + Sync {
    fn may_have_changed(&self);
}

#[async_trait]
pub trait InboxBell: Send {
    async fn rings(&mut self) -> Result<RingAbout, BellSilent>;
}

#[async_trait]
pub trait CloudInbox: Send + Sync {
    async fn take(&self, after: u64) -> Result<Waiting, InboxProblem>;

    async fn confirm(&self, inbox: &str, through: u64) -> Result<(), InboxProblem>;

    async fn make_hook(&self, asked: &UnfinishedHook) -> Result<MadeHook, InboxProblem>;

    async fn addresses(&self) -> Result<Vec<HookId>, InboxProblem>;

    async fn remove_hook(&self, hook_id: &HookId) -> Result<(), InboxProblem>;

    async fn bell(&self) -> Result<Box<dyn InboxBell>, InboxProblem>;

    fn new_request(&self) -> Result<String, InboxProblem>;

    fn open(&self, webhook: &WaitingWebhook) -> Result<WebhookRequest, NotOpened>;
}

#[derive(Clone)]
pub struct HeldInbox {
    pub holding: Arc<Holding>,
    pub owner: InboxOwner,
    pub inbox: Arc<dyn CloudInbox>,
}

#[async_trait]
pub trait HeldInboxes: Send + Sync {
    async fn holds(&self) -> Result<Option<HeldInbox>, CloudError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebhookRequest {
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOpened {
    Locked,
    Unreadable,
}

impl NotOpened {
    pub fn into_reason(self) -> DeadLetterReason {
        match self {
            Self::Locked => DeadLetterReason::CannotBeOpened,
            Self::Unreadable => DeadLetterReason::Unreadable,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureProblem {
    NoSecret,
    Missing,
    Duplicate,
    Invalid,
    StaleTimestamp,
}

impl SignatureProblem {
    pub fn into_reason(self) -> DeadLetterReason {
        match self {
            Self::NoSecret => DeadLetterReason::NoSigningSecret,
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

#[derive(Clone, Copy)]
pub struct SignedWebhook<'a> {
    pub provider: HookProvider,
    pub secret: Option<&'a HookSigningSecret>,
    pub url: &'a str,
    pub webhook: &'a str,
    pub received_at_seconds: u64,
    pub request: &'a WebhookRequest,
}

pub trait WebhookSignatures: Send + Sync {
    fn new_secret(&self) -> Result<HookSigningSecret, EntropyUnavailable>;

    fn verify_and_extract(
        &self,
        signed: SignedWebhook<'_>,
    ) -> Result<ExtractedWebhookTurn, SignatureProblem>;
}

#[async_trait]
pub trait HooksVaultStore: Send + Sync {
    async fn load(&self, generation: u64, owner: &InboxOwner) -> Result<HooksState, StoreError>;

    async fn save(&self, generation: u64, state: &HooksState) -> Result<(), StoreError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoTurn {
    UnauthorizedCreator,
    Refused,
    Unconfirmed,
    EventIdReused,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CannotTake {
    UnauthorizedCreator,
    ConversationUnavailable,
    CannotTell,
}

#[derive(Clone, Copy, Debug)]
pub struct TurnRequest<'a> {
    pub hook_id: &'a HookId,
    pub creator: &'a HookCreator,
    pub conversation_id: &'a str,
    pub event_id: &'a str,
    pub text: &'a str,
}

#[async_trait]
pub trait HooksTurnAdmitter: Send + Sync {
    async fn can_take(
        &self,
        creator: &HookCreator,
        conversation_id: &str,
    ) -> Result<(), CannotTake>;

    async fn admit_turn(&self, turn: TurnRequest<'_>) -> Result<String, NoTurn>;
}
