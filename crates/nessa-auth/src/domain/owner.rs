use super::{GroupId, OrganizationId, PrincipalId};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Owner {
    organization: OrganizationId,
    subject: OwnerRef,
}

impl Owner {
    pub fn new(organization: OrganizationId, subject: OwnerRef) -> Self {
        Self {
            organization,
            subject,
        }
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn subject(&self) -> &OwnerRef {
        &self.subject
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OwnerRef {
    Person(PrincipalId),
    Group(GroupId),
}
