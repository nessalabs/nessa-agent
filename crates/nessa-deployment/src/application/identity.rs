use async_trait::async_trait;
use std::fmt;

#[async_trait]
pub trait WorkloadIdentity: Send + Sync + 'static {
    async fn credentials(&self) -> Result<WorkloadCredentials, IdentityUnavailable>;
}

#[derive(Clone)]
pub struct WorkloadCredentials {
    pub certificate_chain_pem: Vec<u8>,
    pub private_key_pem: Vec<u8>,
    pub trust_roots_pem: Vec<u8>,
    pub peer_name: String,
}

impl fmt::Debug for WorkloadCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkloadCredentials")
            .field("peer_name", &self.peer_name)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdentityUnavailable(pub String);

impl fmt::Display for IdentityUnavailable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "workload identity unavailable: {}", self.0)
    }
}

impl std::error::Error for IdentityUnavailable {}
