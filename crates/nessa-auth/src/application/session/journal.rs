use super::{AuthenticatedSession, GuestSession};
use crate::{
    application::ports::PortFuture,
    domain::{pairing::DeviceKey, CredentialId, GroupId, OrganizationId, PrincipalId},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    Person,
    App,
    Guest,
    Visitor,
}

impl SessionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::App => "app",
            Self::Guest => "guest",
            Self::Visitor => "visitor",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEnd {
    Closed,
    Expired,
    Replaced,
    Unlinked,
    HungUp,
    RefreshRefused,
    OfferWithdrawn,
    HomeLeft,
    SharingOff,
    ViewAged,
    SubjectGone,
    Restart,
}

impl SessionEnd {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Expired => "expired",
            Self::Replaced => "replaced",
            Self::Unlinked => "unlinked",
            Self::HungUp => "hung_up",
            Self::RefreshRefused => "refresh_refused",
            Self::OfferWithdrawn => "offer_withdrawn",
            Self::HomeLeft => "home_left",
            Self::SharingOff => "sharing_off",
            Self::ViewAged => "view_aged",
            Self::SubjectGone => "subject_gone",
            Self::Restart => "restart",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    Entered,
    Refreshed,
    Ended(SessionEnd),
    Refused(&'static str),
    Allowed,
    Denied,
    Vouched,
    VouchRefused(&'static str),
    RosterStarted,
}

impl SessionEvent {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Entered => "entered",
            Self::Refreshed => "refreshed",
            Self::Ended(_) => "ended",
            Self::Refused(_) => "refused",
            Self::Allowed => "allowed",
            Self::Denied => "denied",
            Self::Vouched => "vouched",
            Self::VouchRefused(_) => "vouch_refused",
            Self::RosterStarted => "roster_started",
        }
    }

    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::Ended(end) => Some(end.as_str()),
            Self::Refused(code) | Self::VouchRefused(code) => Some(code),
            Self::Entered
            | Self::Refreshed
            | Self::Allowed
            | Self::Denied
            | Self::Vouched
            | Self::RosterStarted => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestRecordFacts {
    pub person: PrincipalId,
    pub guest_key: DeviceKey,
    pub groups: Vec<GroupId>,
    pub registry_revision: u64,
    pub until_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisitorRecordFacts {
    pub signer: OrganizationId,
    pub person: PrincipalId,
    pub window_key: DeviceKey,
    pub enterprise: String,
    pub statement_view_revision: u64,
    pub registry_revision: u64,
    pub b_view_revision: u64,
    pub subject: String,
    pub dialed_revision: u64,
    pub rule: Option<&'static str>,
    pub until_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppRecordFacts {
    pub acts_for: PrincipalId,
    pub target: Option<String>,
    pub asked_by: Option<AgentAsk>,
}

/// The chat whose agent asked for the app's call, and the tool it used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentAsk {
    pub chat: String,
    pub tool: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRecord {
    pub event: SessionEvent,
    pub kind: SessionKind,
    pub session: String,
    pub credential: Option<CredentialId>,
    pub principal: Option<PrincipalId>,
    pub organization: Option<OrganizationId>,
    pub initiator: Option<PrincipalId>,
    pub method: Option<String>,
    pub guest: Option<GuestRecordFacts>,
    pub visitor: Option<VisitorRecordFacts>,
    pub bridge: Option<DeviceKey>,
    pub app: Option<AppRecordFacts>,
}

impl SessionRecord {
    pub fn of(
        event: SessionEvent,
        kind: SessionKind,
        session: &str,
        identity: &AuthenticatedSession,
    ) -> Self {
        let context = identity.context();
        Self {
            event,
            kind,
            session: session.to_owned(),
            credential: Some(context.credential_id().clone()),
            principal: Some(context.principal_id().clone()),
            organization: Some(context.organization_id().clone()),
            initiator: None,
            method: None,
            guest: None,
            visitor: None,
            bridge: None,
            app: None,
        }
    }

    pub fn of_guest(event: SessionEvent, session: &GuestSession) -> Self {
        let facts = session.facts();
        let credential = session.identity().context().credential_id();
        Self {
            guest: Some(GuestRecordFacts {
                person: facts.person().clone(),
                guest_key: *session.guest_key(),
                groups: facts.groups().to_vec(),
                registry_revision: facts.registry_revision(),
                until_ms: facts.until_ms(),
            }),
            organization: Some(facts.organization().clone()),
            ..Self::of(
                event,
                SessionKind::Guest,
                credential.as_str(),
                session.identity(),
            )
        }
    }

    pub fn denied(
        kind: SessionKind,
        session: &str,
        identity: &AuthenticatedSession,
        method: &str,
    ) -> Self {
        Self {
            method: Some(method.to_owned()),
            ..Self::of(SessionEvent::Denied, kind, session, identity)
        }
    }
}

pub trait SessionJournal: Send + Sync {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()>;
}
