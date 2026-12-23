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
    SnapshotKind,
};
use crate::application::identity_verifier::{
    Admission, Admitted, ExternalIdentity, ExternalMembers, ExternalProfile, ExternalRole,
    MembershipSource,
};
use crate::domain::{NormalizedEmail, PersonName};
use nessa_types::permissions::work_and;
use sha2::{Digest, Sha256};

/// Clock difference allowed between this gateway and the provider when a
/// token's `iat` is compared with the last resync time.
const RESYNC_SKEW_SECONDS: u64 = 60;
/// How many standing changes the registry keeps, newest last.
pub const KEPT_EXTERNAL_TRANSITIONS: usize = 4096;
/// The grants every hosted person's credential holds beside those of a
/// person's own work. Whether admin powers apply is the membership role's,
/// which the provider decides.
const EXTERNAL_ACTIONS: [&str; 3] = ["server.read", "conversation.read", "credential.manage"];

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum InvitedRole {
    Admin,
    Member,
}

impl InvitedRole {
    fn of(role: ExternalRole) -> Self {
        match role {
            ExternalRole::Admin => Self::Admin,
            ExternalRole::Member => Self::Member,
        }
    }
    fn role(self) -> ExternalRole {
        match self {
            Self::Admin => ExternalRole::Admin,
            Self::Member => ExternalRole::Member,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Invite {
    id: String,
    email: String,
    role: InvitedRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_name: Option<String>,
    invited_by: ExternalInitiator,
    at: u64,
    expires_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum InviteChange {
    Issued,
    Replaced { by: String },
    Withdrawn,
    Lapsed,
    Used { issuer: String, subject: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct InviteTransition {
    sequence: u64,
    revision: u64,
    invite_id: String,
    email: String,
    role: InvitedRole,
    change: InviteChange,
    initiator: ExternalInitiator,
    at: u64,
}

pub const KEPT_PROVIDER_REQUESTS: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum AskedOfProvider {
    Invite { email: String, role: InvitedRole },
    Withdraw { subject: String },
    Remove { subject: String },
    Restore { subject: String, role: InvitedRole },
    SetRole { subject: String, role: InvitedRole },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ProviderRequestRecord {
    sequence: u64,
    revision: u64,
    issuer: String,
    asked: AskedOfProvider,
    initiator: ExternalInitiator,
    at: u64,
}

/// Why a hosted person's standing changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum ExternalCause {
    /// Their first sign-in created the membership with the token's role.
    SignIn,
    /// No directory feed: a newer token carried another role.
    Token {
        issued_at: u64,
    },
    /// A directory fact, at this feed position.
    Directory {
        cursor: String,
    },
    /// The cursor was lost and the member list was read again.
    Resync {
        cursor: Option<String>,
    },
    Listing {
        cursor: Option<String>,
    },
    Invite {
        email: String,
    },
    AdminAction,
}

/// Who a change came from: the person signing in, or the provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum ExternalInitiator {
    Principal { id: String },
    Provider { issuer: String },
    Deployment,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    invites: Vec<Invite>,
    #[serde(default)]
    invites_issued: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    invite_transitions: Vec<InviteTransition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    provider_requests: Vec<ProviderRequestRecord>,
}

impl ExternalState {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn note_invite(
        &mut self,
        revision: u64,
        invite: &Invite,
        change: InviteChange,
        initiator: ExternalInitiator,
        at: u64,
    ) {
        let sequence = self
            .invite_transitions
            .last()
            .map_or(1, |last| last.sequence + 1);
        self.invite_transitions.push(InviteTransition {
            sequence,
            revision,
            invite_id: invite.id.clone(),
            email: invite.email.clone(),
            role: invite.role,
            change,
            initiator,
            at,
        });
        let overflow = self
            .invite_transitions
            .len()
            .saturating_sub(KEPT_EXTERNAL_TRANSITIONS);
        self.invite_transitions.drain(..overflow);
    }

    fn issue_invite(&mut self, revision: u64, invite: Invite) {
        let (initiator, at) = (invite.invited_by.clone(), invite.at);
        self.note_invite(revision, &invite, InviteChange::Issued, initiator, at);
        self.invites.push(invite);
    }

    fn end_invites(
        &mut self,
        revision: u64,
        initiator: &ExternalInitiator,
        at: u64,
        ended: impl Fn(&Invite) -> Option<InviteChange>,
    ) -> usize {
        let (gone, kept): (Vec<Invite>, Vec<Invite>) = std::mem::take(&mut self.invites)
            .into_iter()
            .partition(|invite| ended(invite).is_some());
        self.invites = kept;
        for invite in &gone {
            if let Some(change) = ended(invite) {
                self.note_invite(revision, invite, change, initiator.clone(), at);
            }
        }
        gone.len()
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

pub(super) fn external_sign_ins(
    registry: &Registry,
) -> std::collections::BTreeMap<String, crate::application::org_publication::ExternalSignIn> {
    registry
        .external
        .people
        .iter()
        .map(|person| {
            (
                ids(&person.issuer, &person.subject).0,
                crate::application::org_publication::ExternalSignIn {
                    issuer: person.issuer.clone(),
                    subject: person.subject.clone(),
                },
            )
        })
        .collect()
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

struct Index {
    people: HashMap<(String, String), usize>,
    memberships: HashMap<String, usize>,
}

impl Index {
    fn of(registry: &Registry) -> Self {
        Self {
            people: registry
                .external
                .people
                .iter()
                .enumerate()
                .map(|(at, person)| ((person.issuer.clone(), person.subject.clone()), at))
                .collect(),
            memberships: registry
                .memberships
                .iter()
                .enumerate()
                .map(|(at, membership)| (membership.id.clone(), at))
                .collect(),
        }
    }
}

/// The one way a hosted person's standing changes: the row, their Nessa
/// membership and the evidence of the change move together. Setting the
/// standing it already has records nothing.
fn set_standing(
    registry: &mut Registry,
    index: &mut Index,
    issuer: &str,
    subject: &str,
    standing: Standing,
    change: Change,
) {
    let key = (issuer.to_owned(), subject.to_owned());
    let before = match index.people.get(&key) {
        Some(at) => {
            let person = &mut registry.external.people[*at];
            Some(std::mem::replace(&mut person.standing, standing))
        }
        None => {
            index.people.insert(key, registry.external.people.len());
            registry.external.people.push(ExternalPerson {
                issuer: issuer.to_owned(),
                subject: subject.to_owned(),
                standing,
                credential_id: None,
                token_issued_at: None,
                display_name: None,
            });
            None
        }
    };
    let (_, membership_id, _) = ids(issuer, subject);
    if let Some(at) = index.memberships.get(&membership_id) {
        let membership = &mut registry.memberships[*at];
        if standing == Standing::Removed {
            membership.state = MembershipStateDto::Disabled;
        } else {
            membership.state = MembershipStateDto::Active;
            membership.role = membership_role(standing);
        }
    }
    if before == Some(standing) {
        return;
    }
    push_transition(registry, issuer, subject, before, standing, change);
}

fn push_transition(
    registry: &mut Registry,
    issuer: &str,
    subject: &str,
    before: Option<Standing>,
    after: Standing,
    change: Change,
) {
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
        after,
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

fn valid_name(name: Option<&str>) -> Option<PersonName> {
    PersonName::new(name?.trim()).ok()
}

fn note_listed_name(
    registry: &mut Registry,
    index: &Index,
    issuer: &str,
    subject: &str,
    profile: &ExternalProfile,
) {
    let Some(name) = valid_name(profile.display_name.as_deref()) else {
        return;
    };
    if let Some(at) = index.people.get(&(issuer.to_owned(), subject.to_owned())) {
        registry.external.people[*at].display_name = Some(name.as_str().to_owned());
    }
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
fn token_moves(
    source: MembershipSource,
    person: &ExternalPerson,
    identity: &ExternalIdentity,
) -> bool {
    source == MembershipSource::Token
        && person
            .token_issued_at
            .is_none_or(|seen| identity.issued_at > seen)
}

fn take_token_role(
    registry: &mut Registry,
    index: &mut Index,
    identity: &ExternalIdentity,
    at: u64,
) {
    set_standing(
        registry,
        index,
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
    if let Some(owner_membership_id) = &registry.owner_membership_id {
        return registry
            .memberships
            .iter()
            .find(|membership| membership.id == *owner_membership_id)
            .map(|membership| membership.organization_id.clone())
            .ok_or(LocalStoreError::Corrupt);
    }
    match registry.organizations.as_slice() {
        [organization] => Ok(organization.id.clone()),
        _ => Err(LocalStoreError::Corrupt),
    }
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

fn waiting_invite(
    external: &ExternalState,
    identity: &ExternalIdentity,
    at: u64,
) -> Option<Invite> {
    let email = NormalizedEmail::parse(identity.profile.email.as_deref()?).ok()?;
    external
        .invites
        .iter()
        .find(|invite| invite.email == email.as_str() && at < invite.expires_at)
        .cloned()
}

enum Entry {
    Row(Standing),
    Token,
    Invited(Invite),
}

impl Entry {
    fn standing(&self, identity: &ExternalIdentity) -> Standing {
        match self {
            Self::Row(standing) => *standing,
            Self::Token => Standing::role(identity.role),
            Self::Invited(invite) => Standing::role(invite.role.role()),
        }
    }
}

fn entry(
    external: &ExternalState,
    identity: &ExternalIdentity,
    admission: &Admission,
) -> Result<Option<Entry>, AccessError> {
    let held = external
        .person(&identity.issuer, &identity.subject)
        .map(|person| person.standing);
    match (admission.source, held) {
        (_, Some(standing)) if standing != Standing::Removed => Ok(Some(Entry::Row(standing))),
        (MembershipSource::Roster, _) => waiting_invite(external, identity, admission.at)
            .map(|invite| Some(Entry::Invited(invite)))
            .ok_or(AccessError::InactiveMembership),
        (_, Some(_)) => Err(AccessError::InactiveMembership),
        (MembershipSource::Listing, None) => Ok(None),
        (MembershipSource::Feed | MembershipSource::Token, None) => {
            if external
                .resynced_at
                .is_some_and(|at| identity.issued_at < at.saturating_add(RESYNC_SKEW_SECONDS))
            {
                return Err(AccessError::Unavailable);
            }
            Ok(Some(Entry::Token))
        }
    }
}

fn first_name(
    entry: &Entry,
    identity: &ExternalIdentity,
    person: Option<&ExternalPerson>,
) -> Option<PersonName> {
    let invited = match entry {
        Entry::Invited(invite) => valid_name(invite.display_name.as_deref()),
        Entry::Row(_) | Entry::Token => None,
    };
    invited
        .or_else(|| valid_name(identity.profile.display_name.as_deref()))
        .or_else(|| valid_name(person.and_then(|person| person.display_name.as_deref())))
}

fn enterprise_standing_active(
    standings: Option<&dyn crate::application::ports::PersonStandings>,
    principal_id: &str,
) -> bool {
    let Some(standings) = standings else {
        return true;
    };
    let Ok(principal) = PrincipalId::new(principal_id) else {
        return false;
    };
    matches!(
        standings.standing(&principal).0,
        crate::application::ports::PersonStanding::Active
    )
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

    fn create_external_with_ids(
        &self,
        next: &mut Registry,
        identity: &ExternalIdentity,
        (principal_id, membership_id, credential_id): (String, String, String),
        role: MembershipRoleDto,
        name: Option<&PersonName>,
    ) -> Result<(), AccessError> {
        let organization_id = organization_of(next).map_err(access)?;
        let metadata = CredentialMetadataDto {
            id: credential_id,
            principal_id: principal_id.clone(),
            organization_id: organization_id.clone(),
            audience_id: next.gateway_id.clone(),
            issued_at: identity.issued_at,
            expires_at: None,
            revoked_at: None,
            grants: work_and(&EXTERNAL_ACTIONS)
                .into_iter()
                .map(|action| CredentialGrantDto {
                    action: action.to_owned(),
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
            display_name: name.map(|name| name.as_str().to_owned()),
        };
        let membership = MembershipInputDto {
            id: membership_id,
            principal_id: principal_id.clone(),
            organization_id,
            role,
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
            next,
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
        Ok(())
    }

    fn create_external(
        &self,
        next: &mut Registry,
        identity: &ExternalIdentity,
        standing: Standing,
        name: Option<&PersonName>,
    ) -> Result<(), AccessError> {
        let (principal_id, membership_id, credential_id) = ids(&identity.issuer, &identity.subject);
        self.create_external_with_ids(
            next,
            identity,
            (principal_id, membership_id, credential_id),
            membership_role(standing),
            name,
        )
    }

    fn admit_enterprise_person(
        &self,
        identity: &ExternalIdentity,
        audience: &AudienceId,
        admission: &Admission,
        enterprise_person: &crate::application::identity_verifier::EnterprisePerson,
    ) -> Result<Admitted, AccessError> {
        let mut slot = self.slot().map_err(access)?;
        let current = slot.as_ref().ok_or(AccessError::Unavailable)?;
        if current.gateway_id != audience.as_str() {
            return Err(AccessError::InvalidCredential);
        }
        let principal_id = enterprise_person.person_id.as_str().to_owned();
        let membership_id = format!("mem_{principal_id}");
        let credential_id = format!("cred_{principal_id}");
        let admitted = Admitted::Credential(
            CredentialId::new(credential_id.clone()).map_err(|_| AccessError::Unavailable)?,
        );
        let existing_member = current
            .memberships
            .iter()
            .find(|member| member.principal_id == principal_id);
        let existing_cred = current
            .credentials
            .iter()
            .any(|cred| cred.metadata.id == credential_id);
        let role_of = |role: ExternalRole| match role {
            ExternalRole::Admin => MembershipRoleDto::Admin,
            ExternalRole::Member => MembershipRoleDto::Member,
        };
        let mut used_invite = None;
        let mut reactivated = false;
        let desired_role = if let Some(member) = existing_member {
            if member.state != MembershipStateDto::Active {
                if admission.source == MembershipSource::Roster {
                    if let Some(invite) = waiting_invite(&current.external, identity, admission.at)
                    {
                        let role = match invite.role {
                            InvitedRole::Admin => MembershipRoleDto::Admin,
                            InvitedRole::Member => MembershipRoleDto::Member,
                        };
                        used_invite = Some(invite.clone());
                        reactivated = true;
                        role
                    } else {
                        return Err(AccessError::InactiveMembership);
                    }
                } else {
                    return Err(AccessError::InactiveMembership);
                }
            } else {
                match admission.source {
                    MembershipSource::Token => {
                        let prev_iat = current
                            .external
                            .person(&identity.issuer, &identity.subject)
                            .and_then(|person| person.token_issued_at);
                        if prev_iat.is_none_or(|iat| identity.issued_at > iat) {
                            role_of(identity.role)
                        } else {
                            member.role.clone()
                        }
                    }
                    MembershipSource::Feed | MembershipSource::Listing
                        if enterprise_person.of_one =>
                    {
                        let next_role = enterprise_person
                            .provider_role
                            .map(role_of)
                            .unwrap_or_else(|| member.role.clone());
                        if member.role == MembershipRoleDto::Admin
                            && next_role != MembershipRoleDto::Admin
                        {
                            let standings = self.current_standings();
                            let other_admin = current.memberships.iter().any(|other| {
                                other.principal_id != principal_id
                                    && other.state == MembershipStateDto::Active
                                    && other.role == MembershipRoleDto::Admin
                                    && enterprise_standing_active(
                                        standings.as_deref(),
                                        &other.principal_id,
                                    )
                            });
                            if other_admin {
                                next_role
                            } else {
                                MembershipRoleDto::Admin
                            }
                        } else {
                            next_role
                        }
                    }
                    MembershipSource::Feed
                    | MembershipSource::Listing
                    | MembershipSource::Roster => member.role.clone(),
                }
            }
        } else {
            match admission.source {
                MembershipSource::Roster => {
                    let Some(invite) = waiting_invite(&current.external, identity, admission.at)
                    else {
                        return Ok(Admitted::Unlisted);
                    };
                    let role = match invite.role {
                        InvitedRole::Admin => MembershipRoleDto::Admin,
                        InvitedRole::Member => MembershipRoleDto::Member,
                    };
                    used_invite = Some(invite.clone());
                    role
                }
                MembershipSource::Token => role_of(identity.role),
                MembershipSource::Feed | MembershipSource::Listing => {
                    if enterprise_person.of_one {
                        enterprise_person
                            .provider_role
                            .map(role_of)
                            .unwrap_or(MembershipRoleDto::Member)
                    } else {
                        MembershipRoleDto::Member
                    }
                }
            }
        };
        let role_changed = existing_member.is_some_and(|member| member.role != desired_role);
        let token_iat_newer = admission.source == MembershipSource::Token
            && current
                .external
                .person(&identity.issuer, &identity.subject)
                .and_then(|person| person.token_issued_at)
                .is_none_or(|iat| identity.issued_at > iat);
        if existing_member.is_some()
            && existing_cred
            && !role_changed
            && !token_iat_newer
            && !reactivated
        {
            return Ok(admitted);
        }
        let mut next = next_of(current).map_err(access)?;
        if !fenced(&mut next, admission.epoch) {
            return Err(AccessError::Unavailable);
        }
        let invited_name = used_invite
            .as_ref()
            .and_then(|invite| valid_name(invite.display_name.as_deref()));
        let effective_name = invited_name
            .as_ref()
            .unwrap_or(&enterprise_person.display_name);
        if existing_member.is_none() || !existing_cred {
            self.create_external_with_ids(
                &mut next,
                identity,
                (principal_id.clone(), membership_id, credential_id.clone()),
                desired_role.clone(),
                Some(effective_name),
            )?;
        } else if role_changed || reactivated {
            if let Some(member) = next
                .memberships
                .iter_mut()
                .find(|member| member.principal_id == principal_id)
            {
                member.state = MembershipStateDto::Active;
                member.role = desired_role.clone();
            }
        }
        let standing = match desired_role {
            MembershipRoleDto::Admin => Standing::Admin,
            MembershipRoleDto::Member => Standing::Member,
        };
        let before_standing = if reactivated {
            Some(Standing::Removed)
        } else {
            existing_member.map(|member| match member.role {
                MembershipRoleDto::Admin => Standing::Admin,
                MembershipRoleDto::Member => Standing::Member,
            })
        };
        if let Some(existing_person) = person_mut(&mut next, &identity.issuer, &identity.subject) {
            existing_person.standing = standing;
            existing_person.credential_id = Some(credential_id);
            if admission.source == MembershipSource::Token
                && existing_person
                    .token_issued_at
                    .is_none_or(|iat| identity.issued_at > iat)
            {
                existing_person.token_issued_at = Some(identity.issued_at);
            }
        } else {
            next.external.people.push(ExternalPerson {
                issuer: identity.issuer.clone(),
                subject: identity.subject.clone(),
                standing,
                credential_id: Some(credential_id),
                token_issued_at: (admission.source == MembershipSource::Token)
                    .then_some(identity.issued_at),
                display_name: Some(effective_name.as_str().to_owned()),
            });
        }
        if before_standing != Some(standing) {
            let (cause, initiator) = if let Some(used) = &used_invite {
                (
                    ExternalCause::Invite {
                        email: used.email.clone(),
                    },
                    used.invited_by.clone(),
                )
            } else {
                let cause = if before_standing.is_none() {
                    ExternalCause::SignIn
                } else if admission.source == MembershipSource::Token {
                    ExternalCause::Token {
                        issued_at: identity.issued_at,
                    }
                } else {
                    ExternalCause::Listing { cursor: None }
                };
                (
                    cause,
                    ExternalInitiator::Principal {
                        id: principal_id.clone(),
                    },
                )
            };
            push_transition(
                &mut next,
                &identity.issuer,
                &identity.subject,
                before_standing,
                standing,
                Change {
                    cause,
                    initiator,
                    at: admission.at,
                },
            );
        }
        if let Some(used) = used_invite {
            let revision = next.revision;
            next.external.end_invites(
                revision,
                &ExternalInitiator::Principal { id: principal_id },
                admission.at,
                |invite| {
                    (invite.id == used.id).then(|| InviteChange::Used {
                        issuer: identity.issuer.clone(),
                        subject: identity.subject.clone(),
                    })
                },
            );
        }
        self.commit_external(&mut slot, next).map_err(access)?;
        Ok(admitted)
    }

    pub fn reconcile_provider_roles(
        &self,
        issuer: &str,
        roles: &[(PrincipalId, ExternalRole)],
        epoch: u64,
        at: u64,
    ) -> Result<usize, AccessError> {
        let mut slot = self.slot().map_err(access)?;
        let current = slot.as_ref().ok_or(AccessError::Unavailable)?;
        let mut pending: Vec<(String, MembershipRoleDto, Standing, Standing)> = Vec::new();
        for (person_id, role) in roles {
            let desired = match role {
                ExternalRole::Admin => MembershipRoleDto::Admin,
                ExternalRole::Member => MembershipRoleDto::Member,
            };
            let Some(member) = current
                .memberships
                .iter()
                .find(|member| member.principal_id == person_id.as_str())
            else {
                continue;
            };
            if member.state != MembershipStateDto::Active || member.role == desired {
                continue;
            }
            let before = match member.role {
                MembershipRoleDto::Admin => Standing::Admin,
                MembershipRoleDto::Member => Standing::Member,
            };
            let after = match desired {
                MembershipRoleDto::Admin => Standing::Admin,
                MembershipRoleDto::Member => Standing::Member,
            };
            pending.push((person_id.as_str().to_owned(), desired, before, after));
        }
        if pending.is_empty() {
            return Ok(0);
        }
        pending.sort_by_key(|(_, desired, _, _)| *desired != MembershipRoleDto::Admin);
        let mut next = next_of(current).map_err(access)?;
        if !fenced(&mut next, epoch) {
            return Err(AccessError::Unavailable);
        }
        let standings = self.current_standings();
        let mut applied = 0usize;
        for (principal_id, desired, before, after) in pending {
            if desired == MembershipRoleDto::Member
                && next
                    .memberships
                    .iter()
                    .filter(|member| {
                        member.state == MembershipStateDto::Active
                            && member.role == MembershipRoleDto::Admin
                            && member.principal_id != principal_id
                            && enterprise_standing_active(
                                standings.as_deref(),
                                &member.principal_id,
                            )
                    })
                    .count()
                    == 0
            {
                continue;
            }
            if let Some(member) = next
                .memberships
                .iter_mut()
                .find(|member| member.principal_id == principal_id)
            {
                member.role = desired;
            }
            let subject = next
                .credentials
                .iter()
                .find(|cred| cred.metadata.principal_id == principal_id)
                .and_then(|cred| match &cred.verifier {
                    StoredProof::External(ExternalProof::IdentityToken { subject, .. }) => {
                        Some(subject.clone())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| principal_id.clone());
            if let Some(person) = person_mut(&mut next, issuer, &subject) {
                person.standing = after;
            }
            push_transition(
                &mut next,
                issuer,
                &subject,
                Some(before),
                after,
                Change {
                    cause: ExternalCause::Listing { cursor: None },
                    initiator: ExternalInitiator::Provider {
                        issuer: issuer.to_owned(),
                    },
                    at,
                },
            );
            applied += 1;
        }
        if applied > 0 {
            self.commit_external(&mut slot, next).map_err(access)?;
        }
        Ok(applied)
    }

    fn admit_external(
        &self,
        identity: &ExternalIdentity,
        audience: &AudienceId,
        admission: &Admission,
    ) -> Result<Admitted, AccessError> {
        if let Some(enterprise_person) = &admission.enterprise_person {
            return self.admit_enterprise_person(identity, audience, admission, enterprise_person);
        }
        let mut slot = self.slot().map_err(access)?;
        let current = slot.as_ref().ok_or(AccessError::Unavailable)?;
        if current.gateway_id != audience.as_str() {
            return Err(AccessError::InvalidCredential);
        }
        let Some(entry) = entry(&current.external, identity, admission)? else {
            return Ok(Admitted::Unlisted);
        };
        let (principal_id, _, credential_id) = ids(&identity.issuer, &identity.subject);
        let person = current.external.person(&identity.issuer, &identity.subject);
        let held = person.is_some_and(|person| person.credential_id.is_some());
        let name = first_name(&entry, identity, person);
        let moves = person.is_some_and(|person| token_moves(admission.source, person, identity));
        let unnamed = name.is_some() && people::name_of(current, &principal_id).is_none();
        let admitted = Admitted::Credential(
            CredentialId::new(credential_id.clone()).map_err(|_| AccessError::Unavailable)?,
        );
        if held && matches!(entry, Entry::Row(_)) && !moves && !unnamed {
            return Ok(admitted);
        }
        let mut next = next_of(current).map_err(access)?;
        if !fenced(&mut next, admission.epoch) {
            return Err(AccessError::Unavailable);
        }
        let standing = entry.standing(identity);
        if !held {
            self.create_external(&mut next, identity, standing, name.as_ref())?;
        } else if let Some(name) = &name {
            let organization = organization_of(&next).map_err(access)?;
            people::give_first_name(&mut next, &organization, &principal_id, name, admission.at);
        }
        let mut index = Index::of(&next);
        let change = match &entry {
            Entry::Row(_) | Entry::Token => Change::from_person(
                &identity.issuer,
                &identity.subject,
                ExternalCause::SignIn,
                admission.at,
            ),
            Entry::Invited(invite) => Change {
                cause: ExternalCause::Invite {
                    email: invite.email.clone(),
                },
                initiator: invite.invited_by.clone(),
                at: admission.at,
            },
        };
        set_standing(
            &mut next,
            &mut index,
            &identity.issuer,
            &identity.subject,
            standing,
            change,
        );
        if let Entry::Invited(used) = &entry {
            let revision = next.revision;
            next.external.end_invites(
                revision,
                &ExternalInitiator::Principal {
                    id: principal_id.clone(),
                },
                admission.at,
                |invite| {
                    (invite.id == used.id).then(|| InviteChange::Used {
                        issuer: identity.issuer.clone(),
                        subject: identity.subject.clone(),
                    })
                },
            );
        }
        if held && moves {
            take_token_role(&mut next, &mut index, identity, admission.at);
        }
        if let Some(person) = person_mut(&mut next, &identity.issuer, &identity.subject) {
            person.credential_id = Some(credential_id);
            if !held && admission.source == MembershipSource::Token {
                person.token_issued_at = Some(identity.issued_at);
            }
        }
        self.commit_external(&mut slot, next).map_err(access)?;
        Ok(admitted)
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
            let mut index = Index::of(&next);
            set_standing(
                &mut next,
                &mut index,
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
            note_listed_name(
                &mut next,
                &index,
                &fact.issuer,
                &fact.subject,
                &fact.profile,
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
        let cursor = snapshot.cursor.as_ref().map(|c| c.as_str().to_owned());
        let change = || {
            Change::from_provider(
                &snapshot.issuer,
                match snapshot.kind {
                    SnapshotKind::Resync => ExternalCause::Resync {
                        cursor: cursor.clone(),
                    },
                    SnapshotKind::Listing => ExternalCause::Listing {
                        cursor: cursor.clone(),
                    },
                },
                snapshot.taken_at,
            )
        };
        let listed: HashSet<&str> = snapshot
            .members
            .iter()
            .map(|member| member.subject.as_str())
            .collect();
        let unlisted: Vec<String> = next
            .external
            .people
            .iter()
            .filter(|person| {
                person.issuer == snapshot.issuer && !listed.contains(person.subject.as_str())
            })
            .map(|person| person.subject.clone())
            .collect();
        let mut index = Index::of(&next);
        for subject in unlisted {
            set_standing(
                &mut next,
                &mut index,
                &snapshot.issuer,
                &subject,
                Standing::Removed,
                change(),
            );
        }
        for member in &snapshot.members {
            set_standing(
                &mut next,
                &mut index,
                &snapshot.issuer,
                &member.subject,
                Standing::role(member.role),
                change(),
            );
            note_listed_name(
                &mut next,
                &index,
                &snapshot.issuer,
                &member.subject,
                &member.profile,
            );
        }
        next.external.cursor = cursor.clone();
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
    ) -> PortFuture<'a, Admitted> {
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

#[path = "roster.rs"]
mod roster;

#[cfg(test)]
#[path = "external_tests.rs"]
mod tests;
