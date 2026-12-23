//! What the sign-in owner asks of GitHub, the store and the audit. The
//! domain never sees these.
use async_trait::async_trait;

use crate::github::domain::{ConnectEnd, GithubAccount, GithubSignIn};

/// The store could not be read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreUnavailable;

/// Where the one sign-in is kept between runs. Every operation carries the
/// unlock generation that admitted it; a stale generation is StoreUnavailable.
/// `discard_plaintext` does not: a leftover file is removed at startup whether
/// or not the vault is unlocked, and its bytes are not read.
#[async_trait]
pub trait GithubTokenStore: Send + Sync {
    /// Remove a plaintext `sign-in.json` if one is there. Missing is success.
    /// A delete that does not succeed is [`StoreUnavailable`].
    async fn discard_plaintext(&self) -> Result<(), StoreUnavailable>;
    async fn load(&self, generation: u64) -> Result<Option<GithubSignIn>, StoreUnavailable>;
    async fn save(&self, generation: u64, sign_in: &GithubSignIn) -> Result<(), StoreUnavailable>;
    /// Within the captured generation, deleting an absent entry succeeds.
    async fn delete(&self, generation: u64) -> Result<(), StoreUnavailable>;
}

/// Who asked: the authenticated session's identity, as the audit names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

/// One record of a sign-in or a sign-out. Never a token or a code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubAuditRecord {
    /// Shared by an operation's requested record and its outcome.
    pub operation_id: String,
    /// Who started it. A sign-in finishing later is still theirs.
    pub caller: GithubCaller,
    pub event: GithubAuditEvent,
}

/// What decided that an attempt ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndCause {
    /// GitHub answered: declined, expired, or the app refused.
    GithubAnswered,
    /// The code's time ran out here with no answer that settled it.
    DeadlinePassed,
    /// GitHub could not be reached, or answered nothing usable, when asked
    /// for a code.
    GithubUnreachable,
    /// GitHub gave a sign-in that the gateway could not keep.
    StoreFailed,
    /// The local vault session changed before GitHub answered.
    VaultLocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GithubAuditEvent {
    /// Before GitHub is asked for a code. When it cannot be kept, nothing is
    /// asked.
    ConnectRequested,
    /// Approved, before the token is kept. When it cannot be kept, the token
    /// is dropped.
    Connected { account: GithubAccount },
    /// The attempt ended without a sign-in, other than by a cancel, and what
    /// decided it.
    ConnectEnded { end: ConnectEnd, cause: EndCause },
    /// The attempt was cancelled, by `by`, who may not be who started it.
    ConnectCancelled { by: GithubCaller },
    /// Before the token is deleted. When it cannot be kept, nothing is
    /// deleted.
    DisconnectRequested { account: GithubAccount },
    /// The token is deleted.
    Disconnected,
    /// The token could not be deleted and is still kept.
    DisconnectFailed,
}

/// The record could not be made durable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

#[async_trait]
pub trait GithubAudit: Send + Sync {
    async fn record(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable>;
    /// Blocking durable delivery when synchronous lifetime cleanup cannot await.
    /// Uses the same record identity/writer as ordinary delivery; failures remain visible.
    fn record_cleanup(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable>;
}

/// Cryptographic availability of the sign-in vault, independent of caller policy.
pub trait GithubAccess: Send + Sync {
    fn generation(&self) -> Option<u64>;
}

/// Generation-scoped bytes for the infrastructure sign-in codec. The vault
/// compares generation atomically with key access; this port grants no caller policy.
pub trait GithubSecret: Send + Sync {
    fn read(
        &self,
        generation: u64,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, StoreUnavailable>;
    fn write(&self, generation: u64, bytes: &[u8]) -> Result<(), StoreUnavailable>;
    fn delete(&self, generation: u64) -> Result<(), StoreUnavailable>;
}
