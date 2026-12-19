use std::time::{Duration, UNIX_EPOCH};

use nessa_deployment_core::DeploymentId;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, SigningKey,
};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use crate::{
    application::{IssueError, WorkloadCertificate, WORKLOAD_TTL},
    domain::InstanceKey,
};

pub(crate) fn signing(error: rcgen::Error) -> IssueError {
    IssueError::Signing(error.to_string())
}

pub(crate) fn root_authority(common_name: &str) -> CertificateParams {
    let now = OffsetDateTime::from(nessa_timer::clock::wall_now());
    let mut authority = CertificateParams::default();
    authority.not_before = now - time::Duration::days(1);
    authority.not_after = now + time::Duration::days(30);
    authority
        .distinguished_name
        .push(DnType::CommonName, common_name);
    authority.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    authority.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    authority
}

pub(crate) fn generate_root(
    common_name: &str,
) -> Result<(CertificateParams, KeyPair, String), IssueError> {
    let authority = root_authority(common_name);
    let key = KeyPair::generate().map_err(signing)?;
    let root_pem = authority.self_signed(&key).map_err(signing)?.pem();
    Ok((authority, key, root_pem))
}

pub(crate) fn issue_leaf<S: SigningKey>(
    issuer: &Issuer<'_, S>,
    root_pem: &str,
    key: &InstanceKey,
    deployment: &DeploymentId,
    ttl: Duration,
) -> Result<WorkloadCertificate, IssueError> {
    if ttl > WORKLOAD_TTL {
        return Err(IssueError::TtlTooLong { max: WORKLOAD_TTL });
    }
    let now = nessa_timer::clock::wall_now();
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_err(|error| IssueError::Signing(error.to_string()))?
        .as_secs();
    let not_after_secs = seconds.saturating_add(ttl.as_secs());
    let mut leaf = CertificateParams::new(vec![key.workload_name(deployment)]).map_err(signing)?;
    leaf.distinguished_name.push(DnType::CommonName, key.name());
    leaf.not_before = OffsetDateTime::from(now) - time::Duration::minutes(5);
    leaf.not_after = OffsetDateTime::from_unix_timestamp(
        i64::try_from(not_after_secs).map_err(|error| IssueError::Signing(error.to_string()))?,
    )
    .map_err(|error| IssueError::Signing(error.to_string()))?;
    leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    let leaf_key = KeyPair::generate().map_err(signing)?;
    let certificate = leaf.signed_by(&leaf_key, issuer).map_err(signing)?;
    Ok(WorkloadCertificate {
        chain_pem: format!("{}{}", certificate.pem(), root_pem),
        key_pem: Zeroizing::new(leaf_key.serialize_pem()),
        not_after_ms: not_after_secs.saturating_mul(1000),
    })
}

pub(crate) fn issue_server_leaf<S: SigningKey>(
    issuer: &Issuer<'_, S>,
    root_pem: &str,
    name: &str,
    ttl: Duration,
) -> Result<WorkloadCertificate, IssueError> {
    let now = nessa_timer::clock::wall_now();
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_err(|error| IssueError::Signing(error.to_string()))?
        .as_secs();
    let not_after_secs = seconds.saturating_add(ttl.as_secs());
    let mut leaf = CertificateParams::new(vec![name.to_owned()]).map_err(signing)?;
    leaf.distinguished_name.push(DnType::CommonName, name);
    leaf.not_before = OffsetDateTime::from(now) - time::Duration::minutes(5);
    leaf.not_after = OffsetDateTime::from_unix_timestamp(
        i64::try_from(not_after_secs).map_err(|error| IssueError::Signing(error.to_string()))?,
    )
    .map_err(|error| IssueError::Signing(error.to_string()))?;
    leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let leaf_key = KeyPair::generate().map_err(signing)?;
    let certificate = leaf.signed_by(&leaf_key, issuer).map_err(signing)?;
    Ok(WorkloadCertificate {
        chain_pem: format!("{}{}", certificate.pem(), root_pem),
        key_pem: Zeroizing::new(leaf_key.serialize_pem()),
        not_after_ms: not_after_secs.saturating_mul(1000),
    })
}
