use std::fmt;

use zeroize::Zeroize;

use crate::nessa_cloud::domain::{MAX_EXPIRES_AT_SECONDS, MIN_EXPIRES_AT_SECONDS};

use super::limits::{
    HOOK_MAX_TURNS_PER_WINDOW, HOOK_TURN_WINDOW_SECONDS, MAX_DEAD_LETTER_ID_BYTES,
    MAX_HOOK_LABEL_BYTES, MAX_HOOK_URL_BYTES, MAX_SIGNING_SECRET_BYTES, MIN_SIGNING_SECRET_BYTES,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookProblem {
    Id,
    Label,
    Provider,
    ConversationId,
    Url,
    Secret,
    Timestamp,
    LimitReached,
    DeadLetterId,
    Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookProvider {
    Github,
    GithubApp,
    Linear,
    Stripe,
    Sentry,
    Custom,
}

impl HookProvider {
    pub fn parse(text: &str) -> Result<Self, HookProblem> {
        match text {
            "github" => Ok(Self::Github),
            "github_app" => Ok(Self::GithubApp),
            "linear" => Ok(Self::Linear),
            "stripe" => Ok(Self::Stripe),
            "sentry" => Ok(Self::Sentry),
            "custom" => Ok(Self::Custom),
            _ => Err(HookProblem::Provider),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::GithubApp => "github_app",
            Self::Linear => "linear",
            Self::Stripe => "stripe",
            Self::Sentry => "sentry",
            Self::Custom => "custom",
        }
    }

    pub fn is_signed_by_nessa_cloud(self) -> bool {
        matches!(self, Self::GithubApp)
    }

    pub fn makes_its_own_secret(self) -> bool {
        matches!(self, Self::Linear | Self::Stripe | Self::Sentry)
    }

    pub fn required_signature_header(self) -> &'static str {
        match self {
            Self::Github => "x-hub-signature-256",
            Self::GithubApp => "x-nessa-cloud-signature",
            Self::Linear => "linear-signature",
            Self::Stripe => "stripe-signature",
            Self::Sentry => "sentry-hook-signature",
            Self::Custom => "x-nessa-signature",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HooksStreamState {
    Idle,
    Connecting,
    Live,
    Reconnecting,
}

impl HooksStreamState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Connecting => "connecting",
            Self::Live => "live",
            Self::Reconnecting => "reconnecting",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HookId(String);

impl HookId {
    pub fn new(raw: String) -> Result<Self, HookProblem> {
        let is_one = raw
            .strip_prefix("hook_")
            .is_some_and(|id| id.len() == 32 && id.bytes().all(is_lower_hex));
        if !is_one {
            return Err(HookProblem::Id);
        }
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookLabel(String);

impl HookLabel {
    pub fn new(raw: String) -> Result<Self, HookProblem> {
        let trimmed_empty = raw.trim().is_empty();
        if raw.is_empty()
            || trimmed_empty
            || raw.len() > MAX_HOOK_LABEL_BYTES
            || raw.trim() != raw
            || raw.chars().any(char::is_control)
        {
            return Err(HookProblem::Label);
        }
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, PartialEq, Eq, Zeroize)]
#[zeroize(drop)]
pub struct HookSigningSecret(String);

impl HookSigningSecret {
    pub fn new(text: String) -> Result<Self, HookProblem> {
        let text = Self(text);
        let fits = (MIN_SIGNING_SECRET_BYTES..=MAX_SIGNING_SECRET_BYTES).contains(&text.0.len());
        if !fits || !text.0.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(HookProblem::Secret);
        }
        Ok(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for HookSigningSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HookSigningSecret([REDACTED])")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookCreator {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnBudget {
    recent_timestamps: Vec<u64>,
}

impl TurnBudget {
    pub fn empty() -> Self {
        Self {
            recent_timestamps: Vec::new(),
        }
    }

    pub fn from_timestamps(mut timestamps: Vec<u64>) -> Self {
        timestamps.sort_unstable();
        if timestamps.len() > HOOK_MAX_TURNS_PER_WINDOW {
            let skip = timestamps.len() - HOOK_MAX_TURNS_PER_WINDOW;
            timestamps.drain(..skip);
        }
        Self {
            recent_timestamps: timestamps,
        }
    }

    pub fn timestamps(&self) -> &[u64] {
        &self.recent_timestamps
    }

    pub fn try_admit(&mut self, now_seconds: u64) -> bool {
        let cutoff = now_seconds.saturating_sub(HOOK_TURN_WINDOW_SECONDS);
        self.recent_timestamps
            .retain(|&ts| ts > cutoff && ts <= now_seconds);
        if self.recent_timestamps.len() >= HOOK_MAX_TURNS_PER_WINDOW {
            return false;
        }
        self.recent_timestamps.push(now_seconds);
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRecord {
    hook_id: HookId,
    label: HookLabel,
    provider: HookProvider,
    conversation_id: String,
    url: String,
    signing_secret: Option<HookSigningSecret>,
    creator: HookCreator,
    created_at_seconds: u64,
    last_delivered_at_seconds: Option<u64>,
    delivered_count: u64,
    budget: TurnBudget,
}

impl HookRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        hook_id: HookId,
        label: HookLabel,
        provider: HookProvider,
        conversation_id: String,
        url: String,
        signing_secret: Option<HookSigningSecret>,
        creator: HookCreator,
        created_at_seconds: u64,
        last_delivered_at_seconds: Option<u64>,
        delivered_count: u64,
        budget: TurnBudget,
    ) -> Result<Self, HookProblem> {
        if !is_canonical_uuid(&conversation_id) {
            return Err(HookProblem::ConversationId);
        }
        if url.is_empty()
            || url.len() > MAX_HOOK_URL_BYTES
            || url.trim() != url
            || url.chars().any(char::is_control)
            || !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return Err(HookProblem::Url);
        }
        if !(MIN_EXPIRES_AT_SECONDS..=MAX_EXPIRES_AT_SECONDS).contains(&created_at_seconds) {
            return Err(HookProblem::Timestamp);
        }
        if let Some(last) = last_delivered_at_seconds {
            if !(MIN_EXPIRES_AT_SECONDS..=MAX_EXPIRES_AT_SECONDS).contains(&last) {
                return Err(HookProblem::Timestamp);
            }
        }
        if delivered_count > MAX_EXPIRES_AT_SECONDS {
            return Err(HookProblem::Timestamp);
        }
        Ok(Self {
            hook_id,
            label,
            provider,
            conversation_id,
            url,
            signing_secret,
            creator,
            created_at_seconds,
            last_delivered_at_seconds,
            delivered_count,
            budget,
        })
    }

    pub fn hook_id(&self) -> &HookId {
        &self.hook_id
    }

    pub fn label(&self) -> &HookLabel {
        &self.label
    }

    pub fn provider(&self) -> HookProvider {
        self.provider
    }

    pub fn conversation_id(&self) -> &str {
        &self.conversation_id
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn signing_secret(&self) -> Option<&HookSigningSecret> {
        self.signing_secret.as_ref()
    }

    pub fn needs_signing_secret(&self) -> bool {
        self.signing_secret.is_none() && !self.provider.is_signed_by_nessa_cloud()
    }

    pub fn takes_signing_secret(&mut self, secret: HookSigningSecret) -> Result<(), HookProblem> {
        if self.provider.is_signed_by_nessa_cloud() {
            return Err(HookProblem::Secret);
        }
        self.signing_secret = Some(secret);
        Ok(())
    }

    pub fn creator(&self) -> &HookCreator {
        &self.creator
    }

    pub fn created_at_seconds(&self) -> u64 {
        self.created_at_seconds
    }

    pub fn last_delivered_at_seconds(&self) -> Option<u64> {
        self.last_delivered_at_seconds
    }

    pub fn delivered_count(&self) -> u64 {
        self.delivered_count
    }

    pub fn budget(&self) -> &TurnBudget {
        &self.budget
    }

    pub fn try_consume_turn_budget(&mut self, now_seconds: u64) -> bool {
        self.budget.try_admit(now_seconds)
    }

    pub fn record_delivered(&mut self, now_seconds: u64) {
        let clamped = now_seconds.clamp(MIN_EXPIRES_AT_SECONDS, MAX_EXPIRES_AT_SECONDS);
        self.last_delivered_at_seconds = Some(clamped);
        self.delivered_count = self
            .delivered_count
            .saturating_add(1)
            .min(MAX_EXPIRES_AT_SECONDS);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadLetterReason {
    GivenUp,
    UnknownHook,
    CannotBeOpened,
    Unreadable,
    NoSigningSecret,
    MissingSignature,
    DuplicateSignature,
    InvalidSignature,
    StaleTimestamp,
    BudgetExceeded,
    UnauthorizedCreator,
    ConversationUnavailable,
    TurnRefused,
    TurnUnconfirmed,
    EventIdReused,
}

impl DeadLetterReason {
    pub fn is_counted_together(self) -> bool {
        matches!(
            self,
            Self::CannotBeOpened
                | Self::Unreadable
                | Self::UnknownHook
                | Self::NoSigningSecret
                | Self::MissingSignature
                | Self::DuplicateSignature
                | Self::InvalidSignature
                | Self::StaleTimestamp
                | Self::BudgetExceeded
                | Self::UnauthorizedCreator
                | Self::ConversationUnavailable
        )
    }

    pub fn when_tried_before(self) -> Self {
        match self {
            Self::TurnRefused => self,
            _ => Self::TurnUnconfirmed,
        }
    }

    pub fn parse(text: &str) -> Result<Self, HookProblem> {
        match text {
            "unknown_hook" => Ok(Self::UnknownHook),
            "given_up" => Ok(Self::GivenUp),
            "cannot_be_opened" => Ok(Self::CannotBeOpened),
            "unreadable" => Ok(Self::Unreadable),
            "no_signing_secret" => Ok(Self::NoSigningSecret),
            "missing_signature" => Ok(Self::MissingSignature),
            "duplicate_signature" => Ok(Self::DuplicateSignature),
            "invalid_signature" => Ok(Self::InvalidSignature),
            "stale_timestamp" => Ok(Self::StaleTimestamp),
            "budget_exceeded" => Ok(Self::BudgetExceeded),
            "unauthorized_creator" => Ok(Self::UnauthorizedCreator),
            "conversation_unavailable" => Ok(Self::ConversationUnavailable),
            "turn_refused" => Ok(Self::TurnRefused),
            "turn_unconfirmed" => Ok(Self::TurnUnconfirmed),
            "event_id_reused" => Ok(Self::EventIdReused),
            _ => Err(HookProblem::Reason),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownHook => "unknown_hook",
            Self::GivenUp => "given_up",
            Self::CannotBeOpened => "cannot_be_opened",
            Self::Unreadable => "unreadable",
            Self::NoSigningSecret => "no_signing_secret",
            Self::MissingSignature => "missing_signature",
            Self::DuplicateSignature => "duplicate_signature",
            Self::InvalidSignature => "invalid_signature",
            Self::StaleTimestamp => "stale_timestamp",
            Self::BudgetExceeded => "budget_exceeded",
            Self::UnauthorizedCreator => "unauthorized_creator",
            Self::ConversationUnavailable => "conversation_unavailable",
            Self::TurnRefused => "turn_refused",
            Self::TurnUnconfirmed => "turn_unconfirmed",
            Self::EventIdReused => "event_id_reused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadLetterHook {
    pub hook_id: HookId,
    pub label: Option<HookLabel>,
    pub provider: Option<HookProvider>,
}

const FOLDED: &str = "several_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadLetterEntry {
    id: String,
    hook: Option<DeadLetterHook>,
    conversation_id: Option<String>,
    count: u64,
    at_seconds: u64,
    reason: DeadLetterReason,
}

impl DeadLetterEntry {
    pub fn new(
        id: String,
        hook: Option<DeadLetterHook>,
        conversation_id: Option<String>,
        count: u64,
        at_seconds: u64,
        reason: DeadLetterReason,
    ) -> Result<Self, HookProblem> {
        if id.is_empty() || id.len() > MAX_DEAD_LETTER_ID_BYTES || id.chars().any(char::is_control)
        {
            return Err(HookProblem::DeadLetterId);
        }
        if conversation_id
            .as_deref()
            .is_some_and(|id| !is_canonical_uuid(id))
        {
            return Err(HookProblem::ConversationId);
        }
        if count == 0 || count > MAX_EXPIRES_AT_SECONDS || at_seconds > MAX_EXPIRES_AT_SECONDS {
            return Err(HookProblem::Timestamp);
        }
        Ok(Self {
            id,
            hook,
            conversation_id,
            count,
            at_seconds,
            reason,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_like(&self, other: &Self) -> bool {
        self.reason == other.reason
            && self.reason.is_counted_together()
            && self.hook == other.hook
            && self.conversation_id == other.conversation_id
    }

    pub fn together_with(mut self, earlier: &Self) -> Self {
        self.id.clone_from(&earlier.id);
        self.count = (self.count + earlier.count).min(MAX_EXPIRES_AT_SECONDS);
        self.at_seconds = self.at_seconds.max(earlier.at_seconds);
        self
    }

    pub fn folded_with(self, earlier: &Self) -> Self {
        let hook = self.hook.clone().filter(|_| self.hook == earlier.hook);
        let chat = self.conversation_id.clone();
        let chat = chat.filter(|_| self.conversation_id == earlier.conversation_id);
        let newest = self.id.trim_start_matches(FOLDED);
        let mut id = format!("{FOLDED}{newest}");
        id.truncate(MAX_DEAD_LETTER_ID_BYTES);
        Self {
            id,
            hook,
            conversation_id: chat,
            ..self.together_with(earlier)
        }
    }

    pub fn hook(&self) -> Option<&DeadLetterHook> {
        self.hook.as_ref()
    }

    pub fn conversation_id(&self) -> Option<&str> {
        self.conversation_id.as_deref()
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn at_seconds(&self) -> u64 {
        self.at_seconds
    }

    pub fn reason(&self) -> DeadLetterReason {
        self.reason
    }
}

pub(super) fn is_canonical_uuid(text: &str) -> bool {
    if text.len() != 36 {
        return false;
    }
    for (index, byte) in text.bytes().enumerate() {
        let hyphen = matches!(index, 8 | 13 | 18 | 23);
        if hyphen {
            if byte != b'-' {
                return false;
            }
        } else if !(is_lower_hex(byte)) {
            return false;
        }
    }
    true
}

fn is_lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}
