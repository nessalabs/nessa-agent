use super::ports::PortFuture;
use crate::domain::{
    GroupId, GroupName, OrganizationId, OrganizationRule, PersonName, PrincipalId,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExternalSignIn {
    pub issuer: String,
    pub subject: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryPerson {
    pub principal: PrincipalId,
    pub admin: bool,
    pub sign_in: Option<ExternalSignIn>,
    pub name: Option<PersonName>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryTeam {
    pub group: GroupId,
    pub name: GroupName,
    pub members: Vec<PrincipalId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrganizationSnapshot {
    pub revision: u64,
    pub people: Vec<RegistryPerson>,
    pub teams: Vec<RegistryTeam>,
    pub rule: Option<OrganizationRule>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleChangeRequest {
    pub organization: OrganizationId,
    pub initiator: PrincipalId,
    pub base_revision: u64,
    pub rule: Option<OrganizationRule>,
    pub at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LeaveRequest {
    pub organization: OrganizationId,
    pub initiator: PrincipalId,
    pub at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LeaveOutcome {
    Leaving,
    Refused(String),
    Unanswered,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleChangeError {
    NotMember,
    RevisionConflict { revision: u64 },
    Capacity,
    Unavailable,
}

pub trait OrganizationRegistry: Send + Sync {
    fn snapshot<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, OrganizationSnapshot>;

    fn set_rule<'a>(&'a self, request: RuleChangeRequest) -> PortFuture<'a, u64, RuleChangeError>;

    fn note_leave<'a>(&'a self, request: LeaveRequest) -> PortFuture<'a, u64, RuleChangeError>;

    fn settle_leave<'a>(
        &'a self,
        organization: &'a OrganizationId,
        noted: u64,
        outcome: LeaveOutcome,
    ) -> PortFuture<'a, u64, RuleChangeError>;

    fn person_of<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
    ) -> PortFuture<'a, Option<PrincipalId>> {
        let _ = organization;
        let principal = principal.clone();
        Box::pin(async move { Ok(Some(principal)) })
    }
}
