use std::time::Duration;

use async_trait::async_trait;
use nessa_deployment_core::DeploymentId;
use rcgen::{CertificateParams, Issuer, KeyPair};

use super::workload_signing::{generate_root, issue_leaf};
use crate::{
    application::{IssueError, WorkloadCertificate, WorkloadIssuer},
    domain::InstanceKey,
};

pub struct MemoryWorkloadIssuer {
    authority: CertificateParams,
    key: KeyPair,
    root_pem: String,
}

impl MemoryWorkloadIssuer {
    pub fn generate() -> Result<Self, IssueError> {
        let (authority, key, root_pem) = generate_root("Nessa sandbox root (memory)")?;
        Ok(Self {
            authority,
            key,
            root_pem,
        })
    }

    pub fn root_pem(&self) -> &str {
        &self.root_pem
    }
}

#[async_trait]
impl WorkloadIssuer for MemoryWorkloadIssuer {
    async fn issue(
        &self,
        key: &InstanceKey,
        deployment: &DeploymentId,
        ttl: Duration,
    ) -> Result<WorkloadCertificate, IssueError> {
        let issuer = Issuer::from_params(&self.authority, &self.key);
        issue_leaf(&issuer, &self.root_pem, key, deployment, ttl)
    }
}
