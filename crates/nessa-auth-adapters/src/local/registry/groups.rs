//! Each organization's groups, stored in the registry beside its memberships.
//!
//! A change is admitted under the registry's admission write fence, so every
//! held effect has finished and no new one starts until it is saved. It
//! applies only when the registry is still at the revision the admin read,
//! is checked by [`GroupTree`] against the whole tree, bumps the registry
//! revision, and is saved together with its transition.
use super::{LocalStoreError, Registry, RegistryFile, RegistrySlot};
use std::sync::Arc;

pub struct GroupStore {
    file: Arc<RegistryFile>,
}

impl GroupStore {
    pub fn new(file: Arc<RegistryFile>) -> Self {
        Self { file }
    }
}
use nessa_auth::{
    application::{
        app_credential::is_app_principal,
        credential_registry::{CredentialRegistryFault, RegistryInvariant},
        dto::{InitiatorDto, MembershipStateDto, PrincipalKindDto},
        group_admin::{
            GroupAdmin, GroupAdminError, GroupChangeOutcome, GroupChangeRequest, GroupClosure,
            GroupClosureReader, GroupMember, GroupsView, OwnerReach, OwnerWorkStores, ReachedGroup,
            ReachingPerson,
        },
        ports::{AccessError, PortFuture},
    },
    domain::{
        Group, GroupChange, GroupId, GroupName, GroupRefusal, GroupStatus, GroupTree, MembershipId,
        OrganizationId, Owner, OwnerRef, PrincipalId,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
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
pub(super) fn tree(
    registry: &Registry,
    organization: &OrganizationId,
) -> Result<GroupTree, GroupRefusal> {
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
                MembershipId::new(person_of(registry, &member.membership_id).to_owned())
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
pub(super) fn membership_of<'a>(
    registry: &'a Registry,
    organization: &OrganizationId,
    principal: &PrincipalId,
) -> Option<&'a super::MembershipInputDto> {
    registry.memberships.iter().find(|membership| {
        membership.organization_id == organization.as_str()
            && membership.principal_id == principal.as_str()
    })
}

/// The groups `principal` reaches and who reaches each: every active human
/// membership of the organization, counted once per person, whose closure
/// holds the group. The registry is the one place that answers this.
fn owner_reach(
    registry: &Registry,
    organization: &OrganizationId,
    principal: &PrincipalId,
) -> Result<OwnerReach, AccessError> {
    if is_app_principal(principal) {
        return Err(AccessError::Denied);
    }
    let caller = membership_of(registry, organization, principal).ok_or(AccessError::Denied)?;
    if caller.state != MembershipStateDto::Active {
        return Err(AccessError::InactiveMembership);
    }
    let caller_person = person_of(registry, &caller.id);
    let tree = tree(registry, organization).map_err(|_| AccessError::Unavailable)?;
    let membership =
        |id: &str| MembershipId::new(id.to_owned()).map_err(|_| AccessError::Unavailable);
    let people = people_of(registry, organization, &tree).map_err(|()| AccessError::Unavailable)?;
    let groups = tree
        .closure(&membership(caller_person)?)
        .into_iter()
        .filter_map(|id| {
            let group = tree.group(&id)?;
            Some(ReachedGroup {
                depth: tree.depth(&id),
                name: group.name.clone(),
                people: people
                    .iter()
                    .filter(|person| person.reached.contains(&id))
                    .map(|person| ReachingPerson {
                        principal: person.principal.clone(),
                        name: super::people::name_of(registry, person.principal.as_str()),
                        you: person.membership.as_str() == caller_person,
                    })
                    .collect(),
                id,
            })
        })
        .collect();
    Ok(OwnerReach {
        revision: registry.revision,
        groups,
    })
}

/// An organization's person: their own membership, who they are, and every
/// group any of their memberships reaches (the root always among them).
pub(super) struct OrganizationPerson {
    pub(super) membership: MembershipId,
    pub(super) principal: PrincipalId,
    pub(super) reached: Vec<GroupId>,
}

/// The organization's active people, one per person: a surface folds into
/// the person it stands for, and only humans are people. The one reading of
/// who is in an organization, for who reaches an owner and for who the
/// root team holds.
pub(super) fn people_of(
    registry: &Registry,
    organization: &OrganizationId,
    tree: &GroupTree,
) -> Result<Vec<OrganizationPerson>, ()> {
    let mut people: BTreeMap<&str, OrganizationPerson> = BTreeMap::new();
    for candidate in registry.memberships.iter().filter(|candidate| {
        candidate.organization_id == organization.as_str()
            && candidate.state == MembershipStateDto::Active
    }) {
        let person = person_of(registry, &candidate.id);
        let Some(owner) = registry
            .memberships
            .iter()
            .find(|each| each.id == person && each.state == MembershipStateDto::Active)
        else {
            continue;
        };
        let human = registry
            .principals
            .iter()
            .any(|each| each.id == owner.principal_id && each.kind == PrincipalKindDto::Human);
        if !human {
            continue;
        }
        let reached = tree.closure(&MembershipId::new(person.to_owned()).map_err(|_| ())?);
        let entry = match people.entry(person) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(OrganizationPerson {
                membership: MembershipId::new(person.to_owned()).map_err(|_| ())?,
                principal: PrincipalId::new(owner.principal_id.clone()).map_err(|_| ())?,
                reached: Vec::new(),
            }),
        };
        for group in reached {
            if !entry.reached.contains(&group) {
                entry.reached.push(group);
            }
        }
    }
    Ok(people.into_values().collect())
}

fn as_person(
    registry: &Registry,
    organization: &OrganizationId,
    change: GroupChange,
) -> Result<GroupChange, GroupAdminError> {
    let person = |membership: MembershipId, adding: bool| {
        let named = registry
            .memberships
            .iter()
            .find(|candidate| {
                candidate.id == membership.as_str()
                    && candidate.organization_id == organization.as_str()
            })
            .filter(|candidate| !adding || candidate.state == MembershipStateDto::Active)
            .ok_or(GroupAdminError::Refused(GroupRefusal::MemberNotFound))?;
        MembershipId::new(person_of(registry, &named.id).to_owned())
            .map_err(|_| GroupAdminError::Unavailable)
    };
    Ok(match change {
        GroupChange::AddMember { id, membership } => GroupChange::AddMember {
            id,
            membership: person(membership, true)?,
        },
        GroupChange::RemoveMember { id, membership } => GroupChange::RemoveMember {
            id,
            membership: person(membership, false)?,
        },
        other => other,
    })
}

/// The person a membership stands for. A surface is the owner's own window,
/// and only offline provisioning mints a surface id, so it stands for the
/// owner.
pub(super) fn person_of<'a>(registry: &'a Registry, membership: &'a str) -> &'a str {
    if membership.starts_with(super::SURFACE_PREFIX) {
        registry
            .owner_membership_id
            .as_deref()
            .unwrap_or(membership)
    } else {
        membership
    }
}

/// The checks a change needs beyond the tree's own: that its member is in
/// the organization, and how much the organization keeps.
fn admit(
    registry: &Registry,
    request: &GroupChangeRequest,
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

impl GroupStore {
    pub fn groups_sync(
        &self,
        organization: &OrganizationId,
    ) -> Result<GroupsView, GroupAdminError> {
        let slot = self
            .file
            .registry()
            .map_err(|_| GroupAdminError::Unavailable)?;
        let registry = slot.as_ref().ok_or(GroupAdminError::Unavailable)?;
        let tree = tree(registry, organization).map_err(|_| GroupAdminError::Unavailable)?;
        let member = |group: &GroupId, membership: &MembershipId| {
            let held = registry
                .memberships
                .iter()
                .find(|candidate| candidate.id == membership.as_str())
                .ok_or(GroupAdminError::Unavailable)?;
            Ok(GroupMember {
                group: group.clone(),
                membership: membership.clone(),
                principal: PrincipalId::new(held.principal_id.clone())
                    .map_err(|_| GroupAdminError::Unavailable)?,
                name: super::people::name_of(registry, &held.principal_id),
                role: held.role.clone().into(),
            })
        };
        let mut members = tree
            .members()
            .iter()
            .map(|(group, membership)| member(group, membership))
            .collect::<Result<Vec<GroupMember>, _>>()?;
        let root = tree.root().clone();
        for person in
            people_of(registry, organization, &tree).map_err(|()| GroupAdminError::Unavailable)?
        {
            let listed = members
                .iter()
                .any(|member| member.group == root && member.principal == person.principal);
            if !listed {
                members.push(member(&root, &person.membership)?);
            }
        }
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
        mut request: GroupChangeRequest,
        resources: &OwnerWorkStores,
        slot: &mut RegistrySlot<'_>,
    ) -> Result<GroupChangeOutcome, GroupAdminError> {
        let current = slot.as_ref().ok_or(GroupAdminError::Unavailable)?;
        request.change = as_person(current, &request.organization, request.change)?;
        if current.revision != request.base_revision {
            return Err(GroupAdminError::RevisionConflict {
                revision: current.revision,
            });
        }
        membership_of(current, &request.organization, &request.initiator)
            .filter(|membership| membership.state == MembershipStateDto::Active)
            .ok_or(GroupAdminError::Refused(GroupRefusal::MemberNotFound))?;
        let before =
            tree(current, &request.organization).map_err(|_| GroupAdminError::Unavailable)?;
        let next = before
            .apply(&request.change)
            .map_err(GroupAdminError::Refused)?;
        admit(current, &request, &next)?;
        if let GroupChange::Delete { id } = &request.change {
            let owner = Owner::new(request.organization.clone(), OwnerRef::Group(id.clone()));
            match resources.keeps(&owner) {
                Ok(None) => {}
                Ok(Some(refusal)) => return Err(GroupAdminError::Refused(refusal)),
                Err(_) => return Err(GroupAdminError::Unavailable),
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
        self.file.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => GroupAdminError::Capacity,
            _ => GroupAdminError::Unavailable,
        })?;
        let revision = registry.revision;
        **slot = Some(registry.clone());
        self.file
            .publish_snapshot(registry)
            .map_err(|_| GroupAdminError::Unavailable)?;
        self.file.publish_revision(revision);
        Ok(GroupChangeOutcome { revision })
    }
}

impl GroupAdmin for GroupStore {
    fn owners<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        Box::pin(async move {
            self.file
                .with_published_registry(|registry| owner_reach(registry, organization, principal))
        })
    }

    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError> {
        Box::pin(async move { self.groups_sync(organization) })
    }

    fn change<'a>(
        &'a self,
        request: GroupChangeRequest,
        resources: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        Box::pin(async move {
            let mut slot = self
                .file
                .waited_slot()
                .await
                .map_err(|_| GroupAdminError::Unavailable)?;
            self.change_group_in_slot(request, resources, &mut slot)
        })
    }
}

impl GroupClosureReader for GroupStore {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        if is_app_principal(principal) {
            return Err(AccessError::Denied);
        }
        self.file.with_published_registry(|registry| {
            let membership =
                membership_of(registry, organization, principal).ok_or(AccessError::Denied)?;
            if membership.state != MembershipStateDto::Active {
                return Err(AccessError::InactiveMembership);
            }
            let person_membership = person_of(registry, &membership.id);
            let stands_for = if person_membership == membership.id {
                None
            } else {
                registry
                    .memberships
                    .iter()
                    .find(|candidate| {
                        candidate.id == person_membership
                            && candidate.organization_id == organization.as_str()
                            && candidate.state == MembershipStateDto::Active
                    })
                    .map(|candidate| {
                        PrincipalId::new(candidate.principal_id.clone())
                            .map_err(|_| AccessError::Unavailable)
                    })
                    .transpose()?
                    .filter(|owner| owner != principal)
            };
            let membership = MembershipId::new(person_membership.to_owned())
                .map_err(|_| AccessError::Unavailable)?;
            let tree = tree(registry, organization).map_err(|_| AccessError::Unavailable)?;
            Ok(GroupClosure {
                revision: registry.revision,
                groups: tree.closure(&membership),
                stands_for,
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
            transition.revision > registry.revision || !transition_is_legal(registry, transition)
        })
    {
        return invalid;
    }
    // Each group's retained changes chain, one's after to the next's before,
    // and the newest ends at the group as saved.
    let mut newest: BTreeMap<&str, &StoredGroupState> = BTreeMap::new();
    for transition in &registry.group_transitions {
        if let Some(previous) = newest.get(transition.group_id.as_str()) {
            if transition.before.as_ref() != Some(*previous) {
                return invalid;
            }
        }
        newest.insert(&transition.group_id, &transition.after);
    }
    for (id, after) in newest {
        let Some(group) = registry.groups.iter().find(|group| group.id == id) else {
            return invalid;
        };
        let saved = StoredGroupState {
            parent_id: group.parent_id.clone(),
            name: group.name.clone(),
            deleted: group.deleted,
        };
        if &saved != after {
            return invalid;
        }
    }
    Ok(())
}

/// Whether one saved transition names its group in its organization, an
/// initiator with a membership there, and a before and after its change can
/// make.
fn transition_is_legal(registry: &Registry, transition: &StoredGroupTransition) -> bool {
    let in_organization = registry.groups.iter().any(|group| {
        group.id == transition.group_id && group.organization_id == transition.organization_id
    });
    let InitiatorDto::Principal { id: initiator } = &transition.initiator else {
        return false;
    };
    let initiator_known = registry.memberships.iter().any(|membership| {
        &membership.principal_id == initiator
            && membership.organization_id == transition.organization_id
    });
    let membership_known = |id: &str| {
        registry.memberships.iter().any(|membership| {
            membership.id == id && membership.organization_id == transition.organization_id
        })
    };
    let after = &transition.after;
    let legal = match (&transition.change, &transition.before) {
        (StoredGroupChange::Create { parent_id, name }, None) => {
            after.parent_id.as_ref() == Some(parent_id) && &after.name == name && !after.deleted
        }
        (StoredGroupChange::Rename { name }, Some(before)) => {
            !before.deleted
                && &after.name == name
                && after.parent_id == before.parent_id
                && !after.deleted
        }
        (StoredGroupChange::Move { parent_id }, Some(before)) => {
            !before.deleted
                && after.parent_id.as_ref() == Some(parent_id)
                && before.parent_id.is_some()
                && after.name == before.name
                && !after.deleted
        }
        (StoredGroupChange::Delete { membership_ids }, Some(before)) => {
            !before.deleted
                && before.parent_id.is_some()
                && after.deleted
                && after.name == before.name
                && after.parent_id == before.parent_id
                && membership_ids.iter().all(|id| membership_known(id))
        }
        (
            StoredGroupChange::AddMember { membership_id }
            | StoredGroupChange::RemoveMember { membership_id },
            Some(before),
        ) => !before.deleted && before == after && membership_known(membership_id),
        _ => false,
    };
    in_organization && initiator_known && legal
}

#[cfg(test)]
#[path = "../../../tests/unit/groups_tests.rs"]
mod tests;
