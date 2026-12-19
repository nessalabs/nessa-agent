//! An organization's groups: a tree under one root group, at most
//! [`MAX_GROUP_DEPTH`] deep. Members are memberships, so a disabled
//! membership leaves every group at once.
//!
//! [`GroupTreeCore`] holds one organization's groups and decides whether a
//! change keeps the whole tree valid.
use crate::error::DomainError;
use crate::identifiers::{GroupId, MembershipId, OrganizationId};
use std::collections::BTreeSet;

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
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum GroupStatus {
    Active,
    /// Kept so its id is never reused; it has no members and no children.
    Deleted,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct GroupCore<G, O, N> {
    pub id: G,
    pub organization: O,
    /// `None` only for the organization's root group.
    pub parent: Option<G>,
    pub name: N,
    pub status: GroupStatus,
}

/// Concrete group record carrying [`GroupId`], [`OrganizationId`], and [`GroupName`].
pub type Group = GroupCore<GroupId, OrganizationId, GroupName>;

/// One change to an organization's groups.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GroupChangeCore<G, M, N> {
    Create { id: G, parent: G, name: N },
    Rename { id: G, name: N },
    Move { id: G, parent: G },
    Delete { id: G },
    AddMember { id: G, membership: M },
    RemoveMember { id: G, membership: M },
}

/// Concrete group change carrying [`GroupId`], [`MembershipId`], and [`GroupName`].
pub type GroupChange = GroupChangeCore<GroupId, MembershipId, GroupName>;

impl<G, M, N> GroupChangeCore<G, M, N> {
    /// The group the change is about.
    pub fn group(&self) -> &G {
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
#[cfg_attr(kani, derive(kani::Arbitrary))]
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

/// Validate the structural invariants of a group slice:
/// - every group belongs to `organization`,
/// - all group ids are unique,
/// - there is exactly one root (`parent.is_none()`), and it is `Active`,
/// - every `Active` group reaches the root through `Active` parents without
///   cycles and within `max_depth` (root included).
pub fn check_group_structure<G: Eq, O: Eq, N>(
    organization: &O,
    groups: &[GroupCore<G, O, N>],
    max_depth: usize,
) -> Result<(), GroupRefusal> {
    let mut roots = 0usize;
    for (index, group) in groups.iter().enumerate() {
        if &group.organization != organization {
            return Err(GroupRefusal::ParentNotFound);
        }
        if groups[..index].iter().any(|earlier| earlier.id == group.id) {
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
    for start in 0..groups.len() {
        if groups[start].status != GroupStatus::Active {
            continue;
        }
        let mut depth = 1usize;
        let mut at = start;
        while let Some(parent) = &groups[at].parent {
            let mut next_idx = None;
            for (idx, candidate) in groups.iter().enumerate() {
                if &candidate.id == parent && candidate.status == GroupStatus::Active {
                    next_idx = Some(idx);
                    break;
                }
            }
            let Some(next) = next_idx else {
                return Err(GroupRefusal::ParentNotFound);
            };
            depth += 1;
            if depth > groups.len() {
                return Err(GroupRefusal::Cycle);
            }
            at = next;
        }
        if depth > max_depth {
            return Err(GroupRefusal::TooDeep);
        }
    }
    Ok(())
}

/// Verify that every membership entry refers to an active group in `groups`.
pub fn check_group_members<G: Eq, O, M, N>(
    groups: &[GroupCore<G, O, N>],
    members: &[(G, M)],
) -> Result<(), GroupRefusal> {
    if members.iter().any(|(group, _)| {
        !groups
            .iter()
            .any(|candidate| &candidate.id == group && candidate.status == GroupStatus::Active)
    }) {
        return Err(GroupRefusal::NotFound);
    }
    Ok(())
}

/// How many groups sit above the live group `id`: 0 for the root.
/// Assumes `groups` has passed [`check_group_structure`].
pub fn group_depth<G: Eq, O, N>(groups: &[GroupCore<G, O, N>], id: &G) -> usize {
    let mut current = None;
    for (idx, group) in groups.iter().enumerate() {
        if &group.id == id && group.status == GroupStatus::Active {
            current = Some(idx);
            break;
        }
    }
    let Some(mut at) = current else {
        return 0;
    };
    let mut depth = 0usize;
    while let Some(parent) = &groups[at].parent {
        let mut next_idx = None;
        for (idx, group) in groups.iter().enumerate() {
            if &group.id == parent && group.status == GroupStatus::Active {
                next_idx = Some(idx);
                break;
            }
        }
        let Some(next) = next_idx else {
            break;
        };
        depth += 1;
        at = next;
    }
    depth
}

/// One organization's groups and memberships, checked as a whole.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupTreeCore<G, O, M, N> {
    organization: O,
    groups: Vec<GroupCore<G, O, N>>,
    members: BTreeSet<(G, M)>,
}

/// Concrete group tree carrying [`GroupId`], [`OrganizationId`], [`MembershipId`], and [`GroupName`].
pub type GroupTree = GroupTreeCore<GroupId, OrganizationId, MembershipId, GroupName>;

impl<G, O, M, N> GroupTreeCore<G, O, M, N>
where
    G: Clone + Ord,
    O: Clone + Eq,
    M: Clone + Ord,
    N: Clone,
{
    /// A new organization's tree: its root group and nothing else.
    pub fn new(organization: O, root: G, name: N) -> Self {
        Self {
            groups: vec![GroupCore {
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
        organization: O,
        groups: Vec<GroupCore<G, O, N>>,
        members: BTreeSet<(G, M)>,
    ) -> Result<Self, GroupRefusal> {
        let tree = Self {
            organization,
            groups,
            members,
        };
        tree.check()?;
        Ok(tree)
    }

    pub fn organization(&self) -> &O {
        &self.organization
    }

    pub fn groups(&self) -> &[GroupCore<G, O, N>] {
        &self.groups
    }

    pub fn members(&self) -> &BTreeSet<(G, M)> {
        &self.members
    }

    pub fn root(&self) -> &G {
        &self
            .groups
            .iter()
            .find(|group| group.parent.is_none())
            .expect("a checked tree has a root")
            .id
    }

    fn live(&self, id: &G) -> Option<&GroupCore<G, O, N>> {
        self.groups
            .iter()
            .find(|group| &group.id == id && group.status == GroupStatus::Active)
    }

    /// `change` applied to a copy, which is returned only if the whole tree
    /// still passes [`Self::check`].
    pub fn apply(&self, change: &GroupChangeCore<G, M, N>) -> Result<Self, GroupRefusal> {
        let mut next = self.clone();
        match change {
            GroupChangeCore::Create { id, parent, name } => {
                if next.groups.iter().any(|group| &group.id == id) {
                    return Err(GroupRefusal::IdTaken);
                }
                next.live(parent).ok_or(GroupRefusal::ParentNotFound)?;
                next.groups.push(GroupCore {
                    id: id.clone(),
                    organization: next.organization.clone(),
                    parent: Some(parent.clone()),
                    name: name.clone(),
                    status: GroupStatus::Active,
                });
            }
            GroupChangeCore::Rename { id, name } => {
                next.live_mut(id)?.name = name.clone();
            }
            GroupChangeCore::Move { id, parent } => {
                next.live(parent).ok_or(GroupRefusal::ParentNotFound)?;
                let group = next.live_mut(id)?;
                if group.parent.is_none() {
                    return Err(GroupRefusal::RootFixed);
                }
                group.parent = Some(parent.clone());
            }
            GroupChangeCore::Delete { id } => {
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
            GroupChangeCore::AddMember { id, membership } => {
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
            GroupChangeCore::RemoveMember { id, membership } => {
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

    fn live_mut(&mut self, id: &G) -> Result<&mut GroupCore<G, O, N>, GroupRefusal> {
        self.groups
            .iter_mut()
            .find(|group| &group.id == id && group.status == GroupStatus::Active)
            .ok_or(GroupRefusal::NotFound)
    }

    /// The rules every saved tree keeps: one live root, every group in this
    /// organization with a live parent, no cycle, no chain deeper than
    /// [`MAX_GROUP_DEPTH`], unique ids, and members only in live groups.
    pub fn check(&self) -> Result<(), GroupRefusal> {
        check_group_structure(&self.organization, &self.groups, MAX_GROUP_DEPTH)?;
        if self.members.iter().any(|(group, _)| self.live(group).is_none()) {
            return Err(GroupRefusal::NotFound);
        }
        Ok(())
    }

    /// The groups `membership` is in, their ancestors and the root, each once,
    /// root first. Whether the membership is current is the caller's question.
    pub fn closure(&self, membership: &M) -> Vec<G> {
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
    pub fn group(&self, id: &G) -> Option<&GroupCore<G, O, N>> {
        self.live(id)
    }

    /// How many groups sit above the live group `id`: 0 for the root.
    pub fn depth(&self, id: &G) -> usize {
        group_depth(&self.groups, id)
    }
}
