//! An organization's groups: the admin commands that change them, the read
//! that lists them, and the closure every other crate reads instead of
//! keeping its own copy of who is in which group.
//!
//! ```text
//! group.* route ──▶ Cedar group.manage ──▶ GroupAdmin::change(base revision)
//!   ──▶ admission write fence ──▶ revision still the base? ──▶ GroupTree::apply
//!   ──▶ OwnerWorkStores (delete only) ──▶ saved with its transition, revision + 1
//! ```
use super::ports::{AccessError, PortFuture};
use crate::domain::{
    Group, GroupChange, GroupId, GroupName, GroupRefusal, MembershipId, OrganizationId, Owner,
    PersonName, PrincipalId,
};

/// One admin change, made from the registry revision the admin last read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupChangeRequest {
    pub organization: OrganizationId,
    /// The verified principal making the change.
    pub initiator: PrincipalId,
    /// The registry revision the change was made from.
    pub base_revision: u64,
    pub change: GroupChange,
    /// The command's own time, in Unix seconds.
    pub at: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroupChangeOutcome {
    /// The registry revision that saved the change.
    pub revision: u64,
}

/// A group member: the membership and the principal it belongs to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupMember {
    pub group: GroupId,
    pub membership: MembershipId,
    pub principal: PrincipalId,
    pub name: Option<PersonName>,
}

/// An organization's live groups and their members at one revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupsView {
    pub revision: u64,
    pub groups: Vec<Group>,
    pub members: Vec<GroupMember>,
}

/// The groups a principal reaches at one registry revision: the groups its
/// membership is in, their ancestors and the root, root first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupClosure {
    pub revision: u64,
    pub groups: Vec<GroupId>,
}

/// What a person may give work to, read at one registry revision: every
/// group in their closure, root first, with who reaches each. They may give
/// work to themself too; that owner is theirs alone and is not listed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerReach {
    pub revision: u64,
    pub groups: Vec<ReachedGroup>,
}

/// One group a person reaches, how deep it sits (the root is 0), and the
/// people who reach it: each active person whose closure holds it, once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReachedGroup {
    pub id: GroupId,
    pub name: GroupName,
    pub depth: usize,
    pub people: Vec<ReachingPerson>,
}

/// A person who reaches a group, and whether it is the person who asked.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReachingPerson {
    pub principal: PrincipalId,
    pub name: Option<PersonName>,
    pub you: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupAdminError {
    /// The change breaks a group rule. Nothing changed.
    Refused(GroupRefusal),
    /// The registry moved past the change's base revision. Nothing changed;
    /// read again at `revision`.
    RevisionConflict { revision: u64 },
    /// The organization keeps the most groups, members or history it may.
    Capacity,
    /// The registry could not be read or the change could not be saved.
    Unavailable,
}

/// Whether anything is still owned by `owner`. Asked while a group delete
/// holds the registry's admission write fence, so a store that gives a group
/// work must do it under an admission hold that sees the group live.
pub trait GroupResources: Send + Sync {
    fn keeps(&self, owner: &Owner) -> Result<Option<GroupRefusal>, AccessError>;
}

#[derive(Clone)]
pub enum WorkStore {
    Open(std::sync::Arc<dyn GroupResources>),
    NotOpened,
}

impl WorkStore {
    pub fn keeps(&self, owner: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        match self {
            Self::Open(store) => store.keeps(owner),
            Self::NotOpened => Err(AccessError::Unavailable),
        }
    }
}

#[derive(Clone)]
pub struct OwnerWorkStores {
    pub conversations: WorkStore,
    pub channels: WorkStore,
    pub issues: WorkStore,
    pub profiles: WorkStore,
    pub artifacts: WorkStore,
}

impl OwnerWorkStores {
    pub fn keeps(&self, owner: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        let Self {
            conversations,
            channels,
            issues,
            profiles,
            artifacts,
        } = self;
        for store in [conversations, channels, issues, profiles, artifacts] {
            if let Some(refusal) = store.keeps(owner)? {
                return Ok(Some(refusal));
            }
        }
        Ok(None)
    }
}

/// Admin commands on an organization's groups. Who may call them is Cedar's
/// `group.manage`, asked by the caller before it calls. `owners` is the one
/// read any active member makes: the groups they themself reach.
pub trait GroupAdmin: Send + Sync {
    /// The groups `principal` reaches, the owners it may give work to
    /// besides itself. A disabled membership is `InactiveMembership`; an
    /// unknown one is `Denied`.
    fn owners<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError>;

    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError>;

    /// Save `request` when its base revision is current and the registry
    /// passes every group rule with it applied. A delete also asks every
    /// store in `resources` whether the group still owns anything.
    fn change<'a>(
        &'a self,
        request: GroupChangeRequest,
        resources: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError>;
}

/// The one read of group membership. Keyed by principal, not credential, so an
/// agent turn, which has a principal and no credential, can ask it. A
/// disabled membership is `InactiveMembership`; an unknown one is `Denied`.
pub trait GroupClosureReader: Send + Sync {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError>;
}
