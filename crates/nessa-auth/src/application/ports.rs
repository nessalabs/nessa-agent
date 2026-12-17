//! Implement these ports in local or hosted adapters. Choose adapters in composition.
use crate::domain::{
    Action, AudienceId, AuthContext, Credential, CredentialId, Grant, Membership, MembershipRole,
    PrincipalKind, Resource,
};
use std::{fmt, future::Future, pin::Pin};

/// Runtime-neutral boxed future borrowing its adapter and input for `'a`.
/// Adapters return typed failures and must not hide unavailable state as success.
pub type PortFuture<'a, T, E = AccessError> =
    Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

/// Private credential bytes: deliberately no Serialize, Clone, Display, or derived Debug.
/// This wrapper redacts diagnostics; it does not promise memory zeroization.
pub struct CredentialEvidence(Vec<u8>);
impl CredentialEvidence {
    /// Take ownership of `bytes`; reject empty evidence and values over 16 KiB.
    /// Construction checks size only, not authenticity.
    pub fn new(bytes: Vec<u8>) -> Result<Self, AccessError> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 {
            return Err(AccessError::InvalidCredential);
        }
        Ok(Self(bytes))
    }
    /// Borrow secret bytes for verification. Never log or serialize this slice.
    pub fn expose_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Opaque browser or host session proof. It contains no identity or authority.
/// Deliberately no Serialize, Clone, Display, or derived Debug.
pub struct SessionEvidence(Vec<u8>);
impl SessionEvidence {
    /// Take ownership of a bounded opaque session identifier.
    pub fn new(bytes: Vec<u8>) -> Result<Self, AccessError> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 {
            return Err(AccessError::InvalidCredential);
        }
        Ok(Self(bytes))
    }
    /// Borrow secret bytes for verification. Never log or serialize this slice.
    pub fn expose_bytes(&self) -> &[u8] {
        &self.0
    }
}
impl fmt::Debug for SessionEvidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionEvidence([REDACTED])")
    }
}
impl fmt::Debug for CredentialEvidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CredentialEvidence([REDACTED])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Application failures without provider-specific payloads or credential secrets.
pub enum AccessError {
    /// Proof is invalid, expired, revoked, or not yet valid.
    InvalidCredential,
    /// Current policy refused the requested operation after session validation.
    Denied,
    /// A previously authenticated credential has been revoked.
    CredentialRevoked,
    /// A previously authenticated session or credential has expired.
    CredentialExpired,
    /// The linked membership is disabled.
    InactiveMembership,
    /// Credential, audience, or membership identifiers do not agree.
    IdentityMismatch,
    /// Current authorization state predates the revision already verified for the session.
    StaleRevision,
    /// A required verifier, store, or policy authority is unavailable.
    Unavailable,
}
impl AccessError {
    /// The one classifier of access failures: `None` when the authority could
    /// not answer now ([`Self::Unavailable`], [`Self::StaleRevision`]), so
    /// asking again later can pass; otherwise the refusal, which stands until
    /// something about the caller changes. Every admission, read and close
    /// that splits passing failures from standing ones asks this.
    #[must_use]
    pub const fn refusal(self) -> Option<AccessRefusal> {
        match self {
            Self::Unavailable | Self::StaleRevision => None,
            Self::InvalidCredential => Some(AccessRefusal::InvalidCredential),
            Self::Denied => Some(AccessRefusal::Denied),
            Self::CredentialRevoked => Some(AccessRefusal::CredentialRevoked),
            Self::CredentialExpired => Some(AccessRefusal::CredentialExpired),
            Self::InactiveMembership => Some(AccessRefusal::InactiveMembership),
            Self::IdentityMismatch => Some(AccessRefusal::IdentityMismatch),
        }
    }

    /// Whether the failure is about this moment, not about the caller:
    /// [`Self::refusal`] has none.
    #[must_use]
    pub const fn is_momentary(self) -> bool {
        self.refusal().is_none()
    }
}
impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for AccessError {}

/// An [`AccessError`] that stands: the caller was refused, not left waiting.
/// Only [`AccessError::refusal`] makes one, so a reader that maps refusals to
/// finer answers matches this, and cannot classify a passing failure itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessRefusal {
    /// [`AccessError::InvalidCredential`].
    InvalidCredential,
    /// [`AccessError::Denied`].
    Denied,
    /// [`AccessError::CredentialRevoked`].
    CredentialRevoked,
    /// [`AccessError::CredentialExpired`].
    CredentialExpired,
    /// [`AccessError::InactiveMembership`].
    InactiveMembership,
    /// [`AccessError::IdentityMismatch`].
    IdentityMismatch,
}

/// A trusted adapter verifies the secret/issuer/audience and resolves its binding.
/// It cannot turn an arbitrary input DTO into a trusted application context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCredential {
    /// Verified Nessa binding ID; never a raw unverified provider subject.
    pub credential_id: CredentialId,
    /// Exclusive proof expiration in Unix seconds. At this instant the proof is invalid.
    pub expires_at: Option<u64>,
}

/// Adapter that verifies proof validity and resolves a Nessa credential binding.
/// Hosted adapters must validate issuer and audience before returning a binding.
/// No DTO mapping or credential-ID lookup alone satisfies this contract.
pub trait CredentialVerifier: Send + Sync {
    /// Verify `evidence` for the server-selected `audience`, not a client-selected
    /// trust policy. Return its binding and exclusive proof expiry, or a typed
    /// failure. This does not check current Nessa membership or authorize an action.
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential>;
}

/// Trusted result of resolving an opaque browser or host session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSessionCredential {
    /// Credential binding owned by the verified server-side session record.
    pub credential_id: CredentialId,
}

/// Verifies an opaque browser or host session and resolves its credential binding.
/// Implementations must validate the session ID and its deployment-specific
/// constraints before returning. A raw credential ID is not session proof.
pub trait SessionVerifier: Send + Sync {
    /// Resolve verified opaque `evidence` for the server-selected `audience`.
    fn verify_session<'a>(
        &'a self,
        evidence: &'a SessionEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedSessionCredential>;
}

/// Credential and membership must come from one committed authorization revision.
#[derive(Debug, Clone, PartialEq)]
pub struct AccessSnapshot {
    /// Actual original issuance read coherently from this authority's journal.
    pub origin: super::origin::CredentialOrigin,
    /// Actual original revocation from the same journal/snapshot, absent only
    /// while the credential has not been revoked. This carries no bearer.
    pub revocation: Option<super::revocation::CredentialRevocation>,
    /// Current secret-free credential metadata.
    pub credential: Credential,
    /// Membership linked to the credential actor and organization.
    pub membership: Membership,
    /// Committed authorization-state version used for this snapshot.
    pub revision: u64,
}
impl AccessSnapshot {
    /// Consume coherent revocation evidence when lifecycle coordination needs it.
    /// Absence with revoked metadata, a different credential/history or a future
    /// journal revision fails closed; no actor is reconstructed from the caller.
    pub fn revocation_fact(
        &self,
    ) -> Result<Option<&super::revocation::CredentialRevocation>, AccessError> {
        if !self.origin.matches(&self.credential, self.revision) {
            return Err(AccessError::IdentityMismatch);
        }
        match (self.credential.revoked_at(), self.revocation.as_ref()) {
            (None, None) => Ok(None),
            (Some(_), Some(fact))
                if fact.matches(&self.credential, self.revision)
                    && fact.sequence() > self.origin.sequence()
                    && fact.revision() >= self.origin.revision() =>
            {
                Ok(Some(fact))
            }
            (Some(_), None) => Err(AccessError::Unavailable),
            _ => Err(AccessError::IdentityMismatch),
        }
    }
}
/// Read current credential and membership metadata from one committed revision.
pub trait AccessReader: Send + Sync {
    /// Resolve `credential` and its corresponding membership coherently.
    /// Missing records or an unavailable authority must return an error. Session
    /// assembly rechecks linkage. Reads starting after a mutation publishes must
    /// observe that revision or newer; concurrent reads may observe either complete
    /// revision. Returned snapshots remain owned and unchanged after publication.
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot>;
}

/// A coherent access read kept still through one bounded external effect.
/// This is synchronization evidence, not an authorization decision. Callers
/// still validate identity, expiry and Cedar policy, and own the effect deadline.
pub struct AccessHold {
    pub snapshot: AccessSnapshot,
    _keep: Box<dyn Send>,
}

impl AccessHold {
    pub fn held(snapshot: AccessSnapshot, keep: impl Send + 'static) -> Self {
        Self {
            snapshot,
            _keep: Box::new(keep),
        }
    }
}

/// Credential mutation and effect admission share this authority's fence.
/// A successful mutation waits for previously held effects; subsequent holds
/// observe the mutation. Implementations must cover every mutation entry point.
pub trait AccessAdmission: Send + Sync {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold>;
}

/// The registry kept still while a check reads a person's teams and the
/// effect it admits starts: no change to the registry lands until the value
/// returned drops. It reads nothing; the check reads the closure itself.
pub trait RegistryFence: Send + Sync {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>>;
}

/// Absolute time for credential expiration, distinct from the server uptime clock.
pub trait Clock: Send + Sync {
    /// Current absolute Unix time in milliseconds, used to advertise deadlines.
    fn unix_milliseconds(&self) -> u64;
    /// Whole Unix seconds for credential expiry, derived from the same clock.
    fn unix_seconds(&self) -> u64 {
        self.unix_milliseconds() / 1000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Result of evaluating one action against current policy and credential limits.
pub enum Decision {
    /// Current policy permits this specific request.
    Allow,
    /// Current policy does not permit this request.
    Deny,
}

/// The application supplies authoritative resource ownership and current state.
/// A session context alone never implies current permission.
pub trait PolicyEvaluator: Send + Sync {
    /// Evaluate `action` on authoritative `resource` for the verified `context`.
    /// `snapshot` must be current and correspond to that context. Implementations
    /// must enforce tenant ownership, active membership, and credential limits;
    /// missing/invalid policy data must not produce Allow. This port has no default
    /// implementation. The caller owns admission ordering and expiry rechecks.
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError>;
}

/// Which way a credential is coming into, or already sits in, the registry.
/// It is a fact the policy reads, not a verdict: whether a path may hand out
/// administration is the policy's answer, never this value's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuePath {
    /// The local operator creates the owner credential of a new registry.
    Bootstrap,
    /// A signed-in administrator issues a credential over the product protocol.
    ProductIssue,
    /// The registry owner approves this app identity and exact operations.
    AppIssue,
    /// An outbound webhook registration proposes its integration credential.
    WebhookIssue,
    /// The local operator provisions a surface's credential offline.
    SurfaceProvision,
    /// The local operator replaces the owner credential offline.
    OwnerRecovery,
    Window,
    /// An identity-provider member's first sign-in on a hosted gateway. The
    /// provider, not a Nessa admin, decided the membership and its role.
    ExternalSignIn,
    /// A credential already in the registry, checked again when it is read.
    StoredOnLoad,
}

/// Which credentials may exist at all: who one may be issued to, and which
/// grants it may carry. Asked when one is issued and whenever the registry
/// holding it is read or written. A credential exists only when this allows
/// it; the request-time [`PolicyEvaluator`] then decides each use of it.
///
/// Missing or invalid policy data must not produce Allow, and a caller treats
/// any answer but `Ok(Allow)` as a refusal.
pub trait GrantPolicyEvaluator: Send + Sync {
    /// Whether a principal of `kind` may hold `grant` when the credential
    /// comes in by `path`.
    fn may_hold(
        &self,
        kind: PrincipalKind,
        grant: &Grant,
        path: IssuePath,
    ) -> Result<Decision, AccessError>;

    /// Whether a new credential may be issued by `path` to a principal of
    /// `kind` whose membership has `role`, for `gateway` (the resource the
    /// credential will be good on, in the membership's organization).
    fn may_issue(
        &self,
        kind: PrincipalKind,
        role: MembershipRole,
        gateway: &Resource,
        path: IssuePath,
    ) -> Result<Decision, AccessError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spec_ndev_063_the_classifier_splits_every_access_error() {
        for (error, refusal) in [
            (AccessError::Unavailable, None),
            (AccessError::StaleRevision, None),
            (
                AccessError::InvalidCredential,
                Some(AccessRefusal::InvalidCredential),
            ),
            (AccessError::Denied, Some(AccessRefusal::Denied)),
            (
                AccessError::CredentialRevoked,
                Some(AccessRefusal::CredentialRevoked),
            ),
            (
                AccessError::CredentialExpired,
                Some(AccessRefusal::CredentialExpired),
            ),
            (
                AccessError::InactiveMembership,
                Some(AccessRefusal::InactiveMembership),
            ),
            (
                AccessError::IdentityMismatch,
                Some(AccessRefusal::IdentityMismatch),
            ),
        ] {
            assert_eq!(error.refusal(), refusal, "{error:?}");
            assert_eq!(error.is_momentary(), refusal.is_none(), "{error:?}");
        }
    }
    #[test]
    fn evidence_is_bounded_and_redacted() {
        assert!(CredentialEvidence::new(vec![]).is_err());
        assert!(CredentialEvidence::new(vec![0; 16 * 1024 + 1]).is_err());
        assert_eq!(
            format!(
                "{:?}",
                CredentialEvidence::new(b"private".to_vec()).unwrap()
            ),
            "CredentialEvidence([REDACTED])"
        );
        assert!(SessionEvidence::new(vec![]).is_err());
        assert!(SessionEvidence::new(vec![0; 16 * 1024 + 1]).is_err());
        assert_eq!(
            format!("{:?}", SessionEvidence::new(b"private".to_vec()).unwrap()),
            "SessionEvidence([REDACTED])"
        );
    }
}
