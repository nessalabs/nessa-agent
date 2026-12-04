use super::AuthenticatedSession;
use crate::{
    application::{
        org_link::OrgLinks,
        ports::{AccessError, Clock, PortFuture},
    },
    domain::{
        org_statement::{
            accept_guest_session, GuestSessionFacts, StatementBody, StatementRefusal,
            VerifiedStatement,
        },
        pairing::DeviceKey,
        AudienceId, AuthContext, CredentialId, GroupId, MembershipId, OrganizationId, PrincipalId,
    },
};

pub const GUEST_CREDENTIAL_PREFIX: &str = "guest:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestSession {
    identity: AuthenticatedSession,
    facts: GuestSessionFacts,
    guest_key: DeviceKey,
}

impl GuestSession {
    pub fn identity(&self) -> &AuthenticatedSession {
        &self.identity
    }

    pub fn facts(&self) -> &GuestSessionFacts {
        &self.facts
    }

    pub fn guest_key(&self) -> &DeviceKey {
        &self.guest_key
    }

    pub fn principal(&self) -> &PrincipalId {
        self.identity.context().principal_id()
    }

    pub const fn until_ms(&self) -> u64 {
        self.facts.until_ms()
    }

    pub(crate) fn bound_to(mut self, credential: CredentialId) -> Self {
        self.identity.context = AuthContext::new(
            self.identity.context.principal_id().clone(),
            self.identity.context.organization_id().clone(),
            self.identity.context.membership_id().clone(),
            credential,
            self.identity.context.audience_id().clone(),
        );
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestRefusal {
    NotLinked,
    Statement(StatementRefusal),
    Unavailable,
}

impl From<AccessError> for GuestRefusal {
    fn from(_: AccessError) -> Self {
        Self::Unavailable
    }
}

#[derive(Clone, Copy)]
pub enum GuestEntry<'a> {
    New(&'a CredentialId),
    Refresh(&'a GuestSession),
}

impl<'a> GuestEntry<'a> {
    fn held(self) -> Option<&'a GuestSession> {
        match self {
            Self::New(_) => None,
            Self::Refresh(held) => Some(held),
        }
    }

    fn session(&self) -> &CredentialId {
        match self {
            Self::New(session) => session,
            Self::Refresh(held) => held.identity.context().credential_id(),
        }
    }
}

pub struct EnterGuestSession<'a> {
    pub links: &'a dyn OrgLinks,
    pub clock: &'a dyn Clock,
    pub this_gateway: &'a DeviceKey,
    pub organization: &'a OrganizationId,
    pub audience: &'a AudienceId,
    pub audit: &'a dyn GuestSessionAudit,
    pub held: &'a dyn HeldGuests,
}

impl EnterGuestSession<'_> {
    pub async fn execute(
        &self,
        statement: &VerifiedStatement,
        proved_key: &DeviceKey,
        entry: GuestEntry<'_>,
    ) -> Result<GuestSession, GuestRefusal> {
        let held = entry.held();
        let link = self.links.current().await?.ok_or(GuestRefusal::NotLinked)?;
        if held.is_some_and(|held| held.guest_key != *proved_key) {
            return Err(GuestRefusal::Statement(StatementRefusal::OtherKey));
        }
        let facts = match accept_guest_session(
            statement,
            &link.trust(),
            self.this_gateway,
            proved_key,
            held.map(GuestSession::facts),
            self.clock.unix_milliseconds(),
        ) {
            Ok(facts) => facts,
            Err(refusal) => {
                if let Some(record) = refused(statement, &link, entry.session(), refusal) {
                    self.audit.record(record).await?;
                }
                return Err(GuestRefusal::Statement(refusal));
            }
        };
        let principal = facts
            .principal()
            .and_then(|id| PrincipalId::new(id).ok())
            .ok_or(GuestRefusal::Statement(StatementRefusal::Malformed))?;
        if held.is_none()
            && self
                .held
                .held_facts(&principal)
                .is_some_and(|newest| newest.newer_than(&facts))
        {
            if let Some(record) =
                refused(statement, &link, entry.session(), StatementRefusal::Older)
            {
                self.audit.record(record).await?;
            }
            return Err(GuestRefusal::Statement(StatementRefusal::Older));
        }
        let context = AuthContext::new(
            principal.clone(),
            self.organization.clone(),
            MembershipId::new(principal.as_str()).map_err(|_| GuestRefusal::Unavailable)?,
            entry.session().clone(),
            self.audience.clone(),
        );
        let session = GuestSession {
            identity: AuthenticatedSession {
                context,
                expires_at: Some(facts.until_ms().div_ceil(1000)),
                auth_revision: facts.registry_revision(),
            },
            facts,
            guest_key: *proved_key,
        };
        let event = if held.is_some() {
            GuestSessionEvent::Refreshed
        } else {
            GuestSessionEvent::Entered
        };
        self.audit
            .record(GuestSessionRecord::of(event, &session))
            .await?;
        Ok(session)
    }
}

fn refused(
    statement: &VerifiedStatement,
    link: &crate::application::org_link::OrgLink,
    session: &CredentialId,
    refusal: StatementRefusal,
) -> Option<GuestSessionRecord> {
    let statement = statement.statement();
    let StatementBody::GuestSession {
        person,
        guest_key,
        groups,
        registry_revision,
        ..
    } = statement.body()
    else {
        return None;
    };
    statement
        .signed_for(&link.trust())
        .then(|| GuestSessionRecord {
            event: GuestSessionEvent::Refused(refusal),
            session: session.clone(),
            organization: statement.organization().clone(),
            person: person.clone(),
            guest_key: *guest_key,
            groups: groups.clone(),
            registry_revision: *registry_revision,
            until_ms: statement.until_ms(),
            initiator: None,
        })
}

#[cfg(test)]
#[path = "guest_tests.rs"]
mod tests;

pub struct GuestCallFacts<'a> {
    pub guest: &'a str,
    pub method: &'a str,
    pub active: bool,
}

pub trait GuestCallPolicy: Send + Sync {
    fn admits(&self, facts: &GuestCallFacts<'_>) -> Result<bool, AccessError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestSessionEnd {
    Closed,
    Expired,
    Replaced,
    Unlinked,
}

impl GuestSessionEnd {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Expired => "expired",
            Self::Replaced => "replaced",
            Self::Unlinked => "unlinked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestSessionEvent {
    Entered,
    Refreshed,
    Ended(GuestSessionEnd),
    Refused(StatementRefusal),
}

impl GuestSessionEvent {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Entered => "entered",
            Self::Refreshed => "refreshed",
            Self::Ended(_) => "ended",
            Self::Refused(_) => "refused",
        }
    }

    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::Ended(end) => Some(end.as_str()),
            Self::Refused(refusal) => Some(refusal.as_str()),
            Self::Entered | Self::Refreshed => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestSessionRecord {
    pub event: GuestSessionEvent,
    pub session: CredentialId,
    pub organization: OrganizationId,
    pub person: PrincipalId,
    pub guest_key: DeviceKey,
    pub groups: Vec<GroupId>,
    pub registry_revision: u64,
    pub until_ms: u64,
    pub initiator: Option<PrincipalId>,
}

impl GuestSessionRecord {
    pub fn of(event: GuestSessionEvent, session: &GuestSession) -> Self {
        let facts = session.facts();
        Self {
            event,
            session: session.identity.context().credential_id().clone(),
            organization: facts.organization().clone(),
            person: facts.person().clone(),
            guest_key: session.guest_key,
            groups: facts.groups().to_vec(),
            registry_revision: facts.registry_revision(),
            until_ms: facts.until_ms(),
            initiator: None,
        }
    }
}

pub trait GuestSessionAudit: Send + Sync {
    fn record(&self, record: GuestSessionRecord) -> PortFuture<'_, ()>;
}

pub trait HeldGuests: Send + Sync {
    fn held_facts(&self, principal: &PrincipalId) -> Option<GuestSessionFacts>;
}
