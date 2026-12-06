use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_deployment::DeploymentId;
use rcgen::{Issuer, KeyPair};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::workload_signing::{generate_root, issue_leaf, issue_server_leaf, signing};
use crate::{
    application::{
        sandbox_root_ca, IssueError, SandboxSecrets, WorkloadCertificate, WorkloadIssuer,
    },
    domain::{egress_name, InstanceKey},
};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RootMaterial {
    cert_pem: String,
    key_pem: String,
}

pub struct SecretWorkloadIssuer {
    secrets: Arc<dyn SandboxSecrets>,
}

impl SecretWorkloadIssuer {
    pub fn new(secrets: Arc<dyn SandboxSecrets>) -> Self {
        Self { secrets }
    }
}

pub fn write_test_root(secrets: &dyn SandboxSecrets) -> Result<String, IssueError> {
    let (_, key, root_pem) = generate_root("Nessa sandbox root (test)")?;
    let material = Zeroizing::new(
        serde_json::to_vec(&RootMaterial {
            cert_pem: root_pem.clone(),
            key_pem: key.serialize_pem(),
        })
        .map_err(|error| IssueError::Signing(error.to_string()))?,
    );
    secrets
        .write(&sandbox_root_ca(), &material)
        .map_err(|error| IssueError::RootUnavailable(error.to_string()))?;
    Ok(root_pem)
}

pub struct EgressServerCertificate {
    pub certificate: WorkloadCertificate,
    pub workload_root_pem: String,
}

pub fn issue_egress_server(
    secrets: &dyn SandboxSecrets,
    deployment: &DeploymentId,
    ttl: Duration,
) -> Result<EgressServerCertificate, IssueError> {
    let (root_pem, issuer) = stored_issuer(secrets)?;
    let certificate = issue_server_leaf(&issuer, &root_pem, &egress_name(deployment), ttl)?;
    Ok(EgressServerCertificate {
        certificate,
        workload_root_pem: root_pem,
    })
}

fn stored_issuer(
    secrets: &dyn SandboxSecrets,
) -> Result<(String, Issuer<'static, KeyPair>), IssueError> {
    let unavailable = |detail: String| IssueError::RootUnavailable(detail);
    let stored = secrets
        .read(&sandbox_root_ca())
        .map_err(|error| unavailable(error.to_string()))?
        .ok_or_else(|| unavailable("no sandbox root CA was imported".to_owned()))?;
    let material: RootMaterial =
        serde_json::from_slice(&stored).map_err(|error| unavailable(error.to_string()))?;
    let key_pem = Zeroizing::new(material.key_pem);
    let root_key = KeyPair::from_pem(&key_pem).map_err(signing)?;
    let issuer = Issuer::from_ca_cert_pem(&material.cert_pem, root_key).map_err(signing)?;
    Ok((material.cert_pem, issuer))
}

#[async_trait]
impl WorkloadIssuer for SecretWorkloadIssuer {
    async fn issue(
        &self,
        key: &InstanceKey,
        deployment: &DeploymentId,
        ttl: Duration,
    ) -> Result<WorkloadCertificate, IssueError> {
        let (root_pem, issuer) = stored_issuer(self.secrets.as_ref())?;
        issue_leaf(&issuer, &root_pem, key, deployment, ttl)
    }
}
