use super::{external, groups, LocalStoreError, Registry, RegistryFile, RegistrySlot};
use nessa_auth::{
    application::credential_registry::CredentialRegistryFault,
    application::credential_registry::RegistryInvariant, application::dto::InitiatorDto,
    application::dto::MembershipRoleDto, application::dto::MembershipStateDto,
    application::org_publication::LeaveOutcome, application::org_publication::LeaveRequest,
    application::org_publication::OrganizationRegistry,
    application::org_publication::OrganizationSnapshot,
    application::org_publication::RegistryPerson, application::org_publication::RegistryTeam,
    application::org_publication::RuleChangeError, application::org_publication::RuleChangeRequest,
    application::ports::AccessError, application::ports::PortFuture, domain::DirectoryListing,
    domain::GroupStatus, domain::OrganizationId, domain::OrganizationRule,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

pub struct OrganizationStore {
    pub(super) file: Arc<RegistryFile>,
}

impl OrganizationStore {
    pub fn new(file: Arc<RegistryFile>) -> Self {
        Self { file }
    }
}

pub const KEPT_RULE_TRANSITIONS: usize = 512;
pub const KEPT_LEAVE_REQUESTS: usize = 512;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredLeaveRequest {
    sequence: u64,
    revision: u64,
    organization_id: String,
    initiator: InitiatorDto,
    at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outcome: Option<StoredLeaveOutcome>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "camelCase")]
pub(super) enum StoredLeaveOutcome {
    Leaving,
    Refused { code: String },
    Unanswered,
}

impl StoredLeaveOutcome {
    fn of(outcome: &LeaveOutcome) -> Self {
        match outcome {
            LeaveOutcome::Leaving => Self::Leaving,
            LeaveOutcome::Refused(code) => Self::Refused { code: code.clone() },
            LeaveOutcome::Unanswered => Self::Unanswered,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum StoredListing {
    Listed,
    Hidden,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredRule {
    directory: StoredListing,
    sharing_out: bool,
    sharing_in: bool,
}

impl StoredRule {
    fn of(rule: OrganizationRule) -> Self {
        Self {
            directory: match rule.directory {
                DirectoryListing::Listed => StoredListing::Listed,
                DirectoryListing::Hidden => StoredListing::Hidden,
            },
            sharing_out: rule.sharing_out,
            sharing_in: rule.sharing_in,
        }
    }

    fn rule(self) -> OrganizationRule {
        OrganizationRule {
            directory: match self.directory {
                StoredListing::Listed => DirectoryListing::Listed,
                StoredListing::Hidden => DirectoryListing::Hidden,
            },
            sharing_out: self.sharing_out,
            sharing_in: self.sharing_in,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredOrgRule {
    organization_id: String,
    rule: StoredRule,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredRuleTransition {
    sequence: u64,
    revision: u64,
    organization_id: String,
    before: Option<StoredRule>,
    after: Option<StoredRule>,
    initiator: InitiatorDto,
    at: u64,
}

fn rule_of(registry: &Registry, organization: &str) -> Option<StoredRule> {
    registry
        .org_rules
        .iter()
        .find(|held| held.organization_id == organization)
        .map(|held| held.rule)
}

pub(super) fn snapshot_of(
    registry: &Registry,
    organization: &OrganizationId,
) -> Result<OrganizationSnapshot, AccessError> {
    let tree = groups::tree(registry, organization).map_err(|_| AccessError::Unavailable)?;
    let people =
        groups::people_of(registry, organization, &tree).map_err(|_| AccessError::Unavailable)?;
    let subjects = external::external_sign_ins(registry);
    let admin = |membership: &str| {
        registry.memberships.iter().any(|each| {
            each.id == membership
                && each.state == MembershipStateDto::Active
                && each.role == MembershipRoleDto::Admin
        })
    };
    let teams = tree
        .groups()
        .iter()
        .filter(|group| group.status == GroupStatus::Active)
        .map(|group| RegistryTeam {
            group: group.id.clone(),
            name: group.name.clone(),
            members: people
                .iter()
                .filter(|person| person.reached.contains(&group.id))
                .map(|person| person.principal.clone())
                .collect(),
        })
        .collect();
    Ok(OrganizationSnapshot {
        revision: registry.revision,
        people: people
            .iter()
            .map(|person| RegistryPerson {
                principal: person.principal.clone(),
                admin: admin(person.membership.as_str()),
                sign_in: subjects.get(person.principal.as_str()).cloned(),
                name: super::people::name_of(registry, person.principal.as_str()),
            })
            .collect(),
        teams,
        rule: rule_of(registry, organization.as_str()).map(StoredRule::rule),
    })
}

pub(super) fn validate_org_rules(registry: &Registry) -> Result<(), CredentialRegistryFault> {
    let invalid = || CredentialRegistryFault::InvalidState(RegistryInvariant::OrganizationRules);
    let organizations: BTreeSet<&str> = registry
        .organizations
        .iter()
        .map(|organization| organization.id.as_str())
        .collect();
    let mut held = BTreeSet::new();
    for rule in &registry.org_rules {
        if !organizations.contains(rule.organization_id.as_str())
            || !held.insert(rule.organization_id.as_str())
        {
            return Err(invalid());
        }
    }
    if registry.org_rule_transitions.len() > KEPT_RULE_TRANSITIONS
        || registry.org_rule_transitions.windows(2).any(|pair| {
            pair[1].sequence <= pair[0].sequence || pair[1].revision <= pair[0].revision
        })
    {
        return Err(invalid());
    }
    if registry.enterprise_leave_requests.len() > KEPT_LEAVE_REQUESTS
        || registry.enterprise_leave_requests.windows(2).any(|pair| {
            pair[1].sequence != pair[0].sequence + 1 || pair[1].revision <= pair[0].revision
        })
        || registry.enterprise_leave_requests.iter().any(|request| {
            request.revision > registry.revision
                || !organizations.contains(request.organization_id.as_str())
        })
    {
        return Err(invalid());
    }
    let mut newest = std::collections::BTreeMap::new();
    for transition in &registry.org_rule_transitions {
        if transition.revision > registry.revision
            || !organizations.contains(transition.organization_id.as_str())
            || transition.before == transition.after
        {
            return Err(invalid());
        }
        if let Some(previous) = newest.insert(transition.organization_id.as_str(), transition.after)
        {
            if previous != transition.before {
                return Err(invalid());
            }
        }
    }
    for (organization, after) in &newest {
        if rule_of(registry, organization) != *after {
            return Err(invalid());
        }
    }
    if registry
        .org_rules
        .iter()
        .any(|held| !newest.contains_key(held.organization_id.as_str()))
    {
        return Err(invalid());
    }
    Ok(())
}

impl OrganizationStore {
    fn set_rule_in_slot(
        &self,
        request: RuleChangeRequest,
        slot: &mut RegistrySlot<'_>,
    ) -> Result<u64, RuleChangeError> {
        let current = slot.as_ref().ok_or(RuleChangeError::Unavailable)?;
        if current.revision != request.base_revision {
            return Err(RuleChangeError::RevisionConflict {
                revision: current.revision,
            });
        }
        let organization = request.organization.as_str();
        if !super::people::in_organization(current, organization, request.initiator.as_str()) {
            return Err(RuleChangeError::NotMember);
        }
        let before = rule_of(current, organization);
        let after = request.rule.map(StoredRule::of);
        if before == after {
            return Ok(current.revision);
        }
        let mut registry = current.clone();
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(RuleChangeError::Capacity)?;
        registry
            .org_rules
            .retain(|held| held.organization_id != organization);
        if let Some(rule) = after {
            registry.org_rules.push(StoredOrgRule {
                organization_id: organization.to_owned(),
                rule,
            });
        }
        let sequence = registry
            .org_rule_transitions
            .last()
            .map_or(1, |last| last.sequence + 1);
        registry.org_rule_transitions.push(StoredRuleTransition {
            sequence,
            revision: registry.revision,
            organization_id: organization.to_owned(),
            before,
            after,
            initiator: InitiatorDto::Principal {
                id: request.initiator.as_str().to_owned(),
            },
            at: request.at,
        });
        let live: BTreeSet<String> = registry
            .org_rules
            .iter()
            .map(|held| held.organization_id.clone())
            .collect();
        trim_transitions(&mut registry.org_rule_transitions, &live)?;
        self.file.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => RuleChangeError::Capacity,
            _ => RuleChangeError::Unavailable,
        })?;
        let revision = registry.revision;
        **slot = Some(registry.clone());
        self.file
            .publish_snapshot(registry)
            .map_err(|_| RuleChangeError::Unavailable)?;
        self.file.publish_revision(revision);
        Ok(revision)
    }
}

fn trim_transitions(
    transitions: &mut Vec<StoredRuleTransition>,
    live: &BTreeSet<String>,
) -> Result<(), RuleChangeError> {
    while transitions.len() > KEPT_RULE_TRANSITIONS {
        let spare = transitions.iter().position(|old| {
            let newest = transitions
                .iter()
                .rev()
                .find(|newer| newer.organization_id == old.organization_id);
            newest.is_some_and(|newest| newest.sequence != old.sequence)
                || !live.contains(&old.organization_id)
        });
        let index = spare.ok_or(RuleChangeError::Capacity)?;
        transitions.remove(index);
    }
    Ok(())
}

impl OrganizationStore {
    fn note_leave_in_slot(
        &self,
        request: LeaveRequest,
        slot: &mut RegistrySlot<'_>,
    ) -> Result<u64, RuleChangeError> {
        let current = slot.as_ref().ok_or(RuleChangeError::Unavailable)?;
        let organization = request.organization.as_str();
        if !super::people::in_organization(current, organization, request.initiator.as_str()) {
            return Err(RuleChangeError::NotMember);
        }
        let mut registry = current.clone();
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(RuleChangeError::Capacity)?;
        let sequence = registry
            .enterprise_leave_requests
            .last()
            .map_or(1, |last| last.sequence + 1);
        registry.enterprise_leave_requests.push(StoredLeaveRequest {
            sequence,
            revision: registry.revision,
            organization_id: organization.to_owned(),
            initiator: InitiatorDto::Principal {
                id: request.initiator.as_str().to_owned(),
            },
            at: request.at,
            outcome: None,
        });
        let overflow = registry
            .enterprise_leave_requests
            .len()
            .saturating_sub(KEPT_LEAVE_REQUESTS);
        registry.enterprise_leave_requests.drain(..overflow);
        self.file.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => RuleChangeError::Capacity,
            _ => RuleChangeError::Unavailable,
        })?;
        let revision = registry.revision;
        **slot = Some(registry.clone());
        self.file
            .publish_snapshot(registry)
            .map_err(|_| RuleChangeError::Unavailable)?;
        self.file.publish_revision(revision);
        Ok(revision)
    }
}

impl OrganizationStore {
    fn settle_leave_in_slot(
        &self,
        organization: &OrganizationId,
        noted: u64,
        outcome: &LeaveOutcome,
        slot: &mut RegistrySlot<'_>,
    ) -> Result<u64, RuleChangeError> {
        let current = slot.as_ref().ok_or(RuleChangeError::Unavailable)?;
        let mut registry = current.clone();
        let Some(request) = registry
            .enterprise_leave_requests
            .iter_mut()
            .find(|request| {
                request.revision == noted && request.organization_id == organization.as_str()
            })
        else {
            return Err(RuleChangeError::Capacity);
        };
        if request.outcome.is_some() {
            return Ok(current.revision);
        }
        request.outcome = Some(StoredLeaveOutcome::of(outcome));
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(RuleChangeError::Capacity)?;
        self.file.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => RuleChangeError::Capacity,
            _ => RuleChangeError::Unavailable,
        })?;
        let revision = registry.revision;
        **slot = Some(registry.clone());
        self.file
            .publish_snapshot(registry)
            .map_err(|_| RuleChangeError::Unavailable)?;
        self.file.publish_revision(revision);
        Ok(revision)
    }
}

impl OrganizationRegistry for OrganizationStore {
    fn snapshot<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, OrganizationSnapshot> {
        Box::pin(async move {
            self.file
                .with_published_registry(|registry| snapshot_of(registry, organization))
        })
    }

    fn set_rule<'a>(&'a self, request: RuleChangeRequest) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async move {
            let mut slot = self
                .file
                .waited_slot()
                .await
                .map_err(|_| RuleChangeError::Unavailable)?;
            self.set_rule_in_slot(request, &mut slot)
        })
    }

    fn note_leave<'a>(&'a self, request: LeaveRequest) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async move {
            let mut slot = self
                .file
                .waited_slot()
                .await
                .map_err(|_| RuleChangeError::Unavailable)?;
            self.note_leave_in_slot(request, &mut slot)
        })
    }

    fn settle_leave<'a>(
        &'a self,
        organization: &'a OrganizationId,
        noted: u64,
        outcome: LeaveOutcome,
    ) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async move {
            let mut slot = self
                .file
                .waited_slot()
                .await
                .map_err(|_| RuleChangeError::Unavailable)?;
            self.settle_leave_in_slot(organization, noted, &outcome, &mut slot)
        })
    }

    fn person_of<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a nessa_auth::domain::PrincipalId,
    ) -> PortFuture<'a, Option<nessa_auth::domain::PrincipalId>> {
        Box::pin(async move {
            self.file.with_published_registry(|registry| {
                let candidate = registry.memberships.iter().find(|member| {
                    member.organization_id == organization.as_str()
                        && member.principal_id == principal.as_str()
                        && member.state == MembershipStateDto::Active
                });
                let Some(candidate) = candidate else {
                    return Ok(None);
                };
                let owner_membership = super::groups::person_of(registry, &candidate.id);
                let owner = registry.memberships.iter().find(|member| {
                    member.id == owner_membership && member.state == MembershipStateDto::Active
                });
                Ok(owner.and_then(|member| {
                    nessa_auth::domain::PrincipalId::new(member.principal_id.as_str()).ok()
                }))
            })
        })
    }
}

#[cfg(test)]
#[path = "org_rules_tests.rs"]
mod tests;
