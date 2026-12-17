use super::publication::ShareSubject;
use super::values::{EnterpriseId, PersonId, Revision, Sharing, Standing};
use super::view::{fresh, EnterpriseView};
use nessa_auth::domain::org_statement::{statement_current, statement_newer};
use nessa_auth::domain::OrganizationId;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VisitorClaim {
    pub signer: OrganizationId,
    pub person: PersonId,
    pub toward: OrganizationId,
    pub enterprise: EnterpriseId,
    pub view_revision: Revision,
    pub registry_revision: u64,
    pub issued_at_ms: u64,
    pub until_ms: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeldStatements(BTreeMap<(OrganizationId, PersonId), (u64, u64)>);

impl VisitorClaim {
    fn order(&self) -> (u64, u64) {
        (self.registry_revision, self.issued_at_ms)
    }
}

impl HeldStatements {
    pub fn newest(&self, signer: &OrganizationId, person: &PersonId) -> Option<(u64, u64)> {
        self.0.get(&(signer.clone(), person.clone())).copied()
    }

    pub fn keep(&self, claim: &VisitorClaim) -> Self {
        let mut next = self.0.clone();
        let key = (claim.signer.clone(), claim.person.clone());
        if next
            .get(&key)
            .is_none_or(|held| statement_newer(claim.order(), *held))
        {
            next.insert(key, claim.order());
        }
        Self(next)
    }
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
        newest: held
            .newest(&claim.signer, &claim.person)
            .is_none_or(|kept| !statement_newer(kept, claim.order())),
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
