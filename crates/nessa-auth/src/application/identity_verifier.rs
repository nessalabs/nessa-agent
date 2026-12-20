//! Hosted sign-in: an identity provider (IdP) decides who is a member of the
//! organization and whether they are an admin; Nessa keeps its own principal,
//! membership and credential for them (ADR 1705, contract 11).
//!
//! ```text
//! identity token ── IdentityVerifier ── ExternalIdentity (issuer, subject, org, role, expiry)
//!                                              │
//!                                     ExternalMembers::admit   (registry: find, or create
//!                                              │                 just in time; a removed
//!                                     credential binding         membership stays removed)
//!                                              │
//!                                     AuthenticateSession / RefreshSession
//! ```
//!
//! The state page is `docs/state/services/auth/auth-hosted-sign-in.md`; its
//! model is `docs/state/tla/services/auth/HostedSignIn.tla`.
use super::directory_feed::{
    ApplyOutcome, DirectoryFact, DirectorySnapshot, FeedCursor, FeedState,
};
use super::ports::{
    AccessError, CredentialEvidence, CredentialVerifier, PortFuture, VerifiedCredential,
};
use crate::domain::{AudienceId, CredentialId};
use std::sync::Arc;

/// The organization role the provider gives a member. Any role the provider
/// names that is not exactly its admin role is a member, never an admin.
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

/// A verified identity token. The verifier checked the issuer, signature,
/// audience, organization and lifetime before returning it; nothing here is
/// a Nessa id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalIdentity {
    /// The exact issuer URL the token was signed by.
    pub issuer: String,
    /// The provider's subject, unique within its issuer.
    pub subject: String,
    /// The provider's organization the token was issued for (opaque).
    pub organization: String,
    /// The role the provider gave this member when the token was issued.
    pub role: ExternalRole,
    pub profile: ExternalProfile,
    /// When the provider issued the token, Unix seconds.
    pub issued_at: u64,
    /// Exclusive expiry, Unix seconds.
    pub expires_at: u64,
}

/// What a hosted gateway publishes at `GET /.well-known/nessa-identity`
/// (`IdentityProviderDiscovery` on the wire). It names no vendor: a client
/// speaks plain OpenID Connect to `issuer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInDescriptor {
    pub issuer: String,
    pub client_id: String,
    /// The organization deployment's id.
    pub audience: String,
    /// Always holds `openid`.
    pub scopes: Vec<String>,
    /// Extra authorize-request parameters the provider needs, such as the
    /// organization to sign in to. The adapter fills them; clients pass them
    /// through without reading them.
    pub authorize_parameters: Vec<(String, String)>,
    /// Which token of the provider's answer clients send to the gateway.
    pub presented_token: PresentedToken,
}

/// The token a client takes from the provider's token answer and sends to
/// the gateway: the one that names the organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentedToken {
    IdToken,
    AccessToken,
}

/// Verifies identity tokens from one configured provider.
pub trait IdentityVerifier: Send + Sync {
    /// Verify `token` (issuer, signature, audience, organization, lifetime at
    /// `now`). Any failure is `InvalidCredential`, or `Unavailable` when the
    /// provider's keys cannot be read.
    fn verify<'a>(
        &'a self,
        token: &'a CredentialEvidence,
        now: u64,
    ) -> PortFuture<'a, ExternalIdentity>;

    /// What clients need to sign in.
    fn descriptor(&self) -> SignInDescriptor;
}

/// The registry side of hosted sign-in and of the directory feed. One store
/// owns the external bindings, the memberships they lead to and the feed
/// state, so a fact and its cursor land in one write. Each write carries the
/// writer's epoch and lands only if what it read still holds; none names an
/// org-wide revision, so sign-ins never refuse a feed write
/// (`docs/state/tla/services/auth/DirectoryFeed.tla`, `WriteIfUnchanged`).
pub trait ExternalMembers: Send + Sync {
    fn admit<'a>(
        &'a self,
        identity: &'a ExternalIdentity,
        audience: &'a AudienceId,
        admission: &'a Admission,
    ) -> PortFuture<'a, Admitted>;

    /// How far the registry applied the feed.
    fn feed_state(&self) -> PortFuture<'_, FeedState>;

    /// Apply one fact and move the cursor to `fact.cursor` in one write,
    /// refused below `epoch`'s fence (`Deposed`) or when the stored cursor is
    /// no longer `expected` (`Stale`). A fact for an organization other than
    /// `organization`, the one this deployment follows, moves only the
    /// cursor. A removal of a person never seen records them
    /// removed. Applying a fact twice leaves the same membership. `at` is
    /// when this gateway applied it, kept with the change's evidence.
    fn apply<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        fact: &'a DirectoryFact,
        organization: &'a str,
        epoch: u64,
        at: u64,
    ) -> PortFuture<'a, ApplyOutcome>;

    /// Reconcile every hosted membership with `snapshot` in one write: listed
    /// people get their role, every other hosted person is removed, and
    /// nothing else about them changes. The cursor becomes the snapshot's and
    /// the resync time `snapshot.taken_at`.
    /// Guarded like `apply`.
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

/// Composition: one verifier that accepts either this gateway's own bearer
/// credentials (the operator, surfaces, apps) or an identity token. A token
/// is tried only when the bearer verifier refuses it as invalid, never when
/// the registry is unavailable.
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

/// A compact JWS: three dot-separated parts whose first is a base64url JSON
/// header. Nessa's own bearer credentials start with a fixed ASCII prefix that
/// is not one, so the two never compete for one input.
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
