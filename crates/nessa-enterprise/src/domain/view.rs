use super::caller_proof::DIGEST_BYTES;
use super::invite_token::{AuthorityTlsRoots, InviteRef};
use super::publication::{OrgKeys, ShareSubject};
use super::record::{EnterpriseRecord, InviteStatus, PersonRecord, Recovery};
use super::values::{
    Binding, Directory, EnterpriseId, EnterpriseName, IdentitySource, Milliseconds, OrgName,
    OrgPolicy, OrgState, PersonId, ProviderRole, Revision, Standing, VerifiedEmail,
};
use nessa_auth::{domain::GroupId, domain::GroupName, domain::OrganizationId, domain::PersonName};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};

pub use nessa_enterprise_core::{Dropped, DEFAULT_MAX_AGE_MS, MAX_KEPT_ROTATIONS, SIGNATURE_BYTES};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewPerson {
    pub(crate) id: PersonId,
    pub(crate) bindings: BTreeSet<Binding>,
    pub(crate) email: Option<VerifiedEmail>,
    pub(crate) display_name: PersonName,
    pub(crate) standing: Standing,
    pub(crate) awaits_listing: bool,
    pub(crate) provider_role: Option<ProviderRole>,
    pub(crate) changed_at: Revision,
}

impl ViewPerson {
    pub fn from_record(record: &PersonRecord) -> Self {
        Self {
            id: record.id.clone(),
            bindings: record.bindings.clone(),
            email: record.email().cloned(),
            display_name: record.display_name().clone(),
            standing: record.standing(),
            awaits_listing: record.awaits_listing(),
            provider_role: record.provider_role(),
            changed_at: record.changed_at,
        }
    }

    pub fn from_parts(
        id: PersonId,
        bindings: BTreeSet<Binding>,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
        standing: Standing,
        provider_role: Option<ProviderRole>,
        changed_at: Revision,
    ) -> Self {
        Self {
            id,
            bindings,
            email,
            display_name,
            standing,
            awaits_listing: false,
            provider_role,
            changed_at,
        }
    }

    pub fn id(&self) -> &PersonId {
        &self.id
    }

    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.bindings.iter()
    }

    pub fn email(&self) -> Option<&VerifiedEmail> {
        self.email.as_ref()
    }

    pub fn display_name(&self) -> &PersonName {
        &self.display_name
    }

    pub(crate) fn awaiting_listing(mut self) -> Self {
        self.standing = Standing::Suspended;
        self.awaits_listing = true;
        self
    }

    pub fn standing(&self) -> Standing {
        self.standing
    }

    pub fn awaits_listing(&self) -> bool {
        self.awaits_listing
    }

    pub fn provider_role(&self) -> Option<ProviderRole> {
        self.provider_role
    }

    pub fn changed_at(&self) -> Revision {
        self.changed_at
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewInvite {
    pub invite: InviteRef,
    pub organization_name: OrgName,
    pub issued_by: Option<PersonId>,
    pub expires_at_ms: Milliseconds,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrgEntry {
    pub organization: OrganizationId,
    pub name: OrgName,
    pub keys: OrgKeys,
    pub origin: Option<HttpOrigin>,
    pub state: OrgState,
    pub effective_policy: OrgPolicy,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Membership {
    pub person: PersonId,
    pub organization: OrganizationId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamEntry {
    pub organization: OrganizationId,
    pub group: GroupId,
    pub name: GroupName,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamMembers {
    pub organization: OrganizationId,
    pub group: GroupId,
    pub members: BTreeSet<PersonId>,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ViewOffer {
    pub resource_org: OrganizationId,
    pub subject: ShareSubject,
    pub offer_revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewParts {
    pub enterprise: EnterpriseId,
    pub name: EnterpriseName,
    pub of_one: bool,
    pub organization: OrganizationId,
    pub revision: Revision,
    pub issued_at_ms: u64,
    pub max_age_ms: u64,
    pub identity: IdentitySource,
    pub directory_caught_up: bool,
    pub policy: OrgPolicy,
    pub orgs: Vec<OrgEntry>,
    pub people: Vec<ViewPerson>,
    pub memberships: BTreeSet<Membership>,
    pub carried: BTreeSet<PersonId>,
    pub admins: BTreeSet<PersonId>,
    pub teams: Vec<TeamEntry>,
    pub team_members: Vec<TeamMembers>,
    pub offers: BTreeSet<ViewOffer>,
    pub recovery: Option<Recovery>,
    pub authority_tls_roots: AuthorityTlsRoots,
    pub invites: Vec<ViewInvite>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnterpriseView {
    parts: ViewParts,
}

impl EnterpriseView {
    pub fn new(parts: ViewParts) -> Self {
        Self { parts }
    }

    pub fn into_parts(self) -> ViewParts {
        self.parts
    }

    pub fn enterprise(&self) -> &EnterpriseId {
        &self.parts.enterprise
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.parts.organization
    }

    pub fn name(&self) -> &EnterpriseName {
        &self.parts.name
    }

    pub fn of_one(&self) -> bool {
        self.parts.of_one
    }

    pub fn revision(&self) -> Revision {
        self.parts.revision
    }

    pub fn issued_at_ms(&self) -> u64 {
        self.parts.issued_at_ms
    }

    pub fn max_age_ms(&self) -> u64 {
        self.parts.max_age_ms
    }

    pub fn identity(&self) -> &IdentitySource {
        &self.parts.identity
    }

    pub fn directory_caught_up(&self) -> bool {
        self.parts.directory_caught_up
    }

    pub fn policy(&self) -> OrgPolicy {
        self.parts.policy
    }

    pub fn orgs(&self) -> &[OrgEntry] {
        &self.parts.orgs
    }

    pub fn people(&self) -> &[ViewPerson] {
        &self.parts.people
    }

    pub fn memberships(&self) -> &BTreeSet<Membership> {
        &self.parts.memberships
    }

    pub fn carried(&self) -> &BTreeSet<PersonId> {
        &self.parts.carried
    }

    pub fn is_carried(&self, person: &PersonId) -> bool {
        self.parts.carried.contains(person)
    }

    pub fn admins(&self) -> &BTreeSet<PersonId> {
        &self.parts.admins
    }

    pub fn is_admin(&self, person: &PersonId) -> bool {
        self.parts.admins.contains(person)
    }

    pub fn teams(&self) -> &[TeamEntry] {
        &self.parts.teams
    }

    pub fn team_members(&self) -> &[TeamMembers] {
        &self.parts.team_members
    }

    pub fn offers(&self) -> &BTreeSet<ViewOffer> {
        &self.parts.offers
    }

    pub fn recovery(&self) -> Option<&Recovery> {
        self.parts.recovery.as_ref()
    }

    pub fn authority_tls_roots(&self) -> &AuthorityTlsRoots {
        &self.parts.authority_tls_roots
    }

    pub fn invites(&self) -> &[ViewInvite] {
        &self.parts.invites
    }

    pub fn with_authority_tls_roots(self, authority_tls_roots: AuthorityTlsRoots) -> Self {
        Self {
            parts: ViewParts {
                authority_tls_roots,
                ..self.parts
            },
        }
    }

    pub fn org(&self, organization: &OrganizationId) -> Option<&OrgEntry> {
        self.parts
            .orgs
            .iter()
            .find(|entry| entry.organization == *organization)
    }

    pub fn is_joined(&self, organization: &OrganizationId) -> bool {
        self.org(organization)
            .is_some_and(|entry| entry.state == OrgState::Joined)
    }

    pub fn names(&self, organization: &OrganizationId) -> bool {
        self.org(organization).is_some_and(|entry| {
            names_to(
                &self.parts.organization,
                organization,
                entry.state,
                entry.effective_policy,
            )
        })
    }

    pub fn person(&self, person: &PersonId) -> Option<&ViewPerson> {
        self.parts.people.iter().find(|record| record.id == *person)
    }

    pub fn is_member(&self, person: &PersonId, organization: &OrganizationId) -> bool {
        self.parts.memberships.contains(&Membership {
            person: person.clone(),
            organization: organization.clone(),
        })
    }
}

fn needed_people(record: &EnterpriseRecord, organization: &OrganizationId) -> BTreeSet<PersonId> {
    let Some(publication) = record.publication(organization) else {
        return BTreeSet::new();
    };
    let mut people = BTreeSet::new();
    for need in &publication.needs {
        match need {
            ShareSubject::Person(person) => {
                people.insert(person.clone());
            }
            ShareSubject::Team {
                organization: team_org,
                group,
            } => {
                if let Some(members) = record
                    .publication(team_org)
                    .filter(|_| record.is_joined(team_org))
                    .and_then(|team_publication| team_publication.team_members.get(group))
                {
                    people.extend(members.iter().cloned());
                }
            }
        }
    }
    people
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeldMark {
    pub enterprise: EnterpriseId,
    pub revision: Revision,
    pub issued_at_ms: u64,
}

pub fn not_modified(
    after: Option<&HeldMark>,
    current: &EnterpriseRecord,
    now_ms: u64,
    max_age_ms: u64,
) -> bool {
    after.is_some_and(|held| {
        nessa_enterprise_core::is_not_modified(
            &held.enterprise,
            held.revision.into_core(),
            held.issued_at_ms,
            &current.id,
            current.revision.into_core(),
            now_ms,
            max_age_ms,
        )
    })
}

pub fn names_to(
    viewer: &OrganizationId,
    organization: &OrganizationId,
    state: OrgState,
    policy: OrgPolicy,
) -> bool {
    organization == viewer || (state == OrgState::Joined && policy.directory == Directory::Listed)
}

pub fn view_for(
    record: &EnterpriseRecord,
    organization: &OrganizationId,
    issued_at_ms: u64,
    max_age_ms: u64,
) -> Option<EnterpriseView> {
    if !record.holds(organization) {
        return None;
    }
    let joined: Vec<&OrganizationId> = record
        .orgs()
        .filter(|row| row.state == OrgState::Joined)
        .map(|row| &row.organization)
        .collect();
    let needed = needed_people(record, organization);
    let mut memberships = BTreeSet::new();
    for member in record.members_of(organization) {
        memberships.insert(Membership {
            person: member,
            organization: organization.clone(),
        });
    }
    for other in joined
        .iter()
        .copied()
        .filter(|other| *other != organization)
    {
        let open = names_to(
            organization,
            other,
            OrgState::Joined,
            record.policy_of(other),
        );
        for member in record.members_of(other) {
            if open || needed.contains(&member) {
                memberships.insert(Membership {
                    person: member,
                    organization: other.clone(),
                });
            }
        }
    }
    let carried = if record.is_of_one() {
        BTreeSet::new()
    } else {
        record.carry_of(organization)
    };
    let sent: BTreeSet<&PersonId> = memberships
        .iter()
        .map(|membership| &membership.person)
        .chain(carried.iter())
        .collect();
    let people = record
        .people()
        .filter(|person| record.is_of_one() || sent.contains(&person.id))
        .map(ViewPerson::from_record)
        .collect();
    let mut teams = Vec::new();
    for row in record.orgs().filter(|row| {
        names_to(
            organization,
            &row.organization,
            row.state,
            record.policy_of(&row.organization),
        )
    }) {
        if let Some(publication) = record.publication(&row.organization) {
            for (group, name) in &publication.teams {
                teams.push(TeamEntry {
                    organization: row.organization.clone(),
                    group: group.clone(),
                    name: name.clone(),
                });
            }
        }
    }
    let mut team_members = Vec::new();
    if let Some(publication) = record.publication(organization) {
        for need in &publication.needs {
            let ShareSubject::Team {
                organization: team_org,
                group,
            } = need
            else {
                continue;
            };
            if !joined.contains(&team_org) {
                continue;
            }
            if let Some(members) = record
                .publication(team_org)
                .and_then(|team_publication| team_publication.team_members.get(group))
            {
                team_members.push(TeamMembers {
                    organization: team_org.clone(),
                    group: group.clone(),
                    members: members.clone(),
                });
            }
        }
    }
    let own_members = record.members_of(organization);
    let offers = record
        .offers()
        .filter(|(_, subject, _)| match subject {
            ShareSubject::Person(person) => own_members.contains(person),
            ShareSubject::Team {
                organization: team_org,
                ..
            } => team_org == organization,
        })
        .map(|(resource_org, subject, offer_revision)| ViewOffer {
            resource_org: resource_org.clone(),
            subject: subject.clone(),
            offer_revision,
        })
        .collect();
    let orgs = record
        .orgs()
        .filter(|row| row.state != OrgState::Left)
        .map(|row| OrgEntry {
            organization: row.organization.clone(),
            name: row.name.clone(),
            keys: row.keys.clone(),
            origin: row.origin.clone(),
            state: row.state,
            effective_policy: record.policy_of(&row.organization),
        })
        .collect();
    let mut invites: Vec<ViewInvite> = record
        .invites
        .values()
        .filter(|invite| invite.status(issued_at_ms) == InviteStatus::Open)
        .filter_map(|invite| {
            Milliseconds::new(invite.expires_at_ms)
                .ok()
                .map(|expires_at_ms| ViewInvite {
                    invite: InviteRef::of(&invite.id),
                    organization_name: invite.organization_name.clone(),
                    issued_by: invite.issued_by.clone(),
                    expires_at_ms,
                })
        })
        .collect();
    invites.sort_by(|left, right| left.invite.cmp(&right.invite));
    Some(EnterpriseView::new(ViewParts {
        enterprise: record.id.clone(),
        name: record.name.clone(),
        of_one: record.is_of_one(),
        organization: organization.clone(),
        revision: record.revision,
        issued_at_ms,
        max_age_ms,
        identity: record.identity.clone(),
        directory_caught_up: record.directory_caught_up(),
        policy: record.policy,
        orgs,
        people,
        memberships,
        carried,
        admins: record.admins(),
        teams,
        team_members,
        offers,
        recovery: record.recovery(organization).cloned(),
        authority_tls_roots: AuthorityTlsRoots::single([0u8; DIGEST_BYTES]),
        invites,
    }))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedKeys {
    enterprise: EnterpriseId,
    organization: OrganizationId,
    keys: BTreeMap<[u8; DeviceKey::LENGTH], DeviceKey>,
    dropped: BTreeMap<[u8; DeviceKey::LENGTH], DeviceKey>,
}

pub type AuthorityRotation = nessa_enterprise_core::AuthorityRotationCore<DeviceKey>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignedRotation {
    pub rotation: AuthorityRotation,
    pub signature: [u8; SIGNATURE_BYTES],
}

impl PinnedKeys {
    pub fn new(
        enterprise: EnterpriseId,
        organization: OrganizationId,
        keys: impl IntoIterator<Item = DeviceKey>,
    ) -> Self {
        Self::restored(enterprise, organization, keys, [])
    }

    pub fn restored(
        enterprise: EnterpriseId,
        organization: OrganizationId,
        keys: impl IntoIterator<Item = DeviceKey>,
        dropped: impl IntoIterator<Item = DeviceKey>,
    ) -> Self {
        let dropped: BTreeMap<_, _> = dropped.into_iter().map(|key| (*key.bytes(), key)).collect();
        Self {
            enterprise,
            organization,
            keys: keys
                .into_iter()
                .filter(|key| !dropped.contains_key(key.bytes()))
                .map(|key| (*key.bytes(), key))
                .collect(),
            dropped,
        }
    }

    pub fn contains(&self, key: &DeviceKey) -> bool {
        self.keys.contains_key(key.bytes())
    }

    pub fn dropped(&self) -> impl Iterator<Item = &DeviceKey> {
        self.dropped.values()
    }

    fn known(&self, key: &DeviceKey) -> bool {
        self.contains(key) || self.dropped.contains_key(key.bytes())
    }

    pub fn keys(&self) -> impl Iterator<Item = &DeviceKey> {
        self.keys.values()
    }

    pub const fn enterprise(&self) -> &EnterpriseId {
        &self.enterprise
    }

    pub const fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn reaches(&self, current: &DeviceKey, rotations: &[AuthorityRotation]) -> bool {
        let mut pinned = self.clone();
        loop {
            if pinned.contains(current) {
                return true;
            }
            let Some(next) = rotations
                .iter()
                .find_map(|rotation| pinned.rotated(rotation))
            else {
                return false;
            };
            pinned = next;
        }
    }

    pub(crate) fn rotated(&self, rotation: &AuthorityRotation) -> Option<Self> {
        nessa_enterprise_core::can_rotate(
            rotation,
            |key| self.contains(key),
            |key| self.dropped.contains_key(key.bytes()),
        )
        .then(|| {
            Self::restored(
                self.enterprise.clone(),
                self.organization.clone(),
                [rotation.to],
                self.dropped.values().chain(self.keys.values()).copied(),
            )
        })
    }

    pub(crate) fn behind(&self, chain: &CheckedChain<'_>) -> bool {
        nessa_enterprise_core::is_behind_rotations(chain, |key| self.known(key))
    }
}

pub(crate) type CheckedChain<'a> = nessa_enterprise_core::CheckedChainCore<'a, DeviceKey>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ViewApplied {
    Applied(Box<EnterpriseView>),
    Dropped(Dropped),
}

pub(crate) fn apply_view(
    held: Option<&EnterpriseView>,
    incoming: &EnterpriseView,
    signed_by: &DeviceKey,
    pinned: &PinnedKeys,
) -> ViewApplied {
    let held_revision = held.map(|view| nessa_enterprise_core::HeldRevision {
        revision: view.revision().into_core(),
        issued_at_ms: view.issued_at_ms(),
    });
    let stamp = nessa_enterprise_core::ViewStamp {
        enterprise: incoming.enterprise(),
        organization: incoming.organization(),
        revision: incoming.revision().into_core(),
        issued_at_ms: incoming.issued_at_ms(),
    };
    match nessa_enterprise_core::check_view_acceptance(
        held_revision,
        &stamp,
        pinned.contains(signed_by),
        &&pinned.enterprise,
        &&pinned.organization,
    ) {
        Ok(()) => ViewApplied::Applied(Box::new(incoming.clone())),
        Err(dropped) => ViewApplied::Dropped(dropped),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_tests.rs"]
mod tests;

pub fn fresh(held: &EnterpriseView, now_ms: u64) -> bool {
    nessa_enterprise_core::is_fresh(held.issued_at_ms(), held.max_age_ms(), now_ms)
}
