//! Each organization's groups, stored in the registry beside its memberships.
//!
//! A change is admitted under the registry's admission write fence, so every
//! held effect has finished and no new one starts until it is saved. It
//! applies only when the registry is still at the revision the admin read,
//! is checked by [`GroupTree`] against the whole tree, bumps the registry
//! revision, and is saved together with its transition.
use super::{LocalCredentialStore, LocalStoreError, Registry, RegistrySlot};
use crate::{
    application::{
        credential_registry::{CredentialRegistryFault, RegistryInvariant},
        dto::{InitiatorDto, MembershipStateDto},
        group_admin::{
            GroupAdmin, GroupAdminError, GroupChangeOutcome, GroupChangeRequest, GroupClosure,
            GroupClosureReader, GroupMember, GroupResources, GroupsView,
        },
        ports::{AccessError, PortFuture},
    },
    domain::{
        Group, GroupChange, GroupId, GroupName, GroupRefusal, GroupStatus, GroupTree, MembershipId,
        OrganizationId, Owner, OwnerRef, PrincipalId,
    },
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::Arc};

/// The most live groups an organization keeps, the root included.
pub const MAX_LIVE_GROUPS: usize = 64;
/// The most groups an organization has ever made: deleted ids are kept.
pub const MAX_GROUP_RECORDS: usize = 512;
/// The most members one group has.
pub const MAX_GROUP_MEMBERS: usize = 32;
/// How many of the newest group transitions the registry keeps.
pub const KEPT_GROUP_TRANSITIONS: usize = 512;
/// The name every organization's root group starts with.
const ROOT_NAME: &str = "Everyone";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredGroup {
    id: String,
    organization_id: String,
    parent_id: Option<String>,
    name: String,
    deleted: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredGroupMember {
    group_id: String,
    membership_id: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
enum StoredGroupChange {
    Create {
        parent_id: String,
        name: String,
    },
    Rename {
        name: String,
    },
    Move {
        parent_id: String,
    },
    /// The memberships the delete took out with the group.
    Delete {
        membership_ids: Vec<String>,
    },
    AddMember {
        membership_id: String,
    },
    RemoveMember {
        membership_id: String,
    },
}

/// A group's own fields at one side of a change.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredGroupState {
    parent_id: Option<String>,
    name: String,
    deleted: bool,
}

impl StoredGroupState {
    fn of(tree: &GroupTree, id: &GroupId) -> Option<Self> {
        let group = tree.groups().iter().find(|group| &group.id == id)?;
        Some(Self {
            parent_id: group
                .parent
                .as_ref()
                .map(|parent| parent.as_str().to_owned()),
            name: group.name.as_str().to_owned(),
            deleted: group.status == GroupStatus::Deleted,
        })
    }
}

/// One saved group change: what was asked, the group before and after it,
/// who made it, and the revision that saved it. Sequences count up from the
/// first change ever made.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredGroupTransition {
    sequence: u64,
    revision: u64,
    organization_id: String,
    group_id: String,
    change: StoredGroupChange,
    /// `None` for a create.
    before: Option<StoredGroupState>,
    after: StoredGroupState,
    initiator: InitiatorDto,
    at: u64,
}

impl StoredGroupChange {
    fn of(change: &GroupChange, before: &GroupTree) -> Self {
        match change {
            GroupChange::Create { parent, name, .. } => Self::Create {
                parent_id: parent.as_str().to_owned(),
                name: name.as_str().to_owned(),
            },
            GroupChange::Rename { name, .. } => Self::Rename {
                name: name.as_str().to_owned(),
            },
            GroupChange::Move { parent, .. } => Self::Move {
                parent_id: parent.as_str().to_owned(),
            },
            GroupChange::Delete { id } => Self::Delete {
                membership_ids: before
                    .members()
                    .iter()
                    .filter(|(group, _)| group == id)
                    .map(|(_, membership)| membership.as_str().to_owned())
                    .collect(),
            },
            GroupChange::AddMember { membership, .. } => Self::AddMember {
                membership_id: membership.as_str().to_owned(),
            },
            GroupChange::RemoveMember { membership, .. } => Self::RemoveMember {
                membership_id: membership.as_str().to_owned(),
            },
        }
    }
}

/// A new organization's root group.
pub(super) fn root_group(organization_id: &str) -> Result<StoredGroup, LocalStoreError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| LocalStoreError::Corrupt)?;
    let id: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(StoredGroup {
        id: format!("group-{id}"),
        organization_id: organization_id.to_owned(),
        parent_id: None,
        name: ROOT_NAME.to_owned(),
        deleted: false,
    })
}

/// `organization`'s tree as the registry stores it.
fn tree(registry: &Registry, organization: &OrganizationId) -> Result<GroupTree, GroupRefusal> {
    let parse = |id: &str| GroupId::new(id).map_err(|_| GroupRefusal::NotFound);
    let groups = registry
        .groups
        .iter()
        .filter(|group| group.organization_id == organization.as_str())
        .map(|group| {
            Ok(Group {
                id: parse(&group.id)?,
                organization: organization.clone(),
                parent: group.parent_id.as_deref().map(parse).transpose()?,
                name: GroupName::new(group.name.clone()).map_err(|_| GroupRefusal::NotFound)?,
                status: if group.deleted {
                    GroupStatus::Deleted
                } else {
                    GroupStatus::Active
                },
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ids: BTreeSet<_> = groups.iter().map(|group| group.id.clone()).collect();
    let members = registry
        .group_members
        .iter()
        .filter(|member| ids.iter().any(|id| id.as_str() == member.group_id))
        .map(|member| {
            Ok((
                parse(&member.group_id)?,
                MembershipId::new(member.membership_id.clone())
                    .map_err(|_| GroupRefusal::MemberNotFound)?,
            ))
        })
        .collect::<Result<BTreeSet<_>, GroupRefusal>>()?;
    GroupTree::from_parts(organization.clone(), groups, members)
}

/// Write `tree` back as the registry's record of its organization.
fn store(registry: &mut Registry, tree: &GroupTree) {
    let organization = tree.organization().as_str();
    let ids: BTreeSet<&str> = tree
        .groups()
        .iter()
        .map(|group| group.id.as_str())
        .collect();
    registry
        .groups
        .retain(|group| group.organization_id != organization);
    registry
        .group_members
        .retain(|member| !ids.contains(member.group_id.as_str()));
    registry
        .groups
        .extend(tree.groups().iter().map(|group| StoredGroup {
            id: group.id.as_str().to_owned(),
            organization_id: organization.to_owned(),
            parent_id: group.parent.as_ref().map(|id| id.as_str().to_owned()),
            name: group.name.as_str().to_owned(),
            deleted: group.status == GroupStatus::Deleted,
        }));
    registry
        .group_members
        .extend(
            tree.members()
                .iter()
                .map(|(group, membership)| StoredGroupMember {
                    group_id: group.as_str().to_owned(),
                    membership_id: membership.as_str().to_owned(),
                }),
        );
}

/// The membership a principal holds in `organization`.
fn membership_of<'a>(
    registry: &'a Registry,
    organization: &OrganizationId,
    principal: &PrincipalId,
) -> Option<&'a super::MembershipInputDto> {
    registry.memberships.iter().find(|membership| {
        membership.organization_id == organization.as_str()
            && membership.principal_id == principal.as_str()
    })
}

/// The person a membership stands for. A surface is the owner's own window,
/// and only offline provisioning mints a surface id, so it stands for the
/// owner.
fn person_of<'a>(registry: &'a Registry, membership: &'a str) -> &'a str {
    if membership.starts_with(super::SURFACE_PREFIX) {
        &registry.owner_membership_id
    } else {
        membership
    }
}

/// The checks a change needs beyond the tree's own: who it is about and how
/// much the organization keeps.
fn admit(
    registry: &Registry,
    request: &GroupChangeRequest,
    initiator: &str,
    next: &GroupTree,
) -> Result<(), GroupAdminError> {
    let refused = |refusal| Err(GroupAdminError::Refused(refusal));
    match &request.change {
        GroupChange::AddMember { membership, .. }
        | GroupChange::RemoveMember { membership, .. } => {
            let Some(target) = registry.memberships.iter().find(|candidate| {
                candidate.id == membership.as_str()
                    && candidate.organization_id == request.organization.as_str()
            }) else {
                return refused(GroupRefusal::MemberNotFound);
            };
            if person_of(registry, &target.id) == person_of(registry, initiator) {
                return refused(GroupRefusal::SelfMembership);
            }
            if matches!(request.change, GroupChange::AddMember { .. })
                && target.state != MembershipStateDto::Active
            {
                return refused(GroupRefusal::MemberNotFound);
            }
        }
        _ => {}
    }
    let live = next
        .groups()
        .iter()
        .filter(|group| group.status == GroupStatus::Active)
        .count();
    let crowded = next.groups().iter().any(|group| {
        next.members()
            .iter()
            .filter(|(member_of, _)| member_of == &group.id)
            .count()
            > MAX_GROUP_MEMBERS
    });
    if live > MAX_LIVE_GROUPS || next.groups().len() > MAX_GROUP_RECORDS || crowded {
        return Err(GroupAdminError::Capacity);
    }
    Ok(())
}

impl LocalCredentialStore {
    pub fn groups_sync(
        &self,
        organization: &OrganizationId,
    ) -> Result<GroupsView, GroupAdminError> {
        let slot = self.registry().map_err(|_| GroupAdminError::Unavailable)?;
        let registry = slot.as_ref().ok_or(GroupAdminError::Unavailable)?;
        let tree = tree(registry, organization).map_err(|_| GroupAdminError::Unavailable)?;
        let members = tree
            .members()
            .iter()
            .map(|(group, membership)| {
                let principal = registry
                    .memberships
                    .iter()
                    .find(|candidate| candidate.id == membership.as_str())
                    .and_then(|candidate| PrincipalId::new(candidate.principal_id.clone()).ok())
                    .ok_or(GroupAdminError::Unavailable)?;
                Ok(GroupMember {
                    group: group.clone(),
                    membership: membership.clone(),
                    principal,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(GroupsView {
            revision: registry.revision,
            groups: tree
                .groups()
                .iter()
                .filter(|group| group.status == GroupStatus::Active)
                .cloned()
                .collect(),
            members,
        })
    }

    fn change_group_in_slot(
        &self,
        request: GroupChangeRequest,
        resources: &[Arc<dyn GroupResources>],
        slot: &mut RegistrySlot<'_>,
    ) -> Result<GroupChangeOutcome, GroupAdminError> {
        let current = slot.as_ref().ok_or(GroupAdminError::Unavailable)?;
        if current.revision != request.base_revision {
            return Err(GroupAdminError::RevisionConflict {
                revision: current.revision,
            });
        }
        let initiator = membership_of(current, &request.organization, &request.initiator)
            .filter(|membership| membership.state == MembershipStateDto::Active)
            .ok_or(GroupAdminError::Refused(GroupRefusal::MemberNotFound))?
            .id
            .clone();
        let before =
            tree(current, &request.organization).map_err(|_| GroupAdminError::Unavailable)?;
        let next = before
            .apply(&request.change)
            .map_err(GroupAdminError::Refused)?;
        admit(current, &request, &initiator, &next)?;
        if let GroupChange::Delete { id } = &request.change {
            let owner = Owner::new(request.organization.clone(), OwnerRef::Group(id.clone()));
            for store in resources {
                match store.owns_any(&owner) {
                    Ok(false) => {}
                    Ok(true) => return Err(GroupAdminError::Refused(GroupRefusal::OwnsResources)),
                    Err(_) => return Err(GroupAdminError::Unavailable),
                }
            }
        }
        let mut registry = current.clone();
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(GroupAdminError::Capacity)?;
        store(&mut registry, &next);
        let sequence = registry
            .group_transitions
            .last()
            .map_or(1, |last| last.sequence + 1);
        registry.group_transitions.push(StoredGroupTransition {
            sequence,
            revision: registry.revision,
            organization_id: request.organization.as_str().to_owned(),
            group_id: request.change.group().as_str().to_owned(),
            change: StoredGroupChange::of(&request.change, &before),
            before: StoredGroupState::of(&before, request.change.group()),
            after: StoredGroupState::of(&next, request.change.group())
                .ok_or(GroupAdminError::Unavailable)?,
            initiator: InitiatorDto::Principal {
                id: request.initiator.as_str().to_owned(),
            },
            at: request.at,
        });
        let overflow = registry
            .group_transitions
            .len()
            .saturating_sub(KEPT_GROUP_TRANSITIONS);
        registry.group_transitions.drain(..overflow);
        self.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => GroupAdminError::Capacity,
            _ => GroupAdminError::Unavailable,
        })?;
        let revision = registry.revision;
        **slot = Some(registry.clone());
        self.publish_snapshot(registry)
            .map_err(|_| GroupAdminError::Unavailable)?;
        self.publish_revision(revision);
        Ok(GroupChangeOutcome { revision })
    }
}

impl GroupAdmin for LocalCredentialStore {
    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError> {
        Box::pin(async move { self.groups_sync(organization) })
    }

    fn change<'a>(
        &'a self,
        request: GroupChangeRequest,
        resources: &'a [Arc<dyn GroupResources>],
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        Box::pin(async move {
            let fence = Arc::clone(&self.admission).write_owned().await;
            let mut slot = self
                .fenced_slot(fence)
                .map_err(|_| GroupAdminError::Unavailable)?;
            self.change_group_in_slot(request, resources, &mut slot)
        })
    }
}

impl GroupClosureReader for LocalCredentialStore {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        self.with_published_registry(|registry| {
            let membership =
                membership_of(registry, organization, principal).ok_or(AccessError::Denied)?;
            if membership.state != MembershipStateDto::Active {
                return Err(AccessError::InactiveMembership);
            }
            let membership =
                MembershipId::new(membership.id.clone()).map_err(|_| AccessError::Unavailable)?;
            let tree = tree(registry, organization).map_err(|_| AccessError::Unavailable)?;
            Ok(GroupClosure {
                revision: registry.revision,
                groups: tree.closure(&membership),
            })
        })
    }
}

/// The group rules every stored registry keeps: each organization has a
/// valid tree, members are memberships of that organization, ids and
/// sequences are unique, and the kept history is in order.
pub(super) fn validate_groups(registry: &Registry) -> Result<(), CredentialRegistryFault> {
    let invalid = Err(CredentialRegistryFault::InvalidState(
        RegistryInvariant::Groups,
    ));
    let organizations: BTreeSet<&str> = registry
        .organizations
        .iter()
        .map(|organization| organization.id.as_str())
        .collect();
    if registry
        .groups
        .iter()
        .any(|group| !organizations.contains(group.organization_id.as_str()))
    {
        return invalid;
    }
    let ids: BTreeSet<&str> = registry
        .groups
        .iter()
        .map(|group| group.id.as_str())
        .collect();
    if ids.len() != registry.groups.len() {
        return invalid;
    }
    for organization in &registry.organizations {
        let Ok(id) = OrganizationId::new(organization.id.clone()) else {
            return invalid;
        };
        let Ok(tree) = tree(registry, &id) else {
            return invalid;
        };
        let live = tree
            .groups()
            .iter()
            .filter(|group| group.status == GroupStatus::Active)
            .count();
        if live > MAX_LIVE_GROUPS || tree.groups().len() > MAX_GROUP_RECORDS {
            return invalid;
        }
    }
    let mut members = BTreeSet::new();
    for member in &registry.group_members {
        let Some(group) = registry
            .groups
            .iter()
            .find(|group| group.id == member.group_id)
        else {
            return invalid;
        };
        if !registry.memberships.iter().any(|membership| {
            membership.id == member.membership_id
                && membership.organization_id == group.organization_id
        }) || !members.insert((&member.group_id, &member.membership_id))
        {
            return invalid;
        }
    }
    if registry.group_transitions.len() > KEPT_GROUP_TRANSITIONS
        || registry.group_transitions.windows(2).any(|pair| {
            pair[1].sequence != pair[0].sequence + 1 || pair[1].revision <= pair[0].revision
        })
        || registry.group_transitions.iter().any(|transition| {
            transition.revision > registry.revision || !ids.contains(transition.group_id.as_str())
        })
    {
        return invalid;
    }
    Ok(())
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
