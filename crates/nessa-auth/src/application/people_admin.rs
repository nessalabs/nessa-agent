use super::ports::PortFuture;
use crate::domain::{OrganizationId, PersonName, PrincipalId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersonRenameRequest {
    pub organization: OrganizationId,
    pub initiator: PrincipalId,
    pub base_revision: u64,
    pub person: PrincipalId,
    pub name: PersonName,
    pub at: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PersonAdminError {
    NotFound,
    RevisionConflict { revision: u64 },
    Capacity,
    Unavailable,
}

pub trait PersonAdmin: Send + Sync {
    fn rename<'a>(
        &'a self,
        request: PersonRenameRequest,
    ) -> PortFuture<'a, u64, PersonAdminError>;
}
