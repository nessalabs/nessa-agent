use super::publication::ShareSubject;
use super::values::{EnterpriseId, PersonId, Revision, Sharing, Standing};
use super::view::{fresh, EnterpriseView, OrgEntry, ViewOffer};
use nessa_auth::{
    domain::org_statement::statement_current, domain::org_statement::VisitorSessionProof,
    domain::org_statement::CLOCK_SKEW_MS, domain::org_statement::MAX_SESSION_LIFE_MS,
};
use nessa_auth::{domain::GroupId, domain::OrganizationId};
use nessa_auth_pairing::domain::pairing::DeviceKey;
pub use nessa_enterprise_core::visitor::{
    is_visitor_past_age, visitor_session_deadline_ms, GateFastPath, OfferState, StatementStamp,
    VisitorEndSlot, VisitorGateState,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VisitorClaim {
    pub signer: OrganizationId,
    pub person: PersonId,
    pub window_key: DeviceKey,
    pub toward: OrganizationId,
    pub enterprise: EnterpriseId,
    pub view_revision: Revision,
    pub registry_revision: u64,
    pub groups: Vec<GroupId>,
    pub issued_at_ms: u64,
    pub until_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeldStatement {
    pub registry_revision: u64,
    pub issued_at_ms: u64,
    pub groups: Vec<GroupId>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeldStatements(BTreeMap<(OrganizationId, PersonId), HeldStatement>);

impl VisitorClaim {
    pub fn from_proof(proof: &VisitorSessionProof) -> Result<Self, &'static str> {
        let person = PersonId::new(proof.person().as_str()).map_err(|_| "invalid_person")?;
        let enterprise = EnterpriseId::new(proof.enterprise()).map_err(|_| "invalid_enterprise")?;
        let view_revision = Revision::new(proof.view_revision()).map_err(|_| "invalid_revision")?;
        Ok(Self {
            signer: proof.organization().clone(),
            person,
            window_key: *proof.window_key(),
            toward: proof.toward().clone(),
            enterprise,
            view_revision,
            registry_revision: proof.registry_revision(),
            groups: proof.groups().to_vec(),
            issued_at_ms: proof.issued_at_ms(),
            until_ms: proof.until_ms(),
        })
    }

    pub const fn stamp(&self) -> StatementStamp {
        StatementStamp {
            registry_revision: self.registry_revision,
            issued_at_ms: self.issued_at_ms,
        }
    }
}

impl HeldStatement {
    pub const fn stamp(&self) -> StatementStamp {
        StatementStamp {
            registry_revision: self.registry_revision,
            issued_at_ms: self.issued_at_ms,
        }
    }
}

impl HeldStatements {
    pub fn newest(&self, signer: &OrganizationId, person: &PersonId) -> Option<&HeldStatement> {
        self.0.get(&(signer.clone(), person.clone()))
    }

    pub fn is_older(
        &self,
        signer: &OrganizationId,
        person: &PersonId,
        stamp: StatementStamp,
    ) -> bool {
        self.newest(signer, person)
            .is_some_and(|held| stamp.is_older_than(held.stamp()))
    }

    pub fn keep(&self, claim: &VisitorClaim) -> Self {
        let mut next = self.0.clone();
        let key = (claim.signer.clone(), claim.person.clone());
        let replace = next
            .get(&key)
            .is_none_or(|held| !claim.stamp().is_older_than(held.stamp()));
        if replace {
            next.insert(
                key,
                HeldStatement {
                    registry_revision: claim.registry_revision,
                    issued_at_ms: claim.issued_at_ms,
                    groups: claim.groups.clone(),
                },
            );
        }
        Self(next)
    }

    pub fn prune(&self, now_ms: u64) -> Self {
        let keep_ms = MAX_SESSION_LIFE_MS.saturating_add(CLOCK_SKEW_MS);
        let kept = self
            .0
            .iter()
            .filter(|(_, entry)| now_ms < entry.issued_at_ms.saturating_add(keep_ms))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Self(kept)
    }
}

pub fn keys_of(view: &EnterpriseView, signer: &OrganizationId) -> Vec<DeviceKey> {
    if *signer == *view.organization() || !view.is_joined(signer) {
        return Vec::new();
    }
    view.org(signer)
        .map(|entry| entry.keys.keys().to_vec())
        .unwrap_or_default()
}

pub fn subject_reaches(
    subject: &ShareSubject,
    signer: &OrganizationId,
    person: &PersonId,
    groups: &[GroupId],
) -> bool {
    match subject {
        ShareSubject::Person(target) => target == person,
        ShareSubject::Team {
            organization,
            group,
        } => organization == signer && groups.contains(group),
    }
}

pub fn offers_to<'a>(
    view: &'a EnterpriseView,
    person: &PersonId,
    groups: &[GroupId],
) -> Vec<(&'a OrgEntry, &'a ViewOffer)> {
    let mut found: Vec<(&OrgEntry, &ViewOffer)> = Vec::new();
    let mut offers: Vec<&ViewOffer> = view.offers().iter().collect();
    offers.sort_by_key(|offer| matches!(offer.subject, ShareSubject::Team { .. }));
    for offer in offers {
        let elsewhere =
            offer.resource_org != *view.organization() && view.is_joined(&offer.resource_org);
        let reached = subject_reaches(&offer.subject, view.organization(), person, groups);
        let entry = view.org(&offer.resource_org);
        let entry = entry.filter(|entry| {
            let shares_out = entry.effective_policy.sharing_out == Sharing::On;
            elsewhere && reached && shares_out && entry.origin.is_some()
        });
        let Some(entry) = entry else {
            continue;
        };
        if !found
            .iter()
            .any(|(known, _)| known.organization == entry.organization)
        {
            found.push((entry, offer));
        }
    }
    found.sort_by_cached_key(|(entry, _)| {
        let name = entry.name.as_str().to_lowercase();
        (name, entry.organization.clone())
    });
    found
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisitorFacts {
    pub same_enterprise: bool,
    pub signer_joined: bool,
    pub active_member_of_signer: bool,
    pub toward_here: bool,
    pub current: bool,
    pub newest: bool,
    pub view_fresh: bool,
    pub signer_sharing_in: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SiblingFacts {
    pub signer_joined: bool,
    pub active_member_of_signer: bool,
    pub view_fresh: bool,
}

pub fn sibling_facts(
    view: &EnterpriseView,
    signer: &OrganizationId,
    person: &PersonId,
    now_ms: u64,
) -> SiblingFacts {
    SiblingFacts {
        signer_joined: *signer != *view.organization() && view.is_joined(signer),
        active_member_of_signer: view.is_member(person, signer)
            && view
                .person(person)
                .is_some_and(|record| record.standing == Standing::Active),
        view_fresh: fresh(view, now_ms),
    }
}

pub fn visitor_facts(
    view: &EnterpriseView,
    held: &HeldStatements,
    claim: &VisitorClaim,
    now_ms: u64,
) -> VisitorFacts {
    let signer = view.org(&claim.signer);
    let sibling = sibling_facts(view, &claim.signer, &claim.person, now_ms);
    VisitorFacts {
        same_enterprise: claim.enterprise == *view.enterprise(),
        signer_joined: sibling.signer_joined,
        active_member_of_signer: sibling.active_member_of_signer,
        toward_here: claim.toward == *view.organization(),
        current: statement_current(claim.issued_at_ms, claim.until_ms, now_ms).is_ok(),
        newest: !held.is_older(&claim.signer, &claim.person, claim.stamp()),
        view_fresh: sibling.view_fresh,
        signer_sharing_in: signer
            .is_some_and(|entry| entry.effective_policy.sharing_in == Sharing::On),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VouchFacts {
    pub target_joined: bool,
    pub active_member_here: bool,
    pub view_fresh: bool,
}

pub fn vouch_facts(
    view: &EnterpriseView,
    person: &PersonId,
    toward: &OrganizationId,
    now_ms: u64,
) -> VouchFacts {
    VouchFacts {
        target_joined: *toward != *view.organization() && view.is_joined(toward),
        active_member_here: view.is_member(person, view.organization())
            && view
                .person(person)
                .is_some_and(|record| record.standing == Standing::Active),
        view_fresh: fresh(view, now_ms),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisitorVouchFacts {
    pub is_person_session: bool,
    pub has_grant: bool,
    pub view_fresh: bool,
    pub target_joined: bool,
    pub active_member_here: bool,
    pub sharing_in_on: bool,
    pub target_has_origin: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisitorAdmitFacts {
    pub same_enterprise: bool,
    pub signer_joined: bool,
    pub active_member_of_signer: bool,
    pub toward_here: bool,
    pub current: bool,
    pub view_fresh: bool,
    pub signer_sharing_in: bool,
    pub sharing_out: bool,
    pub offer_live: bool,
    pub not_withdrawn_since_dial: bool,
    pub not_dial_ahead: bool,
    pub subject_reaches: bool,
    pub not_older_statement: bool,
    pub roster_ready: bool,
    pub same_key: bool,
    pub same_person: bool,
    pub newer_in_window: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisitorCallFacts {
    pub same_enterprise: bool,
    pub signer_joined: bool,
    pub active_member_of_signer: bool,
    pub current: bool,
    pub view_fresh: bool,
    pub signer_sharing_in: bool,
    pub sharing_out: bool,
    pub offer_live: bool,
    pub not_withdrawn_since_dial: bool,
    pub subject_reaches: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisitorShareGrantFacts {
    pub view_fresh: bool,
    pub sharing_out: bool,
    pub sibling_joined: bool,
    pub sibling_sharing_in: bool,
    pub subject_present: bool,
}

pub fn share_path(view: &EnterpriseView, subject: &ShareSubject) -> bool {
    match subject {
        ShareSubject::Team { organization, .. } => {
            *organization == *view.organization() || view.is_joined(organization)
        }
        ShareSubject::Person(person) => {
            view.is_member(person, view.organization())
                || view.orgs().iter().any(|entry| {
                    entry.organization != *view.organization()
                        && view.is_joined(&entry.organization)
                        && entry.effective_policy.sharing_in == Sharing::On
                        && view.is_member(person, &entry.organization)
                })
        }
    }
}
