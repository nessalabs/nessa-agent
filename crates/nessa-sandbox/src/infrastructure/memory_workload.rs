use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use nessa_deployment::DeploymentId;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use crate::{
    application::{IssueError, WorkloadCertificate, WorkloadIssuer, WORKLOAD_TTL},
    domain::InstanceKey,
};

pub struct MemoryWorkloadIssuer {
    authority: CertificateParams,
    key: KeyPair,
    root_pem: String,
}

impl MemoryWorkloadIssuer {
    pub fn generate() -> Result<Self, IssueError> {
        let signing = |error: rcgen::Error| IssueError::Signing(error.to_string());
        let now = OffsetDateTime::from(nessa_timer::clock::wall_now());
        let mut authority = CertificateParams::default();
        authority.not_before = now - time::Duration::days(1);
        authority.not_after = now + time::Duration::days(30);
        authority
            .distinguished_name
            .push(DnType::CommonName, "Nessa sandbox root (memory)");
        authority.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        authority.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let key = KeyPair::generate().map_err(signing)?;
        let root_pem = authority.self_signed(&key).map_err(signing)?.pem();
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
        if ttl > WORKLOAD_TTL {
            return Err(IssueError::TtlTooLong { max: WORKLOAD_TTL });
        }
        let signing = |error: rcgen::Error| IssueError::Signing(error.to_string());
        let now = nessa_timer::clock::wall_now();
        let seconds = now
            .duration_since(UNIX_EPOCH)
            .map_err(|error| IssueError::Signing(error.to_string()))?
            .as_secs();
        let not_after_secs = seconds.saturating_add(ttl.as_secs());
        let name = key.workload_name(deployment);
        let mut leaf = CertificateParams::new(vec![name]).map_err(signing)?;
        leaf.distinguished_name.push(DnType::CommonName, key.name());
        leaf.not_before = OffsetDateTime::from(now) - time::Duration::minutes(5);
        leaf.not_after = OffsetDateTime::from_unix_timestamp(not_after_secs as i64)
            .map_err(|error| IssueError::Signing(error.to_string()))?;
        leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let leaf_key = KeyPair::generate().map_err(signing)?;
        let issuer = Issuer::from_params(&self.authority, &self.key);
        let certificate = leaf.signed_by(&leaf_key, &issuer).map_err(signing)?;
        Ok(WorkloadCertificate {
            chain_pem: format!("{}{}", certificate.pem(), self.root_pem),
            key_pem: Zeroizing::new(leaf_key.serialize_pem()),
            not_after_ms: not_after_secs.saturating_mul(1000),
        })
    }
}
