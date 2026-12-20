use std::{fmt, time::Duration};

use async_trait::async_trait;
use nessa_deployment_core::DeploymentId;
use zeroize::Zeroizing;

use crate::domain::InstanceKey;

pub const WORKLOAD_TTL: Duration = Duration::from_secs(24 * 60 * 60);

pub struct WorkloadCertificate {
    pub chain_pem: String,
    pub key_pem: Zeroizing<String>,
    pub not_after_ms: u64,
}

impl fmt::Debug for WorkloadCertificate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkloadCertificate")
            .field("chain_pem", &self.chain_pem)
            .field("key_pem", &"<private>")
            .field("not_after_ms", &self.not_after_ms)
            .finish()
    }
}

#[async_trait]
pub trait WorkloadIssuer: Send + Sync + 'static {
    async fn issue(
        &self,
        key: &InstanceKey,
        deployment: &DeploymentId,
        ttl: Duration,
    ) -> Result<WorkloadCertificate, IssueError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IssueError {
    RootUnavailable(String),
    TtlTooLong { max: Duration },
    Signing(String),
}

impl fmt::Display for IssueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootUnavailable(detail) => {
                write!(formatter, "sandbox root CA unavailable: {detail}")
            }
            Self::TtlTooLong { max } => {
                write!(formatter, "a workload certificate lives at most {max:?}")
            }
            Self::Signing(detail) => write!(formatter, "workload certificate not signed: {detail}"),
        }
    }
}

impl std::error::Error for IssueError {}
