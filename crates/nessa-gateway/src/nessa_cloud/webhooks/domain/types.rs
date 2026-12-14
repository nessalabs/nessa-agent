use std::fmt;

use zeroize::Zeroize;

use crate::nessa_cloud::domain::{CloudTier, MAX_EXPIRES_AT_SECONDS, MIN_EXPIRES_AT_SECONDS};

use super::limits::{
    HOOK_MAX_TURNS_PER_WINDOW, HOOK_TURN_WINDOW_SECONDS, INBOX_KEY_ROTATION_SECONDS,
    MAX_CLOUD_DEAD_LETTERS, MAX_CLOUD_HOOKS, MAX_DEAD_LETTER_ID_BYTES, MAX_HOOK_ID_BYTES,
    MAX_HOOK_LABEL_BYTES, MAX_HOOK_URL_BYTES,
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
        if raw.len() < 5
            || raw.len() > MAX_HOOK_ID_BYTES
            || !raw.starts_with("whk_")
            || raw
                .bytes()
                .any(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
        {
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
pub struct HookSigningSecret([u8; 32]);

impl HookSigningSecret {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn parse_hex(hex_text: &str) -> Result<Self, HookProblem> {
        if hex_text.len() != 64 {
            return Err(HookProblem::Secret);
        }
        let mut out = [0u8; 32];
        for (idx, chunk) in hex_text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            let hi = hex_nibble(chunk[0]).ok_or(HookProblem::Secret)?;
            let lo = hex_nibble(chunk[1]).ok_or(HookProblem::Secret)?;
            out[idx] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> zeroize::Zeroizing<String> {
        zeroize::Zeroizing::new(encode_lower_hex(&self.0))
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
        self.recent_timestamps.retain(|&ts| ts > cutoff);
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
    signing_secret: HookSigningSecret,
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
        signing_secret: HookSigningSecret,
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

    pub fn signing_secret(&self) -> &HookSigningSecret {
        &self.signing_secret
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
    UnknownHook,
    UnknownKey,
    DecryptionFailed,
    InvalidEnvelope,
    MissingSignature,
    DuplicateSignature,
    InvalidSignature,
    StaleTimestamp,
    BudgetExceeded,
    UnauthorizedCreator,
    ConversationUnavailable,
}

impl DeadLetterReason {
    pub fn parse(text: &str) -> Result<Self, HookProblem> {
        match text {
            "unknown_hook" => Ok(Self::UnknownHook),
            "unknown_key" => Ok(Self::UnknownKey),
            "decryption_failed" => Ok(Self::DecryptionFailed),
            "invalid_envelope" => Ok(Self::InvalidEnvelope),
            "missing_signature" => Ok(Self::MissingSignature),
            "duplicate_signature" => Ok(Self::DuplicateSignature),
            "invalid_signature" => Ok(Self::InvalidSignature),
            "stale_timestamp" => Ok(Self::StaleTimestamp),
            "budget_exceeded" => Ok(Self::BudgetExceeded),
            "unauthorized_creator" => Ok(Self::UnauthorizedCreator),
            "conversation_unavailable" => Ok(Self::ConversationUnavailable),
            _ => Err(HookProblem::Reason),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownHook => "unknown_hook",
            Self::UnknownKey => "unknown_key",
            Self::DecryptionFailed => "decryption_failed",
            Self::InvalidEnvelope => "invalid_envelope",
            Self::MissingSignature => "missing_signature",
            Self::DuplicateSignature => "duplicate_signature",
            Self::InvalidSignature => "invalid_signature",
            Self::StaleTimestamp => "stale_timestamp",
            Self::BudgetExceeded => "budget_exceeded",
            Self::UnauthorizedCreator => "unauthorized_creator",
            Self::ConversationUnavailable => "conversation_unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadLetterEntry {
    id: String,
    hook_id: String,
    hook_label: Option<String>,
    provider: Option<HookProvider>,
    seq: u64,
    received_at_seconds: u64,
    reason: DeadLetterReason,
}

impl DeadLetterEntry {
    pub fn new(
        id: String,
        hook_id: String,
        hook_label: Option<String>,
        provider: Option<HookProvider>,
        seq: u64,
        received_at_seconds: u64,
        reason: DeadLetterReason,
    ) -> Result<Self, HookProblem> {
        if id.is_empty() || id.len() > MAX_DEAD_LETTER_ID_BYTES || id.chars().any(char::is_control)
        {
            return Err(HookProblem::DeadLetterId);
        }
        if hook_id.is_empty()
            || hook_id.len() > MAX_HOOK_ID_BYTES
            || hook_id.chars().any(char::is_control)
        {
            return Err(HookProblem::Id);
        }
        if let Some(ref label) = hook_label {
            if label.is_empty()
                || label.len() > MAX_HOOK_LABEL_BYTES
                || label.chars().any(char::is_control)
            {
                return Err(HookProblem::Label);
            }
        }
        if seq == 0 || seq > MAX_EXPIRES_AT_SECONDS || received_at_seconds > MAX_EXPIRES_AT_SECONDS
        {
            return Err(HookProblem::Timestamp);
        }
        Ok(Self {
            id,
            hook_id,
            hook_label,
            provider,
            seq,
            received_at_seconds,
            reason,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn hook_id(&self) -> &str {
        &self.hook_id
    }

    pub fn hook_label(&self) -> Option<&str> {
        self.hook_label.as_deref()
    }

    pub fn provider(&self) -> Option<HookProvider> {
        self.provider
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn received_at_seconds(&self) -> u64 {
        self.received_at_seconds
    }

    pub fn reason(&self) -> DeadLetterReason {
        self.reason
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HooksStateSnapshot {
    pub owner_user_id: Option<String>,
    pub owner_hooks_url: Option<String>,
    pub after_seq: u64,
    pub hooks: Vec<HookRecord>,
    pub dead_letters: Vec<DeadLetterEntry>,
}

impl HooksStateSnapshot {
    pub fn align_to_owner(&mut self, user_id: &str, hooks_url: &str) -> bool {
        let switched = match (&self.owner_user_id, &self.owner_hooks_url) {
            (None, None) => false,
            (Some(existing_user), Some(existing_url))
                if existing_user == user_id && existing_url == hooks_url =>
            {
                false
            }
            _ => true,
        };
        if switched {
            self.after_seq = 0;
            self.hooks.clear();
            self.dead_letters.clear();
        }
        let changed = switched
            || self.owner_user_id.as_deref() != Some(user_id)
            || self.owner_hooks_url.as_deref() != Some(hooks_url);
        self.owner_user_id = Some(user_id.to_owned());
        self.owner_hooks_url = Some(hooks_url.to_owned());
        changed
    }

    pub fn matches_owner(&self, user_id: &str, hooks_url: &str) -> bool {
        match (&self.owner_user_id, &self.owner_hooks_url) {
            (None, None) => true,
            (Some(existing_user), Some(existing_url)) => {
                existing_user == user_id && existing_url == hooks_url
            }
            _ => false,
        }
    }

    pub fn add_hook(&mut self, record: HookRecord) -> Result<(), HookProblem> {
        if self.hooks.len() >= MAX_CLOUD_HOOKS {
            return Err(HookProblem::LimitReached);
        }
        self.hooks
            .retain(|existing| existing.hook_id() != record.hook_id());
        self.hooks.push(record);
        Ok(())
    }

    pub fn remove_hook(&mut self, hook_id: &HookId) -> Option<HookRecord> {
        let index = self
            .hooks
            .iter()
            .position(|existing| existing.hook_id() == hook_id)?;
        Some(self.hooks.remove(index))
    }

    pub fn hook_mut(&mut self, hook_id: &str) -> Option<&mut HookRecord> {
        self.hooks
            .iter_mut()
            .find(|existing| existing.hook_id().as_str() == hook_id)
    }

    pub fn hook(&self, hook_id: &str) -> Option<&HookRecord> {
        self.hooks
            .iter()
            .find(|existing| existing.hook_id().as_str() == hook_id)
    }

    pub fn push_dead_letter(&mut self, entry: DeadLetterEntry) {
        if self.dead_letters.len() >= MAX_CLOUD_DEAD_LETTERS {
            let overflow = self.dead_letters.len() + 1 - MAX_CLOUD_DEAD_LETTERS;
            self.dead_letters.drain(..overflow);
        }
        self.dead_letters.push(entry);
    }

    pub fn dismiss_dead_letter(&mut self, id: &str) -> bool {
        let before = self.dead_letters.len();
        self.dead_letters.retain(|item| item.id() != id);
        self.dead_letters.len() != before
    }
}

#[derive(Clone, PartialEq, Eq, Zeroize)]
#[zeroize(drop)]
pub struct InboxKeyPair {
    secret_key: [u8; 32],
    public_key: [u8; 32],
    key_id: [u8; 8],
    created_at_seconds: u64,
}

impl InboxKeyPair {
    pub fn new(
        secret_key: [u8; 32],
        public_key: [u8; 32],
        key_id: [u8; 8],
        created_at_seconds: u64,
    ) -> Self {
        Self {
            secret_key,
            public_key,
            key_id,
            created_at_seconds,
        }
    }

    pub fn secret_key(&self) -> &[u8; 32] {
        &self.secret_key
    }

    pub fn public_key(&self) -> &[u8; 32] {
        &self.public_key
    }

    pub fn public_key_hex(&self) -> String {
        encode_lower_hex(&self.public_key)
    }

    pub fn key_id(&self) -> [u8; 8] {
        self.key_id
    }

    pub fn created_at_seconds(&self) -> u64 {
        self.created_at_seconds
    }

    pub fn needs_rotation(&self, now_seconds: u64) -> bool {
        now_seconds.saturating_sub(self.created_at_seconds) >= INBOX_KEY_ROTATION_SECONDS
    }
}

impl fmt::Debug for InboxKeyPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InboxKeyPair")
            .field("public_key", &self.public_key_hex())
            .field("created_at_seconds", &self.created_at_seconds)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InboxKeyRing {
    current: InboxKeyPair,
    previous: Option<InboxKeyPair>,
}

impl InboxKeyRing {
    pub fn new(current: InboxKeyPair, previous: Option<InboxKeyPair>) -> Self {
        Self { current, previous }
    }

    pub fn current(&self) -> &InboxKeyPair {
        &self.current
    }

    pub fn previous(&self) -> Option<&InboxKeyPair> {
        self.previous.as_ref()
    }

    pub fn rotate(&self, next: InboxKeyPair) -> Self {
        Self {
            current: next,
            previous: Some(self.current.clone()),
        }
    }

    pub fn find_by_key_id(&self, key_id: &[u8; 8]) -> Option<&InboxKeyPair> {
        if &self.current.key_id() == key_id {
            return Some(&self.current);
        }
        if let Some(ref prev) = self.previous {
            if &prev.key_id() == key_id {
                return Some(prev);
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaSummary {
    pub tier: CloudTier,
    pub daily_ingest_used: u64,
    pub daily_ingest_limit: u64,
    pub daily_egress_used_bytes: u64,
    pub daily_egress_limit_bytes: u64,
    pub queued_events: u64,
    pub queued_events_limit: u64,
    pub queued_bytes: u64,
    pub queued_bytes_limit: u64,
}

impl QuotaSummary {
    pub fn default_for_tier(tier: CloudTier) -> Self {
        match tier {
            CloudTier::Free => Self {
                tier,
                daily_ingest_used: 0,
                daily_ingest_limit: 1_000,
                daily_egress_used_bytes: 0,
                daily_egress_limit_bytes: 50 * 1024 * 1024,
                queued_events: 0,
                queued_events_limit: 250,
                queued_bytes: 0,
                queued_bytes_limit: 10 * 1024 * 1024,
            },
            CloudTier::Pro => Self {
                tier,
                daily_ingest_used: 0,
                daily_ingest_limit: 20_000,
                daily_egress_used_bytes: 0,
                daily_egress_limit_bytes: 2 * 1024 * 1024 * 1024,
                queued_events: 0,
                queued_events_limit: 2_000,
                queued_bytes: 0,
                queued_bytes_limit: 100 * 1024 * 1024,
            },
            CloudTier::Max | CloudTier::Custom => Self {
                tier,
                daily_ingest_used: 0,
                daily_ingest_limit: 100_000,
                daily_egress_used_bytes: 0,
                daily_egress_limit_bytes: 10 * 1024 * 1024 * 1024,
                queued_events: 0,
                queued_events_limit: 10_000,
                queued_bytes: 0,
                queued_bytes_limit: 500 * 1024 * 1024,
            },
        }
    }
}

fn is_canonical_uuid(text: &str) -> bool {
    if text.len() != 36 {
        return false;
    }
    for (index, byte) in text.bytes().enumerate() {
        let hyphen = matches!(index, 8 | 13 | 18 | 23);
        if hyphen {
            if byte != b'-' {
                return false;
            }
        } else if !(byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
            return false;
        }
    }
    true
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn encode_lower_hex(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(TABLE[(byte >> 4) as usize]));
        out.push(char::from(TABLE[(byte & 0x0f) as usize]));
    }
    out
}
