use super::ports::PortFuture;
use crate::domain::{OrganizationId, PersonName, PrincipalId};
use std::collections::BTreeMap;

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
    fn rename<'a>(&'a self, request: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError>;

    /// The names of those of `people` who hold a membership in
    /// `organization`, in any state; anyone else is left out.
    fn names<'a>(
        &'a self,
        organization: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError>;

    fn names_with_revision<'a>(
        &'a self,
        organization: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, (BTreeMap<PrincipalId, PersonName>, Option<u64>), PersonAdminError> {
        Box::pin(async move { Ok((self.names(organization, people).await?, None)) })
    }
}
