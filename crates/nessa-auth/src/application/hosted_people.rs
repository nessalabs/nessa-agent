use super::identity_verifier::{ExternalRole, MembershipSource};
use super::ports::PortFuture;
use crate::domain::{NormalizedEmail, PersonName, PrincipalId};

pub const INVITE_LIFETIME_SECONDS: u64 = 14 * 24 * 60 * 60;
pub const MAX_WAITING_INVITES: usize = 4096;

pub const MAX_INVITE_SUBJECT_BYTES: usize = 128;
pub const MAX_INVITE_ID_BYTES: usize = BY_SUBJECT.len() + MAX_INVITE_SUBJECT_BYTES;
pub const INVITE_ID_PATTERN: &str = "^(inv_[0-9]+|sub_[A-Za-z0-9_.:-]+)$";
const NUMBERED: &str = "inv_";
const BY_SUBJECT: &str = "sub_";

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
enum InviteKey {
    Numbered(u64),
    Subject,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InviteId {
    key: InviteKey,
    text: String,
}

pub fn is_plain_subject(subject: &str) -> bool {
    !subject.is_empty()
        && subject.len() <= MAX_INVITE_SUBJECT_BYTES
        && subject
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
}

impl InviteId {
    pub fn numbered(sequence: u64) -> Self {
        Self {
            key: InviteKey::Numbered(sequence),
            text: format!("{NUMBERED}{sequence}"),
        }
    }

    pub fn of_subject(subject: &str) -> Option<Self> {
        is_plain_subject(subject).then(|| Self {
            key: InviteKey::Subject,
            text: format!("{BY_SUBJECT}{subject}"),
        })
    }

    pub fn parse(value: &str) -> Option<Self> {
        if let Some(subject) = value.strip_prefix(BY_SUBJECT) {
            return Self::of_subject(subject);
        }
        let sequence = value.strip_prefix(NUMBERED)?.parse::<u64>().ok()?;
        Some(Self::numbered(sequence)).filter(|id| id.text == value)
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn subject(&self) -> Option<&str> {
        match self.key {
            InviteKey::Subject => self.text.strip_prefix(BY_SUBJECT),
            InviteKey::Numbered(_) => None,
        }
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
    Provider,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WaitingInvite {
    pub id: InviteId,
    pub email: NormalizedEmail,
    pub role: ExternalRole,
    pub display_name: Option<PersonName>,
    pub invited_by: InvitedBy,
    pub at: u64,
    pub expires_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostedPeopleError {
    ManagedByProvider,
    Invalid,
    NotFound,
    Conflict,
    LastAdmin,
    Deposed,
    Capacity,
    Unavailable,
}

pub trait HostedPeople: Send + Sync {
    fn manages(&self, source: MembershipSource) -> bool;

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderInvite {
    pub subject: String,
    pub email: NormalizedEmail,
    pub role: ExternalRole,
    pub display_name: Option<PersonName>,
    pub at: u64,
}

pub trait MemberManagement: Send + Sync {
    fn issuer(&self) -> &str;

    fn invite<'a>(
        &'a self,
        request: &'a InviteRequest,
    ) -> PortFuture<'a, String, HostedPeopleError>;

    fn invited(&self) -> PortFuture<'_, Vec<ProviderInvite>, HostedPeopleError>;

    fn withdraw<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError>;

    fn remove<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError>;

    fn restore<'a>(
        &'a self,
        subject: &'a str,
        role: ExternalRole,
    ) -> PortFuture<'a, (), HostedPeopleError>;

    fn set_role<'a>(
        &'a self,
        subject: &'a str,
        role: ExternalRole,
    ) -> PortFuture<'a, (), HostedPeopleError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProviderRequest {
    Invite {
        email: NormalizedEmail,
        role: ExternalRole,
    },
    Withdraw {
        subject: String,
    },
    Remove {
        subject: String,
    },
    Restore {
        subject: String,
        role: ExternalRole,
    },
    SetRole {
        subject: String,
        role: ExternalRole,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostedSubject {
    pub issuer: String,
    pub subject: String,
}

pub trait ProviderRequests: Send + Sync {
    fn subject_of<'a>(
        &'a self,
        person: &'a PrincipalId,
    ) -> PortFuture<'a, HostedSubject, HostedPeopleError>;

    fn record<'a>(
        &'a self,
        issuer: &'a str,
        request: &'a ProviderRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError>;
}
