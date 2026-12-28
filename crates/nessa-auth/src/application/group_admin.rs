use super::ports::{AccessError, PortFuture};
use crate::domain::{
    Group, GroupChange, GroupId, GroupName, GroupRefusal, MembershipId, MembershipRole,
    OrganizationId, Owner, PersonName, PrincipalId,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupChangeRequest {
    pub organization: OrganizationId,
    pub initiator: PrincipalId,
    pub base_revision: u64,
    pub change: GroupChange,
    pub at: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroupChangeOutcome {
    pub revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupMember {
    pub group: GroupId,
    pub membership: MembershipId,
    pub principal: PrincipalId,
    pub name: Option<PersonName>,
    pub role: MembershipRole,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupsView {
    pub revision: u64,
    pub groups: Vec<Group>,
    pub members: Vec<GroupMember>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupClosure {
    pub revision: u64,
    pub groups: Vec<GroupId>,
    pub stands_for: Option<PrincipalId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerReach {
    pub revision: u64,
    pub groups: Vec<ReachedGroup>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReachedGroup {
    pub id: GroupId,
    pub name: GroupName,
    pub depth: usize,
    pub people: Vec<ReachingPerson>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReachingPerson {
    pub principal: PrincipalId,
    pub name: Option<PersonName>,
    pub you: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupAdminError {
    Refused(GroupRefusal),
    RevisionConflict { revision: u64 },
    Capacity,
    Unavailable,
}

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

pub trait GroupAdmin: Send + Sync {
    fn owners<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError>;

    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError>;

    fn change<'a>(
        &'a self,
        request: GroupChangeRequest,
        resources: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError>;
}

pub trait GroupClosureReader: Send + Sync {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError>;
}
