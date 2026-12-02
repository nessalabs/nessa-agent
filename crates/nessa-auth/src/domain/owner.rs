use super::{GroupId, OrganizationId, PrincipalId};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Owner {
    pub organization: OrganizationId,
    pub subject: OwnerRef,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OwnerRef {
    Person(PrincipalId),
    Group(GroupId),
}
