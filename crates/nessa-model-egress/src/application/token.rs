use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_agent_launch::protocol::{TokenRefusal, TurnTokenClaims, SIGNING_DOMAIN, TOKEN_PREFIX};
use nessa_deployment::{Epoch, LeaseTerm, StoreIncarnation};

pub const MAX_TOKEN_BYTES: usize = 2048;

pub trait TurnTokenVerifier: Send + Sync {
    fn verify(
        &self,
        token: &str,
        peer: &str,
        now_ms: u64,
        cached: &LeaseTerm,
    ) -> Result<TurnTokenClaims, TokenRefusal>;
}

pub trait TurnTokenMint: Send + Sync {
    fn mint(&self, claims: &TurnTokenClaims) -> Result<String, MintError>;
}

pub trait SignatureCheck: Send + Sync {
    fn verify(&self, message: &[u8], signature: &[u8]) -> bool;
}

pub trait TokenSigner: Send + Sync {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, MintError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MintError {
    Unencodable,
    TooLarge,
    SignerUnavailable(String),
}

impl std::fmt::Display for MintError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unencodable => formatter.write_str("the turn token claims cannot be encoded"),
            Self::TooLarge => formatter.write_str("the turn token is over 2048 bytes"),
            Self::SignerUnavailable(error) => {
                write!(formatter, "the turn token signer is unavailable: {error}")
            }
        }
    }
}

impl std::error::Error for MintError {}

fn signed(body: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(SIGNING_DOMAIN.len() + body.len());
    message.extend_from_slice(SIGNING_DOMAIN);
    message.extend_from_slice(body);
    message
}

pub struct TokenMint {
    signer: Arc<dyn TokenSigner>,
}

impl TokenMint {
    pub fn new(signer: Arc<dyn TokenSigner>) -> Self {
        Self { signer }
    }
}

impl TurnTokenMint for TokenMint {
    fn mint(&self, claims: &TurnTokenClaims) -> Result<String, MintError> {
        let body = serde_json::to_vec(claims).map_err(|_| MintError::Unencodable)?;
        let signature = self.signer.sign(&signed(&body))?;
        let token = format!(
            "{TOKEN_PREFIX}.{}.{}",
            URL_SAFE_NO_PAD.encode(&body),
            URL_SAFE_NO_PAD.encode(signature)
        );
        if token.len() > MAX_TOKEN_BYTES {
            return Err(MintError::TooLarge);
        }
        Ok(token)
    }
}

pub struct TokenVerifier {
    signatures: Arc<dyn SignatureCheck>,
    deployment: String,
}

impl TokenVerifier {
    pub fn new(signatures: Arc<dyn SignatureCheck>, deployment: impl Into<String>) -> Self {
        Self {
            signatures,
            deployment: deployment.into(),
        }
    }
}

pub fn claims_term(claims: &TurnTokenClaims) -> Option<LeaseTerm> {
    Some(LeaseTerm {
        store: StoreIncarnation::parse(&claims.store_incarnation).ok()?,
        epoch: Epoch::new(claims.run_epoch).ok()?,
    })
}

pub fn workload_deployment(workload: &str) -> Option<&str> {
    if let Some(deployment) = workload.strip_prefix("local:") {
        return (!deployment.is_empty()).then_some(deployment);
    }
    let rest = workload.strip_suffix(".nessa.internal")?;
    let (instance, deployment) = rest.split_once(".sandboxes.")?;
    (!instance.is_empty() && !deployment.is_empty() && !deployment.contains('.'))
        .then_some(deployment)
}

impl TurnTokenVerifier for TokenVerifier {
    fn verify(
        &self,
        token: &str,
        peer: &str,
        now_ms: u64,
        cached: &LeaseTerm,
    ) -> Result<TurnTokenClaims, TokenRefusal> {
        if token.len() > MAX_TOKEN_BYTES {
            return Err(TokenRefusal::Malformed);
        }
        let mut parts = token.split('.');
        let (Some(prefix), Some(body), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(TokenRefusal::Malformed);
        };
        if prefix != TOKEN_PREFIX {
            return Err(TokenRefusal::Malformed);
        }
        let (Ok(body), Ok(signature)) = (
            URL_SAFE_NO_PAD.decode(body),
            URL_SAFE_NO_PAD.decode(signature),
        ) else {
            return Err(TokenRefusal::Malformed);
        };
        if !self.signatures.verify(&signed(&body), &signature) {
            return Err(TokenRefusal::BadSignature);
        }
        let claims: TurnTokenClaims =
            serde_json::from_slice(&body).map_err(|_| TokenRefusal::Malformed)?;
        let term = claims_term(&claims).ok_or(TokenRefusal::Malformed)?;
        if claims.exp <= now_ms {
            return Err(TokenRefusal::Expired);
        }
        if claims.deployment != self.deployment
            || workload_deployment(&claims.workload) != Some(claims.deployment.as_str())
        {
            return Err(TokenRefusal::ForeignDeployment);
        }
        if claims.workload != peer {
            return Err(TokenRefusal::WorkloadMismatch);
        }
        if term.store != cached.store {
            return Err(TokenRefusal::IncarnationMismatch);
        }
        if term.epoch < cached.epoch {
            return Err(TokenRefusal::StaleEpoch);
        }
        Ok(claims)
    }
}
