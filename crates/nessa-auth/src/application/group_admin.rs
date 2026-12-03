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
    Group, GroupChange, GroupId, GroupRefusal, MembershipId, OrganizationId, Owner, PrincipalId,
    Resource,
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
    fn owns_any(&self, owner: &Owner) -> Result<bool, AccessError>;
}

/// One work store as this gateway has it: opened, so it can be asked, or
/// not opened, which may still hold work on disk and so cannot tell.
#[derive(Clone)]
pub enum WorkStore {
    Open(std::sync::Arc<dyn GroupResources>),
    NotOpened,
}

impl WorkStore {
    /// Whether this store keeps anything for `owner`.
    ///
    /// # Errors
    /// `Unavailable` when it was not opened or cannot answer.
    pub fn owns_any(&self, owner: &Owner) -> Result<bool, AccessError> {
        match self {
            Self::Open(store) => store.owns_any(owner),
            Self::NotOpened => Err(AccessError::Unavailable),
        }
    }
}

/// Every store that can keep work an owner owns, one field each. A new
/// store is a new field: every place that builds or walks this stops
/// compiling until it says whether that store was opened.
#[derive(Clone)]
pub struct OwnerWorkStores {
    pub conversations: WorkStore,
    pub channels: WorkStore,
    pub issues: WorkStore,
}

impl OwnerWorkStores {
    /// Whether any store keeps anything for `owner`.
    ///
    /// # Errors
    /// `Unavailable` when a store was not opened or cannot answer, unless
    /// another already said yes.
    pub fn owns_any(&self, owner: &Owner) -> Result<bool, AccessError> {
        let Self {
            conversations,
            channels,
            issues,
        } = self;
        for store in [conversations, channels, issues] {
            if store.owns_any(owner)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Admin commands on an organization's groups. Who may call them is Cedar's
/// `group.manage`, asked by the caller before it calls.
pub trait GroupAdmin: Send + Sync {
    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError>;

    /// `resource` with who a membership change is about and who asks for it,
    /// for Cedar's `group.changeMember`. A membership's person never changes,
    /// so the facts still hold when the change is saved.
    /// `MemberNotFound` when either membership is not in `organization`.
    fn member_change_resource<'a>(
        &'a self,
        organization: &'a OrganizationId,
        resource: Resource,
        caller: &'a MembershipId,
        member: &'a MembershipId,
    ) -> PortFuture<'a, Resource, GroupAdminError>;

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
