use super::signature::verify_ed25519;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

pub const ADMISSION_CONTEXT: &[u8] = b"nessa-hooks-admission-v1\0";
pub const PHONE_CONTEXT: &[u8] = b"nessa-phone-v1\0";
pub const PURGE_CONTEXT: &[u8] = b"nessa-devices-purge-v1\0";
pub const MAX_TOKEN_BYTES: usize = 4096;
pub const PHONE_TOKEN_LIFETIME_SECS: u64 = 2_592_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenProblem {
    Encoding,
    Signature,
    MalformedJson,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedPlanLimitsWire {
    pub max_body_bytes: u64,
    pub max_header_bytes: u64,
    pub burst_per_min_per_hook: u64,
    pub daily_ingest_events: u64,
    pub daily_egress_bytes: u64,
    pub max_hooks_per_gateway: u64,
    pub max_gateways_per_user: u64,
    pub max_queued_events: u64,
    pub max_queued_bytes: u64,
    pub delivery_ttl_secs: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedAdmissionClaimsWire {
    pub user_id: String,
    pub gateway_key: String,
    pub tier: String,
    pub max_gateways: u64,
    pub limits: SignedPlanLimitsWire,
    pub iat: u64,
    pub exp: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedPhoneClaimsWire {
    pub user_id: String,
    pub phone_key: String,
    pub tier: String,
    pub iat: u64,
    pub exp: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedPurgeClaimsWire {
    pub user_id: String,
    pub iat: u64,
    pub exp: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PhoneCallbackBundleWire {
    pub user_id: String,
    pub username: Option<String>,
    pub email: Option<String>,
    pub tier: String,
    pub expires_at: u64,
    pub devices_url: String,
    pub phone_token: String,
}

/// The phone callback bundle in `bytes`, only in its exact wire shape.
///
/// # Errors
/// [`TokenProblem::MalformedJson`] when `bytes` is not that shape.
pub fn decode_phone_callback_bundle(bytes: &[u8]) -> Result<PhoneCallbackBundleWire, TokenProblem> {
    serde_json::from_slice(bytes).map_err(|_| TokenProblem::MalformedJson)
}

pub fn open_signed_token(
    token: &str,
    context: &[u8],
    issuer: &[u8; 32],
) -> Result<Vec<u8>, TokenProblem> {
    if token.is_empty() || token.len() > MAX_TOKEN_BYTES {
        return Err(TokenProblem::Encoding);
    }
    let (payload_b64, signature_b64) = token.split_once('.').ok_or(TokenProblem::Encoding)?;
    let payload = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| TokenProblem::Encoding)?;
    let signature: [u8; 64] = URL_SAFE_NO_PAD
        .decode(signature_b64)
        .map_err(|_| TokenProblem::Encoding)?
        .try_into()
        .map_err(|_| TokenProblem::Signature)?;
    let mut message = Vec::with_capacity(context.len() + payload.len());
    message.extend_from_slice(context);
    message.extend_from_slice(&payload);
    if !verify_ed25519(issuer, &message, &signature) {
        return Err(TokenProblem::Signature);
    }
    Ok(payload)
}

pub fn verify_token<Claims: DeserializeOwned>(
    token: &str,
    context: &[u8],
    issuer: &[u8; 32],
) -> Result<Claims, TokenProblem> {
    let payload = open_signed_token(token, context, issuer)?;
    serde_json::from_slice(&payload).map_err(|_| TokenProblem::MalformedJson)
}

pub fn verify_admission_token(
    token: &str,
    issuer: &[u8; 32],
) -> Result<SignedAdmissionClaimsWire, TokenProblem> {
    verify_token(token, ADMISSION_CONTEXT, issuer)
}

pub fn verify_phone_token(
    token: &str,
    issuer: &[u8; 32],
) -> Result<SignedPhoneClaimsWire, TokenProblem> {
    verify_token(token, PHONE_CONTEXT, issuer)
}

pub fn sign_token(payload: &[u8], context: &[u8], sign: impl FnOnce(&[u8]) -> [u8; 64]) -> String {
    let mut message = Vec::with_capacity(context.len() + payload.len());
    message.extend_from_slice(context);
    message.extend_from_slice(payload);
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(payload),
        URL_SAFE_NO_PAD.encode(sign(&message))
    )
}
