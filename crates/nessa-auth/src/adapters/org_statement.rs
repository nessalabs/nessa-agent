use super::pairing::verify_org_statement;
use crate::domain::lower_hex;
use crate::domain::{
    org_statement::{
        OrgStatement, StatementBody, StatementKind, StatementRefusal, VerifiedStatement,
        CALL_CLAIM_BYTES, MAX_STATEMENT_BYTES,
    },
    pairing::DeviceKey,
    GroupId, OrganizationId, PrincipalId,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};

const SIGNATURE_BYTES: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum SignerError {
    Unavailable,
    TooLarge,
}

pub trait StatementSigner: Send + Sync {
    fn public_key(&self) -> DeviceKey;
    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; SIGNATURE_BYTES], SignerError>;
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    v: u8,
    kind: String,
    organization: String,
    signer: String,
    issued_at_ms: u64,
    until_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gateway_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guest_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    groups: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    registry_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keys: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    toward: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enterprise: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view_revision: Option<u64>,
}

fn payload(statement: &OrgStatement) -> Payload {
    let mut out = Payload {
        v: 1,
        kind: statement.kind().as_str().to_owned(),
        organization: statement.organization().as_str().to_owned(),
        signer: statement.signer().hex(),
        issued_at_ms: statement.issued_at_ms(),
        until_ms: statement.until_ms(),
        gateway_key: None,
        owner: None,
        person: None,
        guest_key: None,
        groups: None,
        registry_revision: None,
        keys: None,
        claim: None,
        window_key: None,
        toward: None,
        enterprise: None,
        view_revision: None,
    };
    match statement.body() {
        StatementBody::GatewayRegistration { gateway_key, owner } => {
            out.gateway_key = Some(gateway_key.hex());
            out.owner = Some(owner.as_str().to_owned());
        }
        StatementBody::GuestSession {
            person,
            guest_key,
            gateway_key,
            groups,
            registry_revision,
        } => {
            out.person = Some(person.as_str().to_owned());
            out.guest_key = Some(guest_key.hex());
            out.gateway_key = Some(gateway_key.hex());
            out.groups = Some(
                groups
                    .iter()
                    .map(|group| group.as_str().to_owned())
                    .collect(),
            );
            out.registry_revision = Some(*registry_revision);
        }
        StatementBody::KeyRotation { keys } => {
            out.keys = Some(keys.iter().map(DeviceKey::hex).collect());
        }
        StatementBody::EnterpriseCall { claim } => {
            out.claim = Some(claim_hex(claim));
        }
        StatementBody::VisitorSession {
            person,
            window_key,
            toward,
            enterprise,
            view_revision,
            registry_revision,
            groups,
        } => {
            out.person = Some(person.as_str().to_owned());
            out.window_key = Some(window_key.hex());
            out.toward = Some(toward.as_str().to_owned());
            out.enterprise = Some(enterprise.clone());
            out.view_revision = Some(*view_revision);
            out.registry_revision = Some(*registry_revision);
            out.groups = Some(
                groups
                    .iter()
                    .map(|group| group.as_str().to_owned())
                    .collect(),
            );
        }
    }
    out
}

fn key(text: Option<String>) -> Result<DeviceKey, StatementRefusal> {
    text.as_deref()
        .and_then(DeviceKey::from_hex)
        .ok_or(StatementRefusal::Malformed)
}

fn principal(text: Option<String>) -> Result<PrincipalId, StatementRefusal> {
    text.and_then(|id| PrincipalId::new(id).ok())
        .ok_or(StatementRefusal::Malformed)
}

fn claim_hex(claim: &[u8; CALL_CLAIM_BYTES]) -> String {
    lower_hex::encode(claim)
}

fn claim(text: Option<String>) -> Result<[u8; CALL_CLAIM_BYTES], StatementRefusal> {
    text.as_deref()
        .and_then(lower_hex::decode)
        .ok_or(StatementRefusal::Malformed)
}

fn statement(payload: Payload) -> Result<OrgStatement, StatementRefusal> {
    if payload.v != 1 {
        return Err(StatementRefusal::Malformed);
    }
    let kind = StatementKind::parse(&payload.kind).ok_or(StatementRefusal::Malformed)?;
    let body = match kind {
        StatementKind::GatewayRegistration => StatementBody::GatewayRegistration {
            gateway_key: key(payload.gateway_key)?,
            owner: principal(payload.owner)?,
        },
        StatementKind::GuestSession => StatementBody::GuestSession {
            person: principal(payload.person)?,
            guest_key: key(payload.guest_key)?,
            gateway_key: key(payload.gateway_key)?,
            groups: payload
                .groups
                .ok_or(StatementRefusal::Malformed)?
                .into_iter()
                .map(|id| GroupId::new(id).map_err(|_| StatementRefusal::Malformed))
                .collect::<Result<_, _>>()?,
            registry_revision: payload
                .registry_revision
                .ok_or(StatementRefusal::Malformed)?,
        },
        StatementKind::KeyRotation => StatementBody::KeyRotation {
            keys: payload
                .keys
                .ok_or(StatementRefusal::Malformed)?
                .iter()
                .map(|text| DeviceKey::from_hex(text).ok_or(StatementRefusal::Malformed))
                .collect::<Result<_, _>>()?,
        },
        StatementKind::EnterpriseCall => StatementBody::EnterpriseCall {
            claim: claim(payload.claim)?,
        },
        StatementKind::VisitorSession => StatementBody::VisitorSession {
            person: principal(payload.person)?,
            window_key: key(payload.window_key)?,
            toward: OrganizationId::new(payload.toward.ok_or(StatementRefusal::Malformed)?)
                .map_err(|_| StatementRefusal::Malformed)?,
            enterprise: payload.enterprise.ok_or(StatementRefusal::Malformed)?,
            view_revision: payload.view_revision.ok_or(StatementRefusal::Malformed)?,
            registry_revision: payload
                .registry_revision
                .ok_or(StatementRefusal::Malformed)?,
            groups: payload
                .groups
                .ok_or(StatementRefusal::Malformed)?
                .into_iter()
                .map(|id| GroupId::new(id).map_err(|_| StatementRefusal::Malformed))
                .collect::<Result<_, _>>()?,
        },
    };
    OrgStatement::new(
        OrganizationId::new(payload.organization).map_err(|_| StatementRefusal::Malformed)?,
        DeviceKey::from_hex(&payload.signer).ok_or(StatementRefusal::Malformed)?,
        payload.issued_at_ms,
        payload.until_ms,
        body,
    )
}

pub fn seal(statement: &OrgStatement, signer: &dyn StatementSigner) -> Result<String, SignerError> {
    if &signer.public_key() != statement.signer() {
        return Err(SignerError::Unavailable);
    }
    let body = serde_json::to_vec(&payload(statement)).map_err(|_| SignerError::Unavailable)?;
    let signature = signer.sign(statement.kind(), &body)?;
    let sealed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(&body),
        URL_SAFE_NO_PAD.encode(signature)
    );
    if sealed.len() > MAX_STATEMENT_BYTES {
        return Err(SignerError::TooLarge);
    }
    Ok(sealed)
}

pub fn open(sealed: &str) -> Result<VerifiedStatement, StatementRefusal> {
    if sealed.len() > MAX_STATEMENT_BYTES {
        return Err(StatementRefusal::Malformed);
    }
    let (body, signature) = sealed.split_once('.').ok_or(StatementRefusal::Malformed)?;
    let body = URL_SAFE_NO_PAD
        .decode(body)
        .map_err(|_| StatementRefusal::Malformed)?;
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| StatementRefusal::Malformed)?;
    let signature: [u8; SIGNATURE_BYTES] = signature
        .try_into()
        .map_err(|_| StatementRefusal::Malformed)?;
    let parsed: Payload = serde_json::from_slice(&body).map_err(|_| StatementRefusal::Malformed)?;
    let statement = statement(parsed)?;
    if !verify_org_statement(
        statement.signer().bytes(),
        statement.kind(),
        &body,
        &signature,
    ) {
        return Err(StatementRefusal::BadSignature);
    }
    Ok(VerifiedStatement::signature_checked(
        statement,
        sealed.to_owned(),
    ))
}

#[cfg(test)]
#[path = "org_statement_tests.rs"]
mod tests;
