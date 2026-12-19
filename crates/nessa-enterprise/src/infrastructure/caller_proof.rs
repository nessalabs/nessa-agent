use crate::application::AdminChange;
use crate::domain::{CallerProof, Digest, EnterpriseId, Revision};
use crate::infrastructure::wire::{admin_change_value, canonical, encode_bytes};
use nessa_types::http_origin::HttpOrigin;
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};

pub const CALLER_TAG: &str = "nessa-enterprise-caller/v1";
pub const ADMIN_INTENT_TAG: &str = "nessa-enterprise-admin-intent/v1";
pub const ADMIN_INTENT_NONCE_CHARS: usize = 43;

pub fn caller_proof_bytes(proof: &CallerProof) -> Vec<u8> {
    canonical(&json!({
        "tag": CALLER_TAG,
        "channel": encode_bytes(proof.channel()),
        "audience": proof.audience().as_str(),
        "organization": proof.organization().as_str(),
        "request": encode_bytes(proof.request()),
        "issuedAtMs": proof.issued_at_ms().get(),
        "nonce": encode_bytes(proof.nonce()),
        "intent": proof.intent().map_or(Value::Null, |intent| Value::String(encode_bytes(intent))),
    }))
}

pub fn request_digest(frame_without_proof: &Value) -> Digest {
    sha256(&canonical(frame_without_proof))
}

pub fn claim(proof: &CallerProof) -> Digest {
    sha256(&caller_proof_bytes(proof))
}

pub fn admin_intent_bytes(
    enterprise: &EnterpriseId,
    audience: &HttpOrigin,
    change: &AdminChange,
    expected_revision: Revision,
) -> Vec<u8> {
    let mut bytes = canonical(&json!({
        "tag": ADMIN_INTENT_TAG,
        "enterprise": enterprise.as_str(),
        "audience": audience.as_str(),
        "change": admin_change_value(change),
    }));
    bytes.extend_from_slice(&expected_revision.get().to_be_bytes());
    bytes
}

pub fn admin_intent(
    enterprise: &EnterpriseId,
    audience: &HttpOrigin,
    change: &AdminChange,
    expected_revision: Revision,
) -> Digest {
    sha256(&admin_intent_bytes(
        enterprise,
        audience,
        change,
        expected_revision,
    ))
}

fn sha256(bytes: &[u8]) -> Digest {
    Sha256::digest(bytes).into()
}

pub struct StandardWireCodec;

impl crate::application::EnterpriseWireCodec for StandardWireCodec {
    fn decode_invite_token(&self, raw: &str) -> Option<crate::domain::InviteToken> {
        crate::infrastructure::wire::decode_invite_token(raw).ok()
    }

    fn encode_invite_token(&self, token: &crate::domain::InviteToken) -> Option<String> {
        crate::infrastructure::wire::encode_invite_token(token).ok()
    }

    fn admin_intent_nonce(
        &self,
        enterprise: &EnterpriseId,
        audience: &HttpOrigin,
        change: &AdminChange,
        expected: Revision,
    ) -> String {
        use base64::Engine as _;
        let digest = admin_intent(enterprise, audience, change, expected);
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
    }
}
