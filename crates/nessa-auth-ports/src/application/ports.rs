use crate::domain::{
    Action, AudienceId, AuthContext, Credential, CredentialId, Grant, Membership, MembershipRole,
    PrincipalKind, Resource,
};
use std::{fmt, future::Future, pin::Pin};

pub type PortFuture<'a, T, E = AccessError> =
    Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

pub struct CredentialEvidence(Vec<u8>);
impl CredentialEvidence {
    pub fn new(bytes: Vec<u8>) -> Result<Self, AccessError> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 {
            return Err(AccessError::InvalidCredential);
        }
        Ok(Self(bytes))
    }
    pub fn expose_bytes(&self) -> &[u8] {
        &self.0
    }
}

pub struct SessionEvidence(Vec<u8>);
impl SessionEvidence {
    pub fn new(bytes: Vec<u8>) -> Result<Self, AccessError> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 {
            return Err(AccessError::InvalidCredential);
        }
        Ok(Self(bytes))
    }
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
pub enum AccessError {
    InvalidCredential,
    Denied,
    CredentialRevoked,
    CredentialExpired,
    InactiveMembership,
    IdentityMismatch,
    StaleRevision,
    Unavailable,
}
impl AccessError {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessRefusal {
    InvalidCredential,
    Denied,
    CredentialRevoked,
    CredentialExpired,
    InactiveMembership,
    IdentityMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCredential {
    pub credential_id: CredentialId,
    pub expires_at: Option<u64>,
}

pub trait CredentialVerifier: Send + Sync {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSessionCredential {
    pub credential_id: CredentialId,
}

pub trait SessionVerifier: Send + Sync {
    fn verify_session<'a>(
        &'a self,
        evidence: &'a SessionEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedSessionCredential>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonStanding {
    Active,
    Suspended,
    Removed,
    Unlisted,
    NotAPerson,
}

impl PersonStanding {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Removed => "removed",
            Self::Unlisted => "unlisted",
            Self::NotAPerson => "not_a_person",
        }
    }
}

pub trait PersonStandings: Send + Sync {
    fn standing(&self, principal: &crate::domain::PrincipalId) -> (PersonStanding, Option<u64>);
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccessSnapshot {
    pub origin: super::origin::CredentialOrigin,
    pub revocation: Option<super::revocation::CredentialRevocation>,
    pub credential: Credential,
    pub membership: Membership,
    pub principal_kind: crate::domain::PrincipalKind,
    pub standing: PersonStanding,
    pub view_revision: Option<u64>,
    pub revision: u64,
}
impl AccessSnapshot {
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
pub trait AccessReader: Send + Sync {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot>;
}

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

pub trait AccessAdmission: Send + Sync {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold>;
}

pub trait RegistryFence: Send + Sync {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>>;
}

pub trait Clock: Send + Sync {
    fn unix_milliseconds(&self) -> u64;
    fn unix_seconds(&self) -> u64 {
        self.unix_milliseconds() / 1000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

pub trait PolicyEvaluator: Send + Sync {
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuePath {
    Bootstrap,
    ProductIssue,
    AppIssue,
    WebhookIssue,
    SurfaceProvision,
    OwnerRecovery,
    Window,
    ExternalSignIn,
    StoredOnLoad,
}

impl IssuePath {
    pub const ALL: [Self; 9] = [
        Self::Bootstrap,
        Self::ProductIssue,
        Self::AppIssue,
        Self::WebhookIssue,
        Self::SurfaceProvision,
        Self::OwnerRecovery,
        Self::Window,
        Self::ExternalSignIn,
        Self::StoredOnLoad,
    ];
}

pub trait GrantPolicyEvaluator: Send + Sync {
    fn may_hold(
        &self,
        kind: PrincipalKind,
        grant: &Grant,
        path: IssuePath,
    ) -> Result<Decision, AccessError>;

    fn knows(&self, grant: &Grant) -> Result<bool, AccessError> {
        for kind in PrincipalKind::ALL {
            for path in IssuePath::ALL {
                if self.may_hold(kind, grant, path)? == Decision::Allow {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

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
