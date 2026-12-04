//! Hosted people in the local registry: the external bindings a hosted
//! gateway's identity provider decides, and the directory feed's position
//! (`docs/state/services/auth/auth-directory-feed.md`).
//!
//! One row per (issuer, provider user id) holds what the provider last said
//! about that person (admin, member or removed) and, once they signed in, the
//! Nessa credential the row leads to. Both writers key on that pair: a feed
//! fact writes the row even for a person who never signed in, so a sign-in
//! finds it. Each write carries the writer's epoch and lands only if what it
//! read still holds: a create only while no row exists, a feed write only
//! while the stored cursor is the one it read (`DirectoryFeed.tla`,
//! `WriteIfUnchanged`). No write here names the registry revision.
use super::*;
use crate::application::directory_feed::{
    ApplyOutcome, DirectoryFact, DirectorySnapshot, FeedCursor, FeedState, MembershipChange,
};
use crate::application::identity_verifier::{
    Admission, ExternalIdentity, ExternalMembers, ExternalRole, RoleOwner,
};
use sha2::{Digest, Sha256};

/// Clock difference allowed between this gateway and the provider when a
/// token's `iat` is compared with the last resync time.
const RESYNC_SKEW_SECONDS: u64 = 60;
/// How many standing changes the registry keeps, newest last.
pub const KEPT_EXTERNAL_TRANSITIONS: usize = 4096;
/// The grants every hosted person's credential holds. Whether admin powers
/// apply is the membership role's, which the provider decides.
const EXTERNAL_ACTIONS: [&str; 4] = [
    "server.read",
    "conversation.read",
    "conversation.write",
    "credential.manage",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Standing {
    Admin,
    Member,
    Removed,
}

impl Standing {
    fn of(change: MembershipChange) -> Self {
        match change {
            MembershipChange::Active(ExternalRole::Admin) => Self::Admin,
            MembershipChange::Active(ExternalRole::Member) => Self::Member,
            MembershipChange::Removed => Self::Removed,
        }
    }
    fn role(role: ExternalRole) -> Self {
        Self::of(MembershipChange::Active(role))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ExternalPerson {
    issuer: String,
    subject: String,
    standing: Standing,
    /// Set once the person signed in: the credential this row leads to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    credential_id: Option<String>,
    /// Without a directory feed: the `iat` of the newest token seen, so an
    /// older token handed in late never changes the role back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token_issued_at: Option<u64>,
}

/// Why a hosted person's standing changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum ExternalCause {
    /// Their first sign-in created the membership with the token's role.
    SignIn,
    /// No directory feed: a newer token carried another role.
    Token { issued_at: u64 },
    /// A directory fact, at this feed position.
    Directory { cursor: String },
    /// The cursor was lost and the member list was read again.
    Resync { cursor: Option<String> },
}

/// Who a change came from: the person signing in, or the provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum ExternalInitiator {
    Principal { id: String },
    Provider { issuer: String },
}

/// One change of a hosted person's standing, committed with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ExternalTransition {
    sequence: u64,
    revision: u64,
    issuer: String,
    subject: String,
    /// `None` when nothing was recorded for the person before.
    before: Option<Standing>,
    after: Standing,
    cause: ExternalCause,
    initiator: ExternalInitiator,
    at: u64,
}

/// The cause, initiator and time a standing change is recorded with.
struct Change {
    cause: ExternalCause,
    initiator: ExternalInitiator,
    at: u64,
}

impl Change {
    fn from_provider(issuer: &str, cause: ExternalCause, at: u64) -> Self {
        Self {
            cause,
            initiator: ExternalInitiator::Provider {
                issuer: issuer.to_owned(),
            },
            at,
        }
    }

    fn from_person(issuer: &str, subject: &str, cause: ExternalCause, at: u64) -> Self {
        Self {
            cause,
            initiator: ExternalInitiator::Principal {
                id: ids(issuer, subject).0,
            },
            at,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ExternalState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    people: Vec<ExternalPerson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resynced_at: Option<u64>,
    /// The highest leader epoch that wrote here; a lower one is refused.
    #[serde(default)]
    fence: u64,
    /// The newest standing changes, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    transitions: Vec<ExternalTransition>,
}

impl ExternalState {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn person(&self, issuer: &str, subject: &str) -> Option<&ExternalPerson> {
        self.people
            .iter()
            .find(|person| person.issuer == issuer && person.subject == subject)
    }

    /// The credential a stored external proof names must be the one its row
    /// leads to.
    pub(super) fn binds(&self, proof: &ExternalProof, credential_id: &str) -> bool {
        let ExternalProof::IdentityToken { issuer, subject } = proof;
        self.person(issuer, subject)
            .is_some_and(|person| person.credential_id.as_deref() == Some(credential_id))
    }
}

/// How a hosted person's credential is proved: by an identity token from
/// this issuer for this subject, never by a stored secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum ExternalProof {
    IdentityToken { issuer: String, subject: String },
}

/// Deterministic Nessa ids for one (issuer, subject): the same person always
/// gets the same principal, membership and credential back.
fn ids(issuer: &str, subject: &str) -> (String, String, String) {
    let mut hash = Sha256::new();
    hash.update(issuer.as_bytes());
    hash.update([0]);
    hash.update(subject.as_bytes());
    let digest = hash.finalize();
    let key: String = digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (
        format!("ext_principal_{key}"),
        format!("ext_membership_{key}"),
        format!("ext_credential_{key}"),
    )
}

fn membership_role(standing: Standing) -> MembershipRoleDto {
    match standing {
        Standing::Admin => MembershipRoleDto::Admin,
        Standing::Member | Standing::Removed => MembershipRoleDto::Member,
    }
}

/// Write `standing` through to the person's Nessa membership, if they have
/// one: removed disables it, a role sets it.
fn mirror(registry: &mut Registry, issuer: &str, subject: &str, standing: Standing) {
    let (_, membership_id, _) = ids(issuer, subject);
    if let Some(membership) = registry
        .memberships
        .iter_mut()
        .find(|membership| membership.id == membership_id)
    {
        if standing == Standing::Removed {
            membership.state = MembershipStateDto::Disabled;
        } else {
            membership.state = MembershipStateDto::Active;
            membership.role = membership_role(standing);
        }
    }
}

/// The one way a hosted person's standing changes: the row, their Nessa
/// membership and the evidence of the change move together. Setting the
/// standing it already has records nothing.
fn set_standing(
    registry: &mut Registry,
    issuer: &str,
    subject: &str,
    standing: Standing,
    change: Change,
) {
    let before = registry
        .external
        .person(issuer, subject)
        .map(|person| person.standing);
    match registry
        .external
        .people
        .iter_mut()
        .find(|person| person.issuer == issuer && person.subject == subject)
    {
        Some(person) => person.standing = standing,
        None => registry.external.people.push(ExternalPerson {
            issuer: issuer.to_owned(),
            subject: subject.to_owned(),
            standing,
            credential_id: None,
            token_issued_at: None,
        }),
    }
    mirror(registry, issuer, subject, standing);
    if before == Some(standing) {
        return;
    }
    let sequence = registry
        .external
        .transitions
        .last()
        .map_or(1, |last| last.sequence + 1);
    registry.external.transitions.push(ExternalTransition {
        sequence,
        revision: registry.revision,
        issuer: issuer.to_owned(),
        subject: subject.to_owned(),
        before,
        after: standing,
        cause: change.cause,
        initiator: change.initiator,
        at: change.at,
    });
    let overflow = registry
        .external
        .transitions
        .len()
        .saturating_sub(KEPT_EXTERNAL_TRANSITIONS);
    registry.external.transitions.drain(..overflow);
}

fn person_mut<'a>(
    registry: &'a mut Registry,
    issuer: &str,
    subject: &str,
) -> Option<&'a mut ExternalPerson> {
    registry
        .external
        .people
        .iter_mut()
        .find(|person| person.issuer == issuer && person.subject == subject)
}

/// Without a directory feed, a token newer than every one seen before says
/// the person's role now.
fn token_moves(roles: RoleOwner, person: &ExternalPerson, identity: &ExternalIdentity) -> bool {
    roles == RoleOwner::Token
        && person
            .token_issued_at
            .is_none_or(|seen| identity.issued_at > seen)
}

fn take_token_role(registry: &mut Registry, identity: &ExternalIdentity, at: u64) {
    set_standing(
        registry,
        &identity.issuer,
        &identity.subject,
        Standing::role(identity.role),
        Change::from_person(
            &identity.issuer,
            &identity.subject,
            ExternalCause::Token {
                issued_at: identity.issued_at,
            },
            at,
        ),
    );
    if let Some(person) = person_mut(registry, &identity.issuer, &identity.subject) {
        person.token_issued_at = Some(identity.issued_at);
    }
}

fn deposed(epoch: u64, fence: u64) -> bool {
    nessa_deployment::Epoch::new(epoch).map_or(fence > 0, |epoch| {
        epoch.against(fence) == nessa_deployment::Fenced::Deposed
    })
}

/// Raise the fence to `epoch`, or refuse a lower one.
fn fenced(registry: &mut Registry, epoch: u64) -> bool {
    if deposed(epoch, registry.external.fence) {
        return false;
    }
    registry.external.fence = epoch;
    true
}

fn organization_of(registry: &Registry) -> Result<String, LocalStoreError> {
    registry
        .memberships
        .iter()
        .find(|membership| membership.id == registry.owner_membership_id)
        .map(|membership| membership.organization_id.clone())
        .ok_or(LocalStoreError::Corrupt)
}

fn access(_: LocalStoreError) -> AccessError {
    AccessError::Unavailable
}

/// The registry this write will commit: a copy one revision on.
fn next_of(current: &Registry) -> Result<Registry, LocalStoreError> {
    let mut next = current.clone();
    next.revision = next
        .revision
        .checked_add(1)
        .ok_or(LocalStoreError::Capacity)?;
    Ok(next)
}

impl LocalCredentialStore {
    fn commit_external(
        &self,
        slot: &mut RegistrySlot<'_>,
        next: Registry,
    ) -> Result<(), LocalStoreError> {
        self.persist(&next)?;
        let revision = next.revision;
        **slot = Some(next.clone());
        self.publish_snapshot(next)?;
        self.publish_revision(revision);
        Ok(())
    }

    fn admit_external(
        &self,
        identity: &ExternalIdentity,
        audience: &AudienceId,
        admission: &Admission,
    ) -> Result<CredentialId, AccessError> {
        let mut slot = self.slot().map_err(access)?;
        let current = slot.as_ref().ok_or(AccessError::Unavailable)?;
        if current.gateway_id != audience.as_str() {
            return Err(AccessError::InvalidCredential);
        }
        let (principal_id, membership_id, credential_id) = ids(&identity.issuer, &identity.subject);
        let standing = match current.external.person(&identity.issuer, &identity.subject) {
            Some(person) => {
                if person.standing == Standing::Removed {
                    return Err(AccessError::InactiveMembership);
                }
                if let Some(id) = &person.credential_id {
                    let id = CredentialId::new(id.clone()).map_err(|_| AccessError::Unavailable)?;
                    if !token_moves(admission.roles, person, identity) {
                        return Ok(id);
                    }
                    let mut next = next_of(current).map_err(access)?;
                    if !fenced(&mut next, admission.epoch) {
                        return Err(AccessError::Unavailable);
                    }
                    take_token_role(&mut next, identity, admission.at);
                    self.commit_external(&mut slot, next).map_err(access)?;
                    return Ok(id);
                }
                person.standing
            }
            None => {
                if current
                    .external
                    .resynced_at
                    .is_some_and(|at| identity.issued_at < at.saturating_add(RESYNC_SKEW_SECONDS))
                {
                    return Err(AccessError::Unavailable);
                }
                Standing::role(identity.role)
            }
        };
        let mut next = next_of(current).map_err(access)?;
        if !fenced(&mut next, admission.epoch) {
            return Err(AccessError::Unavailable);
        }
        let organization_id = organization_of(&next).map_err(access)?;
        let metadata = CredentialMetadataDto {
            id: credential_id.clone(),
            principal_id: principal_id.clone(),
            organization_id: organization_id.clone(),
            audience_id: next.gateway_id.clone(),
            issued_at: identity.issued_at,
            expires_at: None,
            revoked_at: None,
            grants: EXTERNAL_ACTIONS
                .iter()
                .map(|action| CredentialGrantDto {
                    action: (*action).to_owned(),
                    resource: ResourceDto {
                        organization_id: organization_id.clone(),
                        id: next.gateway_id.clone(),
                    },
                })
                .collect(),
        };
        let credential = domain_credential(&metadata).map_err(access)?;
        let principal = PrincipalInputDto {
            id: principal_id.clone(),
            kind: PrincipalKindDto::Human,
            display_name: None,
        };
        let membership = MembershipInputDto {
            id: membership_id,
            principal_id: principal_id.clone(),
            organization_id,
            role: membership_role(standing),
            state: MembershipStateDto::Active,
        };
        let kind = principal_kind(&principal).map_err(access)?;
        validate_recipient(
            self.grants.as_ref(),
            kind,
            &membership,
            &next.gateway_id,
            IssuePath::ExternalSignIn,
        )
        .map_err(access)?;
        validate_grants(
            self.grants.as_ref(),
            &metadata,
            kind,
            &next.gateway_id,
            IssuePath::ExternalSignIn,
        )
        .map_err(access)?;
        record_transition(
            &mut next,
            &credential
                .issued(
                    IssuanceCause::ExternalSignIn,
                    Initiator::Principal(
                        PrincipalId::new(principal_id).map_err(|_| AccessError::Unavailable)?,
                    ),
                )
                .map_err(|_| AccessError::Unavailable)?,
            None,
        )
        .map_err(access)?;
        next.principals.push(principal);
        next.memberships.push(membership);
        next.credentials.push(StoredCredential {
            metadata,
            verifier: StoredProof::External(ExternalProof::IdentityToken {
                issuer: identity.issuer.clone(),
                subject: identity.subject.clone(),
            }),
        });
        set_standing(
            &mut next,
            &identity.issuer,
            &identity.subject,
            standing,
            Change::from_person(
                &identity.issuer,
                &identity.subject,
                ExternalCause::SignIn,
                admission.at,
            ),
        );
        if let Some(person) = person_mut(&mut next, &identity.issuer, &identity.subject) {
            person.credential_id = Some(credential_id.clone());
            if admission.roles == RoleOwner::Token {
                person.token_issued_at = Some(identity.issued_at);
            }
        }
        self.commit_external(&mut slot, next).map_err(access)?;
        CredentialId::new(credential_id).map_err(|_| AccessError::Unavailable)
    }

    fn apply_fact(
        &self,
        expected: Option<&FeedCursor>,
        fact: &DirectoryFact,
        organization: &str,
        epoch: u64,
        at: u64,
    ) -> Result<ApplyOutcome, LocalStoreError> {
        let mut slot = self.slot()?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        if deposed(epoch, current.external.fence) {
            return Ok(ApplyOutcome::Deposed);
        }
        if current.external.cursor.as_deref() != expected.map(FeedCursor::as_str) {
            return Ok(ApplyOutcome::Stale);
        }
        let mut next = next_of(current)?;
        fenced(&mut next, epoch);
        if fact.organization == organization {
            set_standing(
                &mut next,
                &fact.issuer,
                &fact.subject,
                Standing::of(fact.change),
                Change::from_provider(
                    &fact.issuer,
                    ExternalCause::Directory {
                        cursor: fact.cursor.as_str().to_owned(),
                    },
                    at,
                ),
            );
        }
        next.external.cursor = Some(fact.cursor.as_str().to_owned());
        self.commit_external(&mut slot, next)?;
        Ok(ApplyOutcome::Applied)
    }

    fn resync_people(
        &self,
        expected: Option<&FeedCursor>,
        snapshot: &DirectorySnapshot,
        epoch: u64,
    ) -> Result<ApplyOutcome, LocalStoreError> {
        let mut slot = self.slot()?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        if deposed(epoch, current.external.fence) {
            return Ok(ApplyOutcome::Deposed);
        }
        if current.external.cursor.as_deref() != expected.map(FeedCursor::as_str) {
            return Ok(ApplyOutcome::Stale);
        }
        let mut next = next_of(current)?;
        fenced(&mut next, epoch);
        let known: Vec<(String, String)> = next
            .external
            .people
            .iter()
            .filter(|person| person.issuer == snapshot.issuer)
            .map(|person| (person.issuer.clone(), person.subject.clone()))
            .collect();
        let change = || {
            Change::from_provider(
                &snapshot.issuer,
                ExternalCause::Resync {
                    cursor: snapshot.cursor.as_ref().map(|c| c.as_str().to_owned()),
                },
                snapshot.taken_at,
            )
        };
        let listed: std::collections::HashMap<&str, ExternalRole> = snapshot
            .members
            .iter()
            .map(|(subject, role)| (subject.as_str(), *role))
            .collect();
        for (issuer, subject) in known {
            if !listed.contains_key(subject.as_str()) {
                set_standing(&mut next, &issuer, &subject, Standing::Removed, change());
            }
        }
        for (subject, role) in &snapshot.members {
            set_standing(
                &mut next,
                &snapshot.issuer,
                subject,
                Standing::role(*role),
                change(),
            );
        }
        next.external.cursor = snapshot.cursor.as_ref().map(|c| c.as_str().to_owned());
        next.external.resynced_at = Some(snapshot.taken_at);
        self.commit_external(&mut slot, next)?;
        Ok(ApplyOutcome::Applied)
    }
}

impl ExternalMembers for LocalCredentialStore {
    fn admit<'a>(
        &'a self,
        identity: &'a ExternalIdentity,
        audience: &'a AudienceId,
        admission: &'a Admission,
    ) -> PortFuture<'a, CredentialId> {
        Box::pin(async move { self.admit_external(identity, audience, admission) })
    }

    fn feed_state(&self) -> PortFuture<'_, FeedState> {
        Box::pin(async move {
            let slot = self.registry().map_err(access)?;
            let current = slot.as_ref().ok_or(AccessError::Unavailable)?;
            Ok(FeedState {
                cursor: current
                    .external
                    .cursor
                    .clone()
                    .map(FeedCursor::new)
                    .transpose()?,
                resynced_at: current.external.resynced_at,
            })
        })
    }

    fn apply<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        fact: &'a DirectoryFact,
        organization: &'a str,
        epoch: u64,
        at: u64,
    ) -> PortFuture<'a, ApplyOutcome> {
        Box::pin(async move {
            self.apply_fact(expected, fact, organization, epoch, at)
                .map_err(access)
        })
    }

    fn resync<'a>(
        &'a self,
        expected: Option<&'a FeedCursor>,
        snapshot: &'a DirectorySnapshot,
        epoch: u64,
    ) -> PortFuture<'a, ApplyOutcome> {
        Box::pin(async move {
            self.resync_people(expected, snapshot, epoch)
                .map_err(access)
        })
    }
}

#[cfg(test)]
#[path = "external_tests.rs"]
mod tests;
