use super::{GroupId, OrganizationId, PrincipalId};

pub const KEY_BYTES: usize = 32;
pub const MAX_SESSION_LIFE_MS: u64 = 5 * 60 * 1000;
pub const MAX_REGISTRATION_LIFE_MS: u64 = 30 * 24 * 60 * 60 * 1000;
pub const CLOCK_SKEW_MS: u64 = 30 * 1000;
pub const MAX_STATEMENT_GROUPS: usize = 256;
pub const MAX_ORG_KEYS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PublicKey([u8; KEY_BYTES]);

impl PublicKey {
    pub const fn new(bytes: [u8; KEY_BYTES]) -> Self {
        Self(bytes)
    }

    pub const fn bytes(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    pub fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        if text.len() != KEY_BYTES * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut bytes = [0u8; KEY_BYTES];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
        }
        Some(Self(bytes))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementKind {
    GatewayRegistration,
    GuestSession,
    KeyRotation,
}

impl StatementKind {
    pub const ALL: [Self; 3] = [
        Self::GatewayRegistration,
        Self::GuestSession,
        Self::KeyRotation,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GatewayRegistration => "gateway-registration",
            Self::GuestSession => "guest-session",
            Self::KeyRotation => "key-rotation",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }

    pub const fn max_life_ms(self) -> u64 {
        match self {
            Self::GuestSession => MAX_SESSION_LIFE_MS,
            Self::GatewayRegistration | Self::KeyRotation => MAX_REGISTRATION_LIFE_MS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatementBody {
    GatewayRegistration {
        gateway_key: PublicKey,
        owner: PrincipalId,
    },
    GuestSession {
        person: PrincipalId,
        guest_key: PublicKey,
        gateway_key: PublicKey,
        groups: Vec<GroupId>,
        registry_revision: u64,
    },
    KeyRotation {
        keys: Vec<PublicKey>,
    },
}

impl StatementBody {
    pub const fn kind(&self) -> StatementKind {
        match self {
            Self::GatewayRegistration { .. } => StatementKind::GatewayRegistration,
            Self::GuestSession { .. } => StatementKind::GuestSession,
            Self::KeyRotation { .. } => StatementKind::KeyRotation,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgStatement {
    organization: OrganizationId,
    signer: PublicKey,
    issued_at_ms: u64,
    until_ms: u64,
    body: StatementBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementRefusal {
    Malformed,
    WrongKind,
    UnknownSigner,
    OtherOrganization,
    OtherGateway,
    OtherKey,
    NotYetValid,
    Expired,
    TooLong,
    Older,
}

impl StatementRefusal {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Malformed => "statement_malformed",
            Self::WrongKind => "statement_wrong_kind",
            Self::UnknownSigner => "statement_unknown_signer",
            Self::OtherOrganization => "statement_other_organization",
            Self::OtherGateway => "statement_other_gateway",
            Self::OtherKey => "statement_other_key",
            Self::NotYetValid => "statement_not_yet_valid",
            Self::Expired => "statement_expired",
            Self::TooLong => "statement_too_long",
            Self::Older => "statement_older",
        }
    }
}

impl OrgStatement {
    pub fn new(
        organization: OrganizationId,
        signer: PublicKey,
        issued_at_ms: u64,
        until_ms: u64,
        body: StatementBody,
    ) -> Result<Self, StatementRefusal> {
        if until_ms <= issued_at_ms {
            return Err(StatementRefusal::Malformed);
        }
        if until_ms - issued_at_ms > body.kind().max_life_ms() {
            return Err(StatementRefusal::TooLong);
        }
        match &body {
            StatementBody::GuestSession { groups, .. } if groups.len() > MAX_STATEMENT_GROUPS => {
                return Err(StatementRefusal::Malformed)
            }
            StatementBody::KeyRotation { keys } if keys.is_empty() || keys.len() > MAX_ORG_KEYS => {
                return Err(StatementRefusal::Malformed)
            }
            _ => {}
        }
        Ok(Self {
            organization,
            signer,
            issued_at_ms,
            until_ms,
            body,
        })
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub const fn signer(&self) -> &PublicKey {
        &self.signer
    }

    pub const fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }

    pub const fn until_ms(&self) -> u64 {
        self.until_ms
    }

    pub const fn body(&self) -> &StatementBody {
        &self.body
    }

    pub const fn kind(&self) -> StatementKind {
        self.body.kind()
    }

    fn current(&self, now_ms: u64) -> Result<(), StatementRefusal> {
        if now_ms.saturating_add(CLOCK_SKEW_MS) < self.issued_at_ms {
            return Err(StatementRefusal::NotYetValid);
        }
        if now_ms >= self.until_ms {
            return Err(StatementRefusal::Expired);
        }
        Ok(())
    }

    fn trusted_by(&self, link: &OrgTrust<'_>) -> Result<(), StatementRefusal> {
        if &self.organization != link.organization {
            return Err(StatementRefusal::OtherOrganization);
        }
        if !link.keys.contains(&self.signer) {
            return Err(StatementRefusal::UnknownSigner);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OrgTrust<'a> {
    pub organization: &'a OrganizationId,
    pub keys: &'a [PublicKey],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestSessionFacts {
    pub organization: OrganizationId,
    pub person: PrincipalId,
    pub groups: Vec<GroupId>,
    pub registry_revision: u64,
    pub issued_at_ms: u64,
    pub until_ms: u64,
}

impl GuestSessionFacts {
    pub fn newer_than(&self, held: &Self) -> bool {
        (self.registry_revision, self.issued_at_ms) > (held.registry_revision, held.issued_at_ms)
    }
}

pub fn accept_guest_session(
    statement: &OrgStatement,
    trust: &OrgTrust<'_>,
    this_gateway: &PublicKey,
    proved_key: &PublicKey,
    held: Option<&GuestSessionFacts>,
    now_ms: u64,
) -> Result<GuestSessionFacts, StatementRefusal> {
    let StatementBody::GuestSession {
        person,
        guest_key,
        gateway_key,
        groups,
        registry_revision,
    } = statement.body()
    else {
        return Err(StatementRefusal::WrongKind);
    };
    statement.trusted_by(trust)?;
    if gateway_key != this_gateway {
        return Err(StatementRefusal::OtherGateway);
    }
    if guest_key != proved_key {
        return Err(StatementRefusal::OtherKey);
    }
    statement.current(now_ms)?;
    let facts = GuestSessionFacts {
        organization: statement.organization().clone(),
        person: person.clone(),
        groups: groups.clone(),
        registry_revision: *registry_revision,
        issued_at_ms: statement.issued_at_ms(),
        until_ms: statement.until_ms(),
    };
    if let Some(held) = held {
        if held.person != facts.person || held.organization != facts.organization {
            return Err(StatementRefusal::OtherKey);
        }
        if !facts.newer_than(held) {
            return Err(StatementRefusal::Older);
        }
    }
    Ok(facts)
}

pub fn accept_registration(
    statement: &OrgStatement,
    trust: &OrgTrust<'_>,
    this_gateway: &PublicKey,
    now_ms: u64,
) -> Result<PrincipalId, StatementRefusal> {
    let StatementBody::GatewayRegistration { gateway_key, owner } = statement.body() else {
        return Err(StatementRefusal::WrongKind);
    };
    statement.trusted_by(trust)?;
    if gateway_key != this_gateway {
        return Err(StatementRefusal::OtherGateway);
    }
    statement.current(now_ms)?;
    Ok(owner.clone())
}

pub fn accept_rotation(
    statement: &OrgStatement,
    trust: &OrgTrust<'_>,
    now_ms: u64,
) -> Result<Vec<PublicKey>, StatementRefusal> {
    let StatementBody::KeyRotation { keys } = statement.body() else {
        return Err(StatementRefusal::WrongKind);
    };
    statement.trusted_by(trust)?;
    statement.current(now_ms)?;
    Ok(keys.clone())
}

pub const ORG_SUBJECT_PREFIX: &str = "org:";

pub fn org_qualified(organization: &OrganizationId, id: &str) -> String {
    format!("{ORG_SUBJECT_PREFIX}{}/{id}", organization.as_str())
}

pub fn is_org_qualified(id: &str) -> bool {
    id.starts_with(ORG_SUBJECT_PREFIX)
}

pub fn org_of_qualified(id: &str) -> Option<&str> {
    id.strip_prefix(ORG_SUBJECT_PREFIX)?
        .split_once('/')
        .map(|(org, _)| org)
}

#[cfg(test)]
#[path = "org_statement_tests.rs"]
mod tests;
