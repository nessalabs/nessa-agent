use std::{error::Error, fmt};

use nessa_agent_credentials::{AgentCredential, CredentialAgent};

use crate::agent_credentials::domain::value_objects::{
    CredentialSaveCorrelation, CredentialSaveIntent, CredentialSaveOutcome, CredentialSaveTarget,
};

pub trait AgentCredentialStore: Send + Sync {
    fn target(
        &self,
        agent: CredentialAgent,
    ) -> Result<CredentialSaveTarget, CredentialStoreFailure>;

    fn save_api_key(
        &self,
        target: &CredentialSaveTarget,
        credential: &AgentCredential,
    ) -> Result<(), CredentialStoreFailure>;
}

pub trait CredentialSaveTargets: Send + Sync {
    fn target(
        &self,
        agent: CredentialAgent,
    ) -> Result<CredentialSaveTarget, CredentialStoreFailure>;
}

pub trait CredentialSaveIds: Send + Sync {
    fn next(&self) -> Result<CredentialSaveCorrelation, CredentialSaveAuditFailure>;
}

pub trait CredentialSaveAudit: Send + Sync {
    fn record_intent(
        &self,
        intent: &CredentialSaveIntent,
    ) -> Result<(), CredentialSaveAuditFailure>;
    fn record_outcome(
        &self,
        outcome: &CredentialSaveOutcome,
    ) -> Result<(), CredentialSaveAuditFailure>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CredentialSaveAuditFailure;

impl fmt::Display for CredentialSaveAuditFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("credential save audit is unavailable")
    }
}

impl Error for CredentialSaveAuditFailure {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialStoreFailure {
    Invalid,
    Unavailable,
}

impl fmt::Display for CredentialStoreFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Invalid => "the credential is not a supported API key",
            Self::Unavailable => "the system credential store is unavailable",
        })
    }
}

impl Error for CredentialStoreFailure {}
