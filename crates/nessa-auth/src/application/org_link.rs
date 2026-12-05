use super::ports::{AccessError, PortFuture};
use crate::domain::{
    org_statement::{
        accept_registration, OrgTrust, StatementRefusal, VerifiedStatement, MAX_ORG_KEYS,
    },
    pairing::DeviceKey,
    OrganizationId, PrincipalId,
};

pub const MAX_ORG_NAME_CHARS: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgLink {
    organization: OrganizationId,
    organization_name: String,
    keys: Vec<DeviceKey>,
    registration: String,
    registration_issued_at_ms: u64,
    registered_until_ms: u64,
    relay: Option<String>,
}

pub const MAX_RELAY_CHARS: usize = 512;

pub struct OrgLinkParts {
    pub organization: OrganizationId,
    pub organization_name: String,
    pub keys: Vec<DeviceKey>,
    pub registration: String,
    pub registration_issued_at_ms: u64,
    pub registered_until_ms: u64,
    pub relay: Option<String>,
}

impl OrgLink {
    pub fn restore(parts: OrgLinkParts) -> Option<Self> {
        let OrgLinkParts {
            organization,
            organization_name,
            keys,
            registration,
            registration_issued_at_ms,
            registered_until_ms,
            relay,
        } = parts;
        let relay_ok = relay.as_deref().is_none_or(|relay| {
            !relay.is_empty()
                && relay.len() <= MAX_RELAY_CHARS
                && !relay.chars().any(|c| c.is_control() || c.is_whitespace())
        });
        let named = !organization_name.trim().is_empty()
            && organization_name.chars().count() <= MAX_ORG_NAME_CHARS
            && !organization_name.chars().any(char::is_control);
        (named
            && relay_ok
            && !registration.is_empty()
            && !keys.is_empty()
            && keys.len() <= MAX_ORG_KEYS
            && registration_issued_at_ms < registered_until_ms)
            .then_some(Self {
                organization,
                organization_name,
                keys,
                registration,
                registration_issued_at_ms,
                registered_until_ms,
                relay,
            })
    }

    pub fn parts(&self) -> OrgLinkParts {
        OrgLinkParts {
            organization: self.organization.clone(),
            organization_name: self.organization_name.clone(),
            keys: self.keys.clone(),
            registration: self.registration.clone(),
            registration_issued_at_ms: self.registration_issued_at_ms,
            registered_until_ms: self.registered_until_ms,
            relay: self.relay.clone(),
        }
    }

    pub fn registration(&self) -> &str {
        &self.registration
    }

    pub fn relay(&self) -> Option<&str> {
        self.relay.as_deref()
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn organization_name(&self) -> &str {
        &self.organization_name
    }

    pub fn keys(&self) -> &[DeviceKey] {
        &self.keys
    }

    pub const fn registration_issued_at_ms(&self) -> u64 {
        self.registration_issued_at_ms
    }

    pub const fn registered_until_ms(&self) -> u64 {
        self.registered_until_ms
    }

    pub const fn renew_from_ms(&self) -> u64 {
        self.registration_issued_at_ms
            + (self.registered_until_ms - self.registration_issued_at_ms) / 2
    }

    pub fn trust(&self) -> OrgTrust<'_> {
        OrgTrust {
            organization: &self.organization,
            keys: &self.keys,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkRefusal {
    Malformed,
    OtherOrganization,
    OtherPerson,
    Changed,
    Statement(StatementRefusal),
}

#[derive(Clone, Copy)]
pub struct HeldLink<'a> {
    pub link: &'a OrgLink,
    pub owner: &'a PrincipalId,
}

pub fn may_hold(
    held: Option<HeldLink<'_>>,
    organization: &OrganizationId,
    person: &PrincipalId,
) -> Result<(), LinkRefusal> {
    match held {
        Some(held) if held.link.organization() != organization => {
            Err(LinkRefusal::OtherOrganization)
        }
        Some(held) if held.owner != person => Err(LinkRefusal::OtherPerson),
        _ => Ok(()),
    }
}

pub struct LinkOrg<'a> {
    pub this_gateway: &'a DeviceKey,
    pub now_ms: u64,
    pub renews: Option<u64>,
}

impl LinkOrg<'_> {
    pub fn execute(
        &self,
        organization: OrganizationId,
        organization_name: String,
        keys: Vec<DeviceKey>,
        registration: &VerifiedStatement,
        relay: Option<String>,
        held: Option<HeldLink<'_>>,
    ) -> Result<OrgLink, LinkRefusal> {
        let statement = registration.statement();
        let owner = registration
            .registered_owner()
            .ok_or(LinkRefusal::Statement(StatementRefusal::WrongKind))?;
        let link = OrgLink::restore(OrgLinkParts {
            organization,
            organization_name,
            keys,
            registration: registration.sealed().to_owned(),
            registration_issued_at_ms: statement.issued_at_ms(),
            registered_until_ms: statement.until_ms(),
            relay,
        })
        .ok_or(LinkRefusal::Malformed)?;
        if let Some(renews) = self.renews {
            if held.map(|held| held.link.registered_until_ms()) != Some(renews) {
                return Err(LinkRefusal::Changed);
            }
        }
        may_hold(held, &link.organization, owner)?;
        let held_issued_at_ms = held.map(|held| held.link.registration_issued_at_ms());
        accept_registration(
            registration,
            &link.trust(),
            self.this_gateway,
            held_issued_at_ms,
            self.now_ms,
        )
        .map_err(LinkRefusal::Statement)?;
        Ok(link)
    }
}

pub struct LinkUseFacts<'a> {
    pub caller: &'a PrincipalId,
    pub linked_by: &'a PrincipalId,
}

pub trait LinkUsePolicy: Send + Sync {
    fn admits(&self, facts: &LinkUseFacts<'_>) -> Result<bool, AccessError>;
}

pub trait OrgLinks: Send + Sync {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError>;
}

#[cfg(test)]
#[path = "org_link_tests.rs"]
mod tests;
