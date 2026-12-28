use super::{DeviceKey, GroupId, OrganizationId, PrincipalId, PEER_PRINCIPAL_PREFIX};

pub const SIGNATURE_BYTES: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum SignerError {
    Unavailable,
    TooLarge,
}

pub trait StatementSigner: Send + Sync {
    fn public_key(&self) -> DeviceKey;
    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; SIGNATURE_BYTES], SignerError>;
}

pub const MAX_SESSION_LIFE_MS: u64 = 5 * 60 * 1000;
pub const MAX_REGISTRATION_LIFE_MS: u64 = 30 * 24 * 60 * 60 * 1000;
pub const MAX_CALL_LIFE_MS: u64 = 60 * 1000;
pub const CALL_CLAIM_BYTES: usize = 32;
pub const CLOCK_SKEW_MS: u64 = 30 * 1000;
pub const MAX_STATEMENT_GROUPS: usize = 256;
pub const MAX_ORG_KEYS: usize = 4;
pub const MAX_STATEMENT_BYTES: usize = 16 * 1024;
pub const MAX_STATEMENT_GROUP_BYTES: usize = 8 * 1024;
pub const ORG_SUBJECT_PREFIX: &str = "org:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementKind {
    GatewayRegistration,
    GuestSession,
    KeyRotation,
    EnterpriseCall,
    VisitorSession,
}

impl StatementKind {
    pub const ALL: [Self; 5] = [
        Self::GatewayRegistration,
        Self::GuestSession,
        Self::KeyRotation,
        Self::EnterpriseCall,
        Self::VisitorSession,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GatewayRegistration => "gateway-registration",
            Self::GuestSession => "guest-session",
            Self::KeyRotation => "key-rotation",
            Self::EnterpriseCall => "enterprise-call",
            Self::VisitorSession => "visitor-session",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }

    pub const fn max_life_ms(self) -> u64 {
        match self {
            Self::GuestSession | Self::VisitorSession => MAX_SESSION_LIFE_MS,
            Self::EnterpriseCall => MAX_CALL_LIFE_MS,
            Self::GatewayRegistration | Self::KeyRotation => MAX_REGISTRATION_LIFE_MS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatementBody {
    GatewayRegistration {
        gateway_key: DeviceKey,
        owner: PrincipalId,
    },
    GuestSession {
        person: PrincipalId,
        guest_key: DeviceKey,
        gateway_key: DeviceKey,
        groups: Vec<GroupId>,
        registry_revision: u64,
    },
    KeyRotation {
        keys: Vec<DeviceKey>,
    },
    EnterpriseCall {
        claim: [u8; CALL_CLAIM_BYTES],
    },
    VisitorSession {
        person: PrincipalId,
        window_key: DeviceKey,
        toward: OrganizationId,
        enterprise: String,
        view_revision: u64,
        registry_revision: u64,
        groups: Vec<GroupId>,
    },
}

impl StatementBody {
    pub const fn kind(&self) -> StatementKind {
        match self {
            Self::GatewayRegistration { .. } => StatementKind::GatewayRegistration,
            Self::GuestSession { .. } => StatementKind::GuestSession,
            Self::KeyRotation { .. } => StatementKind::KeyRotation,
            Self::EnterpriseCall { .. } => StatementKind::EnterpriseCall,
            Self::VisitorSession { .. } => StatementKind::VisitorSession,
        }
    }
}

pub fn statement_current(
    issued_at_ms: u64,
    until_ms: u64,
    now_ms: u64,
) -> Result<(), StatementRefusal> {
    if now_ms.saturating_add(CLOCK_SKEW_MS) < issued_at_ms {
        return Err(StatementRefusal::NotYetValid);
    }
    if now_ms >= until_ms {
        return Err(StatementRefusal::Expired);
    }
    Ok(())
}

pub fn statement_newer(next: (u64, u64), held: (u64, u64)) -> bool {
    next > held
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgStatement {
    organization: OrganizationId,
    signer: DeviceKey,
    issued_at_ms: u64,
    until_ms: u64,
    body: StatementBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementRefusal {
    Malformed,
    BadSignature,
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
            Self::BadSignature => "statement_bad_signature",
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

fn plain_id(id: &str) -> bool {
    !id.starts_with(ORG_SUBJECT_PREFIX) && !id.starts_with(PEER_PRINCIPAL_PREFIX)
}

fn qualifies(organization: &OrganizationId, id: &str) -> bool {
    plain_id(id)
        && !organization.as_str().contains('/')
        && ORG_SUBJECT_PREFIX.len() + organization.as_str().len() + 1 + id.len()
            <= super::MAX_IDENTIFIER_BYTES
}

fn escaped_bytes(id: &str) -> usize {
    id.len() + id.bytes().filter(|b| matches!(b, b'"' | b'\\')).count()
}

fn groups_fit(groups: &[GroupId]) -> bool {
    groups.len() <= MAX_STATEMENT_GROUPS
        && groups
            .iter()
            .map(|group| escaped_bytes(group.as_str()))
            .sum::<usize>()
            <= MAX_STATEMENT_GROUP_BYTES
}

impl OrgStatement {
    pub fn new(
        organization: OrganizationId,
        signer: DeviceKey,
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
        if organization.as_str().contains('/') {
            return Err(StatementRefusal::Malformed);
        }
        let plain = match &body {
            StatementBody::GatewayRegistration { owner, .. } => plain_id(owner.as_str()),
            StatementBody::GuestSession { person, groups, .. } => {
                groups_fit(groups)
                    && qualifies(&organization, person.as_str())
                    && groups
                        .iter()
                        .all(|group| qualifies(&organization, group.as_str()))
            }
            StatementBody::KeyRotation { keys } => !keys.is_empty() && keys.len() <= MAX_ORG_KEYS,
            StatementBody::EnterpriseCall { .. } => true,
            StatementBody::VisitorSession {
                person,
                toward,
                enterprise,
                groups,
                ..
            } => {
                groups_fit(groups)
                    && qualifies(&organization, person.as_str())
                    && groups
                        .iter()
                        .all(|group| qualifies(&organization, group.as_str()))
                    && !toward.as_str().contains('/')
                    && !enterprise.is_empty()
                    && enterprise.len() <= super::MAX_IDENTIFIER_BYTES
            }
        };
        if !plain {
            return Err(StatementRefusal::Malformed);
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

    pub const fn signer(&self) -> &DeviceKey {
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

    pub fn current(&self, now_ms: u64) -> Result<(), StatementRefusal> {
        statement_current(self.issued_at_ms, self.until_ms, now_ms)
    }

    pub fn signed_for(&self, link: &OrgTrust<'_>) -> bool {
        self.trusted_by(link).is_ok()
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStatement {
    statement: OrgStatement,
    sealed: String,
}

impl VerifiedStatement {
    pub(crate) fn signature_checked(statement: OrgStatement, sealed: String) -> Self {
        Self { statement, sealed }
    }

    pub const fn statement(&self) -> &OrgStatement {
        &self.statement
    }

    pub fn sealed(&self) -> &str {
        &self.sealed
    }

    pub const fn registered_owner(&self) -> Option<&PrincipalId> {
        match self.statement.body() {
            StatementBody::GatewayRegistration { owner, .. } => Some(owner),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OrgTrust<'a> {
    pub organization: &'a OrganizationId,
    pub keys: &'a [DeviceKey],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestSessionFacts {
    organization: OrganizationId,
    person: PrincipalId,
    groups: Vec<GroupId>,
    registry_revision: u64,
    issued_at_ms: u64,
    until_ms: u64,
}

impl GuestSessionFacts {
    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn person(&self) -> &PrincipalId {
        &self.person
    }

    pub fn groups(&self) -> &[GroupId] {
        &self.groups
    }

    pub const fn registry_revision(&self) -> u64 {
        self.registry_revision
    }

    pub const fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }

    pub const fn until_ms(&self) -> u64 {
        self.until_ms
    }

    pub fn newer_than(&self, held: &Self) -> bool {
        statement_newer(
            (self.registry_revision, self.issued_at_ms),
            (held.registry_revision, held.issued_at_ms),
        )
    }

    pub fn principal(&self) -> Option<String> {
        org_qualified(&self.organization, self.person.as_str())
    }

    pub fn qualified_groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .filter_map(|group| org_qualified(&self.organization, group.as_str()))
            .collect()
    }
}

pub fn accept_guest_session(
    verified: &VerifiedStatement,
    trust: &OrgTrust<'_>,
    this_gateway: &DeviceKey,
    proved_key: &DeviceKey,
    held: Option<&GuestSessionFacts>,
    now_ms: u64,
) -> Result<GuestSessionFacts, StatementRefusal> {
    let statement = verified.statement();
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

pub fn accept_guest_dial(
    verified: &VerifiedStatement,
    trust: &OrgTrust<'_>,
    gateway: &DeviceKey,
    guest_key: &DeviceKey,
    person: &PrincipalId,
    now_ms: u64,
) -> Result<GuestSessionFacts, StatementRefusal> {
    let facts = accept_guest_session(verified, trust, gateway, guest_key, None, now_ms)?;
    if &facts.person != person {
        return Err(StatementRefusal::OtherKey);
    }
    Ok(facts)
}

fn newer(statement: &OrgStatement, held_issued_at_ms: Option<u64>) -> Result<(), StatementRefusal> {
    match held_issued_at_ms {
        Some(held) if statement.issued_at_ms() <= held => Err(StatementRefusal::Older),
        _ => Ok(()),
    }
}

pub fn accept_registration(
    verified: &VerifiedStatement,
    trust: &OrgTrust<'_>,
    this_gateway: &DeviceKey,
    held_issued_at_ms: Option<u64>,
    now_ms: u64,
) -> Result<PrincipalId, StatementRefusal> {
    let statement = verified.statement();
    let StatementBody::GatewayRegistration { gateway_key, owner } = statement.body() else {
        return Err(StatementRefusal::WrongKind);
    };
    statement.trusted_by(trust)?;
    if gateway_key != this_gateway {
        return Err(StatementRefusal::OtherGateway);
    }
    statement.current(now_ms)?;
    newer(statement, held_issued_at_ms)?;
    Ok(owner.clone())
}

pub fn accept_rotation(
    verified: &VerifiedStatement,
    trust: &OrgTrust<'_>,
    held_issued_at_ms: u64,
    now_ms: u64,
) -> Result<Vec<DeviceKey>, StatementRefusal> {
    let statement = verified.statement();
    let StatementBody::KeyRotation { keys } = statement.body() else {
        return Err(StatementRefusal::WrongKind);
    };
    statement.trusted_by(trust)?;
    statement.current(now_ms)?;
    newer(statement, Some(held_issued_at_ms))?;
    Ok(keys.clone())
}

pub fn accept_enterprise_call(
    verified: &VerifiedStatement,
    trust: &OrgTrust<'_>,
    now_ms: u64,
) -> Result<[u8; CALL_CLAIM_BYTES], StatementRefusal> {
    let statement = verified.statement();
    let StatementBody::EnterpriseCall { claim } = statement.body() else {
        return Err(StatementRefusal::WrongKind);
    };
    statement.trusted_by(trust)?;
    statement.current(now_ms)?;
    Ok(*claim)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisitorSessionProof {
    organization: OrganizationId,
    person: PrincipalId,
    window_key: DeviceKey,
    toward: OrganizationId,
    enterprise: String,
    view_revision: u64,
    registry_revision: u64,
    groups: Vec<GroupId>,
    issued_at_ms: u64,
    until_ms: u64,
}

impl VisitorSessionProof {
    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn person(&self) -> &PrincipalId {
        &self.person
    }

    pub const fn window_key(&self) -> &DeviceKey {
        &self.window_key
    }

    pub fn toward(&self) -> &OrganizationId {
        &self.toward
    }

    pub fn enterprise(&self) -> &str {
        &self.enterprise
    }

    pub const fn view_revision(&self) -> u64 {
        self.view_revision
    }

    pub const fn registry_revision(&self) -> u64 {
        self.registry_revision
    }

    pub fn groups(&self) -> &[GroupId] {
        &self.groups
    }

    pub const fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }

    pub const fn until_ms(&self) -> u64 {
        self.until_ms
    }

    pub fn principal(&self) -> Option<String> {
        org_qualified(&self.organization, self.person.as_str())
    }
}

pub fn open_visitor(
    verified: &VerifiedStatement,
    keys: &[DeviceKey],
    proved_key: &DeviceKey,
) -> Result<VisitorSessionProof, StatementRefusal> {
    let statement = verified.statement();
    let StatementBody::VisitorSession {
        person,
        window_key,
        toward,
        enterprise,
        view_revision,
        registry_revision,
        groups,
    } = statement.body()
    else {
        return Err(StatementRefusal::WrongKind);
    };
    if !keys.contains(statement.signer()) {
        return Err(StatementRefusal::UnknownSigner);
    }
    if window_key != proved_key {
        return Err(StatementRefusal::OtherKey);
    }
    Ok(VisitorSessionProof {
        organization: statement.organization().clone(),
        person: person.clone(),
        window_key: *window_key,
        toward: toward.clone(),
        enterprise: enterprise.clone(),
        view_revision: *view_revision,
        registry_revision: *registry_revision,
        groups: groups.clone(),
        issued_at_ms: statement.issued_at_ms(),
        until_ms: statement.until_ms(),
    })
}

pub fn org_qualified(organization: &OrganizationId, id: &str) -> Option<String> {
    qualifies(organization, id)
        .then(|| format!("{ORG_SUBJECT_PREFIX}{}/{id}", organization.as_str()))
}

pub fn is_org_qualified(id: &str) -> bool {
    id.starts_with(ORG_SUBJECT_PREFIX)
}

pub fn org_of_qualified(id: &str) -> Option<&str> {
    split_org_qualified(id).map(|(org, _)| org)
}

pub fn split_org_qualified(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(ORG_SUBJECT_PREFIX)?.split_once('/')
}

#[cfg(test)]
#[path = "org_statement_tests.rs"]
mod tests;
