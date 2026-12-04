//! An organization's groups: a tree under one root group, at most
//! [`MAX_GROUP_DEPTH`] deep. Members are memberships, so a disabled
//! membership leaves every group at once.
//!
//! [`GroupTree`] holds one organization's groups and decides whether a change
//! keeps the whole tree valid. Who may make a change, whether a group owns
//! work, and whether a membership is current are the registry's questions.
use super::{DomainError, GroupId, MembershipId, OrganizationId};
use std::collections::{BTreeSet, HashMap};

/// The most groups on a chain from any group up to its root, the root included.
pub const MAX_GROUP_DEPTH: usize = 8;
/// The most characters in a group's name.
pub const MAX_GROUP_NAME_CHARS: usize = 80;

/// A group's display name: 1 to [`MAX_GROUP_NAME_CHARS`] characters, with no
/// surrounding whitespace and no control characters.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupName(Box<str>);

impl GroupName {
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let invalid = |reason| {
            Err(DomainError::InvalidValue {
                field: "group name",
                reason,
            })
        };
        if value.is_empty() || value.chars().count() > MAX_GROUP_NAME_CHARS {
            return invalid("must be 1 to 80 characters");
        }
        if value.trim() != value || value.chars().any(char::is_control) {
            return invalid("must not have surrounding whitespace or control characters");
        }
        Ok(Self(value.into_boxed_str()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupStatus {
    Active,
    /// Kept so its id is never reused; it has no members and no children.
    Deleted,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub id: GroupId,
    pub organization: OrganizationId,
    /// `None` only for the organization's root group.
    pub parent: Option<GroupId>,
    pub name: GroupName,
    pub status: GroupStatus,
}

/// One change to an organization's groups.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GroupChange {
    Create {
        id: GroupId,
        parent: GroupId,
        name: GroupName,
    },
    Rename {
        id: GroupId,
        name: GroupName,
    },
    Move {
        id: GroupId,
        parent: GroupId,
    },
    Delete {
        id: GroupId,
    },
    AddMember {
        id: GroupId,
        membership: MembershipId,
    },
    RemoveMember {
        id: GroupId,
        membership: MembershipId,
    },
}

impl GroupChange {
    /// The group the change is about.
    pub fn group(&self) -> &GroupId {
        match self {
            Self::Create { id, .. }
            | Self::Rename { id, .. }
            | Self::Move { id, .. }
            | Self::Delete { id }
            | Self::AddMember { id, .. }
            | Self::RemoveMember { id, .. } => id,
        }
    }
}

/// Why a change was refused. Nothing was changed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupRefusal {
    NotFound,
    ParentNotFound,
    /// The root group is never moved or deleted, and holds every person, so
    /// no one is added to or removed from it.
    RootFixed,
    Cycle,
    TooDeep,
    HasChildren,
    /// The group still owns channels, conversations or issues.
    OwnsResources,
    /// A share names the group.
    Shared,
    MemberNotFound,
    AlreadyMember,
    NotMember,
    /// The id is already taken, by a live or a deleted group.
    IdTaken,
}

/// One organization's groups and memberships, checked as a whole.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupTree {
    organization: OrganizationId,
    groups: Vec<Group>,
    members: BTreeSet<(GroupId, MembershipId)>,
}

impl GroupTree {
    /// A new organization's tree: its root group and nothing else.
    pub fn new(organization: OrganizationId, root: GroupId, name: GroupName) -> Self {
        Self {
            groups: vec![Group {
                id: root,
                organization: organization.clone(),
                parent: None,
                name,
                status: GroupStatus::Active,
            }],
            organization,
            members: BTreeSet::new(),
        }
    }

    /// A stored tree, accepted only when it passes [`Self::check`].
    pub fn from_parts(
        organization: OrganizationId,
        groups: Vec<Group>,
        members: BTreeSet<(GroupId, MembershipId)>,
    ) -> Result<Self, GroupRefusal> {
        let tree = Self {
            organization,
            groups,
            members,
        };
        tree.check()?;
        Ok(tree)
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn members(&self) -> &BTreeSet<(GroupId, MembershipId)> {
        &self.members
    }

    pub fn root(&self) -> &GroupId {
        &self
            .groups
            .iter()
            .find(|group| group.parent.is_none())
            .expect("a checked tree has a root")
            .id
    }

    fn live(&self, id: &GroupId) -> Option<&Group> {
        self.groups
            .iter()
            .find(|group| &group.id == id && group.status == GroupStatus::Active)
    }

    /// `change` applied to a copy, which is returned only if the whole tree
    /// still passes [`Self::check`].
    pub fn apply(&self, change: &GroupChange) -> Result<Self, GroupRefusal> {
        let mut next = self.clone();
        match change {
            GroupChange::Create { id, parent, name } => {
                if next.groups.iter().any(|group| &group.id == id) {
                    return Err(GroupRefusal::IdTaken);
                }
                next.live(parent).ok_or(GroupRefusal::ParentNotFound)?;
                next.groups.push(Group {
                    id: id.clone(),
                    organization: next.organization.clone(),
                    parent: Some(parent.clone()),
                    name: name.clone(),
                    status: GroupStatus::Active,
                });
            }
            GroupChange::Rename { id, name } => {
                next.live_mut(id)?.name = name.clone();
            }
            GroupChange::Move { id, parent } => {
                next.live(parent).ok_or(GroupRefusal::ParentNotFound)?;
                let group = next.live_mut(id)?;
                if group.parent.is_none() {
                    return Err(GroupRefusal::RootFixed);
                }
                group.parent = Some(parent.clone());
            }
            GroupChange::Delete { id } => {
                let group = next.live_mut(id)?;
                if group.parent.is_none() {
                    return Err(GroupRefusal::RootFixed);
                }
                group.status = GroupStatus::Deleted;
                if next.groups.iter().any(|group| {
                    group.status == GroupStatus::Active && group.parent.as_ref() == Some(id)
                }) {
                    return Err(GroupRefusal::HasChildren);
                }
                next.members.retain(|(group, _)| group != id);
            }
            GroupChange::AddMember { id, membership } => {
                if next
                    .live(id)
                    .ok_or(GroupRefusal::NotFound)?
                    .parent
                    .is_none()
                {
                    return Err(GroupRefusal::RootFixed);
                }
                if !next.members.insert((id.clone(), membership.clone())) {
                    return Err(GroupRefusal::AlreadyMember);
                }
            }
            GroupChange::RemoveMember { id, membership } => {
                if next
                    .live(id)
                    .ok_or(GroupRefusal::NotFound)?
                    .parent
                    .is_none()
                {
                    return Err(GroupRefusal::RootFixed);
                }
                if !next.members.remove(&(id.clone(), membership.clone())) {
                    return Err(GroupRefusal::NotMember);
                }
            }
        }
        next.check()?;
        Ok(next)
    }

    fn live_mut(&mut self, id: &GroupId) -> Result<&mut Group, GroupRefusal> {
        self.groups
            .iter_mut()
            .find(|group| &group.id == id && group.status == GroupStatus::Active)
            .ok_or(GroupRefusal::NotFound)
    }

    /// The rules every saved tree keeps: one live root, every group in this
    /// organization with a live parent, no cycle, no chain deeper than
    /// [`MAX_GROUP_DEPTH`], unique ids, and members only in live groups.
    pub fn check(&self) -> Result<(), GroupRefusal> {
        let mut parents = HashMap::new();
        let mut roots = 0;
        for group in &self.groups {
            if group.organization != self.organization {
                return Err(GroupRefusal::ParentNotFound);
            }
            if parents.insert(&group.id, group).is_some() {
                return Err(GroupRefusal::IdTaken);
            }
            if group.parent.is_none() {
                if group.status != GroupStatus::Active {
                    return Err(GroupRefusal::RootFixed);
                }
                roots += 1;
            }
        }
        if roots != 1 {
            return Err(GroupRefusal::RootFixed);
        }
        for group in self
            .groups
            .iter()
            .filter(|group| group.status == GroupStatus::Active)
        {
            let mut depth = 1;
            let mut at = group;
            while let Some(parent) = &at.parent {
                let Some(next) = parents
                    .get(parent)
                    .filter(|next| next.status == GroupStatus::Active)
                else {
                    return Err(GroupRefusal::ParentNotFound);
                };
                depth += 1;
                if depth > self.groups.len() {
                    return Err(GroupRefusal::Cycle);
                }
                at = next;
            }
            if depth > MAX_GROUP_DEPTH {
                return Err(GroupRefusal::TooDeep);
            }
        }
        if self.members.iter().any(|(group, _)| {
            parents
                .get(group)
                .is_none_or(|group| group.status != GroupStatus::Active)
        }) {
            return Err(GroupRefusal::NotFound);
        }
        Ok(())
    }

    /// The groups `membership` is in, their ancestors and the root, each once,
    /// root first. Whether the membership is current is the caller's question.
    pub fn closure(&self, membership: &MembershipId) -> Vec<GroupId> {
        let mut closure = vec![self.root().clone()];
        for (group, _) in self.members.iter().filter(|(_, m)| m == membership) {
            let mut at = self.live(group);
            while let Some(group) = at {
                if !closure.contains(&group.id) {
                    closure.push(group.id.clone());
                }
                at = group.parent.as_ref().and_then(|parent| self.live(parent));
            }
        }
        closure
    }

    /// The live group `id`, if there is one.
    pub fn group(&self, id: &GroupId) -> Option<&Group> {
        self.live(id)
    }

    /// How many groups sit above the live group `id`: 0 for the root.
    pub fn depth(&self, id: &GroupId) -> usize {
        let mut depth = 0;
        let mut at = self.live(id).and_then(|group| group.parent.as_ref());
        while let Some(parent) = at {
            depth += 1;
            at = self.live(parent).and_then(|group| group.parent.as_ref());
        }
        depth
    }
}

#[cfg(test)]
#[path = "group_tests.rs"]
mod tests;
