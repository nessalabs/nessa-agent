use super::AuthenticatedSession;
use crate::{
    application::{
        org_link::OrgLinks,
        ports::{AccessError, Clock},
    },
    domain::{
        org_statement::{
            accept_guest_session, GuestSessionFacts, StatementRefusal, VerifiedStatement,
        },
        pairing::DeviceKey,
        AudienceId, AuthContext, CredentialId, MembershipId, OrganizationId, PrincipalId,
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

pub struct EnterGuestSession<'a> {
    pub links: &'a dyn OrgLinks,
    pub clock: &'a dyn Clock,
    pub this_gateway: &'a DeviceKey,
    pub organization: &'a OrganizationId,
    pub audience: &'a AudienceId,
}

impl EnterGuestSession<'_> {
    pub async fn execute(
        &self,
        statement: &VerifiedStatement,
        proved_key: &DeviceKey,
        held: Option<&GuestSession>,
    ) -> Result<GuestSession, GuestRefusal> {
        let link = self.links.current().await?.ok_or(GuestRefusal::NotLinked)?;
        if held.is_some_and(|held| held.guest_key != *proved_key) {
            return Err(GuestRefusal::Statement(StatementRefusal::OtherKey));
        }
        let facts = accept_guest_session(
            statement,
            &link.trust(),
            self.this_gateway,
            proved_key,
            held.map(GuestSession::facts),
            self.clock.unix_milliseconds(),
        )
        .map_err(GuestRefusal::Statement)?;
        let principal = facts
            .principal()
            .and_then(|id| PrincipalId::new(id).ok())
            .ok_or(GuestRefusal::Statement(StatementRefusal::Malformed))?;
        let context = AuthContext::new(
            principal.clone(),
            self.organization.clone(),
            MembershipId::new(principal.as_str()).map_err(|_| GuestRefusal::Unavailable)?,
            CredentialId::new(format!("{GUEST_CREDENTIAL_PREFIX}{}", proved_key.hex()))
                .map_err(|_| GuestRefusal::Unavailable)?,
            self.audience.clone(),
        );
        Ok(GuestSession {
            identity: AuthenticatedSession {
                context,
                expires_at: Some(facts.until_ms() / 1000),
                auth_revision: facts.registry_revision(),
            },
            facts,
            guest_key: *proved_key,
        })
    }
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
