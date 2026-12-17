//! What the sign-in owner asks of GitHub, the store and the audit. The
//! domain never sees these.
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use super::super::domain::{
    AccessToken, ConnectEnd, GithubAccount, GithubReadKind, GithubRepository, GithubSignIn,
    GithubUserRead, GithubWriteKind,
};

/// The secret half of a device authorization, sent back with each poll.
/// `Debug` does not print it.
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCode(pub String);

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DeviceCode(..)")
    }
}

/// GitHub's answer to a request for a code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAuthorization {
    pub device_code: DeviceCode,
    /// What the person types on GitHub.
    pub user_code: String,
    /// Where they type it.
    pub verification_uri: String,
    /// How long the code lasts from now.
    pub expires_in: Duration,
    /// How long to wait between polls.
    pub interval: Duration,
}

/// GitHub's answer to one poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PollAnswer {
    /// The person has not answered yet.
    Pending,
    /// Polling too fast: wait `interval` from now on.
    SlowDown { interval: Duration },
    /// Approved.
    Granted(AccessToken),
    GrantedWithRefresh {
        token: AccessToken,
        refresh_token: AccessToken,
    },
    /// The code's time ran out.
    Expired,
    /// The person refused.
    Denied,
}

/// Why a call to GitHub did not answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiFailure {
    /// No answer: the network, a timeout, or GitHub's own failure (5xx).
    Unreachable,
    /// GitHub refused the app: an unknown client id, or the device flow is
    /// off for it.
    Rejected,
    /// GitHub refused the token.
    Unauthorized,
    /// An answer this adapter cannot read.
    Malformed,
    /// An answer larger than the call takes.
    TooLarge,
}

/// A fixed repository read did not produce a usable answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadFailure {
    /// The repository resource does not exist or is not visible to this sign-in.
    NotFound,
    /// GitHub refused this sign-in for the operation.
    Unauthorized,
    Forbidden,
    /// GitHub could not be reached, timed out, or failed on its side.
    Unreachable,
    /// GitHub's rate limit, primary or secondary: no answer yet, and the
    /// sign-in still good.
    RateLimited,
    /// GitHub answered with a redirect: a repository named by its old name
    /// was renamed or transferred. It is never followed; read it by id.
    Moved,
    /// The answer was larger than this read takes.
    TooLarge,
    /// A malformed answer, or a status this read does not expect.
    InvalidAnswer,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GithubAnswerMeta {
    pub date: Option<i64>,
    pub etag: Option<String>,
    pub remaining: Option<u64>,
    pub reset: Option<i64>,
    pub retry_after: Option<u64>,
    pub created: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GithubBody {
    Fresh { value: Value, bytes: usize },
    NotModified,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GithubResponse {
    pub meta: GithubAnswerMeta,
    pub body: Result<GithubBody, GithubReadFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshedTokens {
    pub token: AccessToken,
    pub refresh_token: Option<AccessToken>,
}

/// The three calls of a device-flow sign-in, for the Nessa GitHub App the
/// adapter was built for.
#[async_trait]
pub trait GithubApi: Send + Sync {
    async fn request_device_code(&self) -> Result<DeviceAuthorization, ApiFailure>;
    async fn poll(&self, device_code: &DeviceCode) -> Result<PollAnswer, ApiFailure>;
    async fn refresh_token(
        &self,
        _refresh_token: &AccessToken,
    ) -> Result<RefreshedTokens, ApiFailure> {
        Err(ApiFailure::Unauthorized)
    }
    /// The account `token` signs in as.
    async fn account(&self, token: &AccessToken) -> Result<GithubAccount, ApiFailure>;
    /// One bounded GET beneath the configured GitHub API host and repository.
    /// `etag` is sent as `If-None-Match`; a `304` is `NotModified` only then.
    async fn read_repository(
        &self,
        token: &AccessToken,
        repository: &GithubRepository,
        kind: GithubReadKind,
        etag: Option<&str>,
    ) -> GithubResponse;
    /// One bounded GET of the signed-in person's own installations. An
    /// adapter that cannot make it answers `InvalidAnswer`.
    async fn read_user(&self, _token: &AccessToken, _read: GithubUserRead) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::InvalidAnswer),
        }
    }
    async fn write_repository(
        &self,
        _token: &AccessToken,
        _repository: &GithubRepository,
        _kind: GithubWriteKind,
        _payload: Value,
    ) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::InvalidAnswer),
        }
    }
    /// One bounded GraphQL request: a query or mutation the caller owns as a
    /// constant, with its variables. A `200` answer is `Fresh` with GitHub's
    /// whole envelope (`data` and `errors`), which the caller reads. An
    /// adapter that cannot make it answers `InvalidAnswer`.
    async fn graphql(
        &self,
        _token: &AccessToken,
        _document: &'static str,
        _variables: Value,
    ) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::InvalidAnswer),
        }
    }
}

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
