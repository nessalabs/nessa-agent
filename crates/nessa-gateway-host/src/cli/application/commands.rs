use super::CliError;
use nessa_client_core::local_product::MAX_SAFE_TIMESTAMP;
use serde_json::Value;
pub struct GatewayIdentity {
    pub gateway_id: String,
    pub organization_id: String,
    pub principal_id: String,
    pub expires_at: Option<u64>,
}

pub struct TokenRequest {
    pub request_id: String,
    pub principal_id: String,
    pub membership_id: String,
    pub gateway_id: String,
    pub organization_id: String,
    pub expires_at: Option<u64>,
}

pub struct BrowserToken {
    pub credential_id: String,
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayCallError {
    Refused { code: String },
    Unconfirmed { code: String },
    Transport(CliError),
}

pub trait Gateway {
    fn identity(&self) -> &GatewayIdentity;
    fn health(&mut self) -> Result<(), CliError>;
    fn issue(&mut self, request: TokenRequest) -> Result<BrowserToken, CliError>;
    fn call(&mut self, method: &str, params: Value) -> Result<Value, GatewayCallError>;
}

pub fn issue_token(
    gateway: &mut dyn Gateway,
    request_id: String,
    principal_id: String,
    membership_id: String,
    now: u64,
    ttl_seconds: Option<u64>,
) -> Result<BrowserToken, CliError> {
    let identity = gateway.identity();
    if identity
        .expires_at
        .is_some_and(|expiry| expiry > MAX_SAFE_TIMESTAMP)
    {
        return Err(CliError::InvalidLifetime);
    }
    let requested = ttl_seconds
        .map(|ttl| {
            now.checked_add(ttl)
                .filter(|expiry| ttl > 0 && *expiry <= MAX_SAFE_TIMESTAMP)
                .ok_or(CliError::InvalidLifetime)
        })
        .transpose()?;
    let expires_at = requested.into_iter().chain(identity.expires_at).min();
    if expires_at.is_some_and(|expiry| expiry <= now) {
        return Err(CliError::Expired);
    }
    let request = TokenRequest {
        request_id,
        principal_id,
        membership_id,
        gateway_id: identity.gateway_id.clone(),
        organization_id: identity.organization_id.clone(),
        expires_at,
    };
    gateway.issue(request)
}
