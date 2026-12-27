use super::directory_feed::{
    ApplyOutcome, DirectoryFact, DirectorySnapshot, FeedCursor, FeedState,
};
use super::ports::{
    AccessError, CredentialEvidence, CredentialVerifier, PortFuture, VerifiedCredential,
};
use crate::domain::{AudienceId, CredentialId};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalRole {
    Admin,
    Member,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExternalProfile {
    pub display_name: Option<String>,
    pub email: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalIdentity {
    pub issuer: String,
    pub subject: String,
    pub organization: String,
    pub role: ExternalRole,
    pub profile: ExternalProfile,
    pub issued_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInDescriptor {
    pub issuer: String,
    pub client_id: String,
    pub audience: String,
    pub scopes: Vec<String>,
    pub authorize_parameters: Vec<(String, String)>,
    pub presented_token: PresentedToken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentedToken {
    IdToken,
    AccessToken,
}

pub trait IdentityVerifier: Send + Sync {
    fn verify<'a>(
        &'a self,
        token: &'a CredentialEvidence,
        now: u64,
    ) -> PortFuture<'a, ExternalIdentity>;

    fn descriptor(&self) -> SignInDescriptor;
}

pub trait ExternalMembers: Send + Sync {
    fn admit<'a>(
        &'a self,
        identity: &'a ExternalIdentity,
        audience: &'a AudienceId,
        admission: &'a Admission,
    ) -> PortFuture<'a, Admitted>;

    fn feed_state(&self) -> PortFuture<'_, FeedState>;

    fn apply<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        fact: &'a DirectoryFact,
        organization: &'a str,
        epoch: u64,
        at: u64,
    ) -> PortFuture<'a, ApplyOutcome>;

    fn resync<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        snapshot: &'a DirectorySnapshot,
        epoch: u64,
    ) -> PortFuture<'a, ApplyOutcome>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipSource {
    Feed,
    Listing,
    Roster,
    Token,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnterprisePerson {
    pub person_id: crate::domain::PrincipalId,
    pub display_name: crate::domain::PersonName,
    pub email: Option<crate::domain::NormalizedEmail>,
    pub provider_role: Option<ExternalRole>,
    pub of_one: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnterpriseSignInOutcome {
    Admitted(EnterprisePerson),
    Unlisted,
    Refused,
    Unavailable,
}

pub trait EnterpriseSignIn: Send + Sync {
    fn sign_in<'a>(
        &'a self,
        identity: &'a ExternalIdentity,
        client_id: &'a str,
    ) -> PortFuture<'a, EnterpriseSignInOutcome>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admission {
    pub epoch: u64,
    pub source: MembershipSource,
    pub at: u64,
    pub enterprise_person: Option<EnterprisePerson>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admitted {
    Credential(CredentialId),
    Unlisted,
}

pub trait ListingNudge: Send + Sync {
    fn nudge(&self);
}

pub struct HostedCredentials {
    pub identity: Arc<dyn IdentityVerifier>,
    pub members: Arc<dyn ExternalMembers>,
    pub clock: Arc<dyn super::ports::Clock>,
    pub epoch: u64,
    pub source: MembershipSource,
    pub nudge: Option<Arc<dyn ListingNudge>>,
    pub caught_up: Arc<std::sync::atomic::AtomicBool>,
    pub enterprise: std::sync::RwLock<Option<Arc<dyn EnterpriseSignIn>>>,
    pub client_id: String,
}

impl HostedCredentials {
    pub fn set_enterprise(&self, enterprise: Arc<dyn EnterpriseSignIn>) {
        if let Ok(mut guard) = self.enterprise.write() {
            *guard = Some(enterprise);
        }
    }
}

impl CredentialVerifier for HostedCredentials {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            let now = self.clock.unix_seconds();
            let enterprise = self.enterprise.read().ok().and_then(|guard| guard.clone());
            if let Some(enterprise) = enterprise {
                let identity = self.identity.verify(evidence, now).await?;
                let person = match enterprise.sign_in(&identity, &self.client_id).await? {
                    EnterpriseSignInOutcome::Admitted(person) => person,
                    EnterpriseSignInOutcome::Unlisted => {
                        if let Some(nudge) = &self.nudge {
                            nudge.nudge();
                        }
                        return Err(AccessError::Unavailable);
                    }
                    EnterpriseSignInOutcome::Refused => {
                        return Err(AccessError::InvalidCredential);
                    }
                    EnterpriseSignInOutcome::Unavailable => {
                        return Err(AccessError::Unavailable);
                    }
                };
                let admission = Admission {
                    epoch: self.epoch,
                    source: self.source,
                    at: now,
                    enterprise_person: Some(person),
                };
                let credential_id =
                    match self.members.admit(&identity, audience, &admission).await? {
                        Admitted::Credential(credential_id) => credential_id,
                        Admitted::Unlisted => {
                            if let Some(nudge) = &self.nudge {
                                nudge.nudge();
                            }
                            return Err(AccessError::Unavailable);
                        }
                    };
                return Ok(VerifiedCredential {
                    credential_id,
                    expires_at: Some(identity.expires_at),
                });
            }
            if !self.caught_up.load(std::sync::atomic::Ordering::Acquire) {
                return Err(AccessError::Unavailable);
            }
            let identity = self.identity.verify(evidence, now).await?;
            let admission = Admission {
                epoch: self.epoch,
                source: self.source,
                at: now,
                enterprise_person: None,
            };
            let credential_id = match self.members.admit(&identity, audience, &admission).await? {
                Admitted::Credential(credential_id) => credential_id,
                Admitted::Unlisted => {
                    if let Some(nudge) = &self.nudge {
                        nudge.nudge();
                    }
                    return Err(AccessError::Unavailable);
                }
            };
            Ok(VerifiedCredential {
                credential_id,
                expires_at: Some(identity.expires_at),
            })
        })
    }
}

pub struct EitherCredential {
    pub own: Arc<dyn CredentialVerifier>,
    pub hosted: Arc<HostedCredentials>,
}

impl CredentialVerifier for EitherCredential {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            match self.own.verify(evidence, audience).await {
                Err(AccessError::InvalidCredential) if looks_like_jwt(evidence) => {
                    self.hosted.verify(evidence, audience).await
                }
                other => other,
            }
        })
    }
}

pub fn looks_like_jwt(evidence: &CredentialEvidence) -> bool {
    use base64::Engine as _;
    let bytes = evidence.expose_bytes();
    let mut parts = bytes.split(|byte| *byte == b'.');
    let header = parts.next().unwrap_or_default();
    if parts.count() != 2 {
        return false;
    }
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(header)
        .is_ok_and(|decoded| decoded.first() == Some(&b'{'))
}
