use std::{fmt, sync::Arc, time::Duration};

use nessa_deployment_core::{CellId, DeploymentId, StoreIncarnation};
use nessa_protocol::sandbox_runner::{
    BootstrapClaims, Hello, RunnerToken, RunnerTokenKind, SessionClaims,
};

use crate::domain::{Generation, InstanceKey, InstanceNonce, SandboxId};

pub const SESSION_TTL: Duration = Duration::from_secs(60 * 60);
pub const SESSION_RENEWAL: Duration = Duration::from_secs(30 * 60);

pub trait RunnerTokenSigner: Send + Sync + 'static {
    fn sign(&self, bytes: &[u8]) -> Result<Vec<u8>, SignError>;
    fn verify(&self, bytes: &[u8], signature: &[u8]) -> bool;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignError(pub String);

impl fmt::Display for SignError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "runner token not signed: {}", self.0)
    }
}

impl std::error::Error for SignError {}

#[derive(Clone)]
pub struct RunnerTokens {
    signer: Arc<dyn RunnerTokenSigner>,
    deployment: DeploymentId,
    cell: CellId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Credential {
    Bootstrap,
    Session,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Presented {
    pub key: InstanceKey,
    pub instance: InstanceNonce,
    pub credential: Credential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialRefusal {
    Malformed,
    BadSignature,
    Expired,
    OtherDeployment,
    ClaimsDisagree,
}

impl RunnerTokens {
    pub fn new(signer: Arc<dyn RunnerTokenSigner>, deployment: DeploymentId, cell: CellId) -> Self {
        Self {
            signer,
            deployment,
            cell,
        }
    }

    fn mint(&self, kind: RunnerTokenKind, claims: Vec<u8>) -> Result<String, SignError> {
        let unsigned = RunnerToken {
            kind,
            claims,
            signature: Vec::new(),
        };
        let signature = self.signer.sign(&unsigned.signed_bytes())?;
        Ok(RunnerToken {
            signature,
            ..unsigned
        }
        .encode())
    }

    pub fn bootstrap(&self, key: &InstanceKey, exp_ms: u64) -> Result<String, SignError> {
        let claims = BootstrapClaims {
            deployment: self.deployment.as_str().to_owned(),
            cell: self.cell.as_str().to_owned(),
            sandbox: key.sandbox.as_str().to_owned(),
            store_incarnation: key.store.to_string(),
            generation: key.generation.get(),
            exp: exp_ms,
        };
        let bytes = serde_json::to_vec(&claims).map_err(|error| SignError(error.to_string()))?;
        self.mint(RunnerTokenKind::Bootstrap, bytes)
    }

    pub fn session(
        &self,
        key: &InstanceKey,
        instance: InstanceNonce,
        exp_ms: u64,
    ) -> Result<String, SignError> {
        let claims = SessionClaims {
            deployment: self.deployment.as_str().to_owned(),
            sandbox: key.sandbox.as_str().to_owned(),
            store_incarnation: key.store.to_string(),
            generation: key.generation.get(),
            instance: instance.to_string(),
            exp: exp_ms,
        };
        let bytes = serde_json::to_vec(&claims).map_err(|error| SignError(error.to_string()))?;
        self.mint(RunnerTokenKind::Session, bytes)
    }

    pub fn verify(&self, hello: &Hello, now_ms: u64) -> Result<Presented, CredentialRefusal> {
        let token =
            RunnerToken::split(&hello.credential.0).map_err(|_| CredentialRefusal::Malformed)?;
        if !self.signer.verify(&token.signed_bytes(), &token.signature) {
            return Err(CredentialRefusal::BadSignature);
        }
        let (deployment, sandbox, store, generation, exp, instance, credential) = match token.kind {
            RunnerTokenKind::Bootstrap => {
                let claims = token
                    .bootstrap_claims()
                    .map_err(|_| CredentialRefusal::Malformed)?;
                if claims.cell != self.cell.as_str() {
                    return Err(CredentialRefusal::OtherDeployment);
                }
                (
                    claims.deployment,
                    claims.sandbox,
                    claims.store_incarnation,
                    claims.generation,
                    claims.exp,
                    None,
                    Credential::Bootstrap,
                )
            }
            RunnerTokenKind::Session => {
                let claims = token
                    .session_claims()
                    .map_err(|_| CredentialRefusal::Malformed)?;
                (
                    claims.deployment,
                    claims.sandbox,
                    claims.store_incarnation,
                    claims.generation,
                    claims.exp,
                    Some(claims.instance),
                    Credential::Session,
                )
            }
        };
        if exp <= now_ms {
            return Err(CredentialRefusal::Expired);
        }
        if deployment != self.deployment.as_str() {
            return Err(CredentialRefusal::OtherDeployment);
        }
        let agrees = sandbox == hello.sandbox
            && store == hello.store_incarnation
            && generation == hello.generation
            && instance
                .as_ref()
                .is_none_or(|bound| bound == &hello.instance);
        if !agrees {
            return Err(CredentialRefusal::ClaimsDisagree);
        }
        Ok(Presented {
            key: InstanceKey {
                sandbox: SandboxId::parse(&sandbox).map_err(|_| CredentialRefusal::Malformed)?,
                store: StoreIncarnation::parse(&store).map_err(|_| CredentialRefusal::Malformed)?,
                generation: Generation::new(generation)
                    .map_err(|_| CredentialRefusal::Malformed)?,
            },
            instance: InstanceNonce::parse(&hello.instance)
                .map_err(|_| CredentialRefusal::Malformed)?,
            credential,
        })
    }
}
