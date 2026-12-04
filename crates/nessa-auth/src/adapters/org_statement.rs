use crate::domain::{
    org_statement::{
        OrgStatement, PublicKey, StatementBody, StatementKind, StatementRefusal, KEY_BYTES,
    },
    GroupId, OrganizationId, PrincipalId,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};

pub const SIGNING_CONTEXT: &[u8] = b"nessa-org-statement-v1\0";
pub const MAX_STATEMENT_BYTES: usize = 16 * 1024;
const SIGNATURE_BYTES: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum SignerError {
    Unavailable,
}

pub trait StatementSigner: Send + Sync {
    fn public_key(&self) -> PublicKey;
    fn sign(
        &self,
        kind: StatementKind,
        message: &[u8],
    ) -> Result<[u8; SIGNATURE_BYTES], SignerError>;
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
            out.keys = Some(keys.iter().map(PublicKey::hex).collect());
        }
    }
    out
}

fn key(text: Option<String>) -> Result<PublicKey, StatementRefusal> {
    text.as_deref()
        .and_then(PublicKey::from_hex)
        .ok_or(StatementRefusal::Malformed)
}

fn principal(text: Option<String>) -> Result<PrincipalId, StatementRefusal> {
    text.and_then(|id| PrincipalId::new(id).ok())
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
                .map(|text| PublicKey::from_hex(text).ok_or(StatementRefusal::Malformed))
                .collect::<Result<_, _>>()?,
        },
    };
    OrgStatement::new(
        OrganizationId::new(payload.organization).map_err(|_| StatementRefusal::Malformed)?,
        PublicKey::from_hex(&payload.signer).ok_or(StatementRefusal::Malformed)?,
        payload.issued_at_ms,
        payload.until_ms,
        body,
    )
}

fn message(kind: StatementKind, body: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(SIGNING_CONTEXT.len() + 32 + body.len());
    message.extend_from_slice(SIGNING_CONTEXT);
    message.extend_from_slice(kind.as_str().as_bytes());
    message.push(0);
    message.extend_from_slice(body);
    message
}

pub fn seal(statement: &OrgStatement, signer: &dyn StatementSigner) -> Result<String, SignerError> {
    if &signer.public_key() != statement.signer() {
        return Err(SignerError::Unavailable);
    }
    let body = serde_json::to_vec(&payload(statement)).map_err(|_| SignerError::Unavailable)?;
    let signature = signer.sign(statement.kind(), &message(statement.kind(), &body))?;
    Ok(format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(&body),
        URL_SAFE_NO_PAD.encode(signature)
    ))
}

pub fn open(sealed: &str) -> Result<OrgStatement, StatementRefusal> {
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
    if signature.len() != SIGNATURE_BYTES {
        return Err(StatementRefusal::Malformed);
    }
    let parsed: Payload = serde_json::from_slice(&body).map_err(|_| StatementRefusal::Malformed)?;
    let statement = statement(parsed)?;
    let signer: &[u8; KEY_BYTES] = statement.signer().bytes();
    UnparsedPublicKey::new(&ED25519, signer)
        .verify(&message(statement.kind(), &body), &signature)
        .map_err(|_| StatementRefusal::UnknownSigner)?;
    Ok(statement)
}

#[cfg(test)]
#[path = "org_statement_tests.rs"]
mod tests;
