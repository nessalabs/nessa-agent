use super::identity_verifier::{ExternalRole, MembershipSource};
use super::ports::PortFuture;
use crate::domain::{NormalizedEmail, PersonName, PrincipalId};

pub const INVITE_LIFETIME_SECONDS: u64 = 14 * 24 * 60 * 60;
pub const MAX_WAITING_INVITES: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InviteId {
    text: String,
    sequence: u64,
}

impl InviteId {
    pub fn numbered(sequence: u64) -> Self {
        Self {
            text: format!("inv_{sequence}"),
            sequence,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let sequence = value.strip_prefix("inv_")?.parse::<u64>().ok()?;
        Some(Self::numbered(sequence)).filter(|id| id.text == value)
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostedAct {
    pub by: PrincipalId,
    pub epoch: u64,
    pub at: u64,
    pub source: MembershipSource,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InviteRequest {
    pub email: NormalizedEmail,
    pub role: ExternalRole,
    pub display_name: Option<PersonName>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvitedBy {
    Principal(PrincipalId),
    Deployment,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WaitingInvite {
    pub id: InviteId,
    pub email: NormalizedEmail,
    pub role: ExternalRole,
    pub display_name: Option<PersonName>,
    pub invited_by: InvitedBy,
    pub at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostedPeopleError {
    NotRoster,
    NotFound,
    Conflict,
    Deposed,
    Capacity,
    Unavailable,
}

pub trait HostedPeople: Send + Sync {
    fn invite<'a>(
        &'a self,
        request: InviteRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, InviteId, HostedPeopleError>;

    fn withdraw<'a>(
        &'a self,
        invite: &'a InviteId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError>;

    fn remove<'a>(
        &'a self,
        person: &'a PrincipalId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError>;

    fn restore<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError>;

    fn set_role<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError>;

    fn list_invites<'a>(
        &'a self,
        act: &'a HostedAct,
    ) -> PortFuture<'a, Vec<WaitingInvite>, HostedPeopleError>;

    fn seed_first_admin<'a>(
        &'a self,
        email: &'a NormalizedEmail,
        at: u64,
        epoch: u64,
    ) -> PortFuture<'a, bool, HostedPeopleError>;
}
