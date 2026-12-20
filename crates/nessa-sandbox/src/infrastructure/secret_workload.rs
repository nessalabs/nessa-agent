use std::{
    fmt,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use nessa_deployment_core::DeploymentId;
use rcgen::{Issuer, KeyPair, PublicKeyData};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x509_parser::{certificate::X509Certificate, pem::Pem};
use zeroize::Zeroizing;

use super::{
    labels::hex,
    workload_signing::{generate_root, issue_leaf, issue_server_leaf, signing},
};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unrecorded: Option<Unrecorded>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Unrecorded {
    pub(crate) initiator: String,
    pub(crate) epoch: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) replaced: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedBy {
    pub initiator: String,
    pub epoch: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StoredRoot {
    Absent,
    Recorded,
    Unrecorded(ImportedRoot),
    Unreadable(String),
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
            unrecorded: None,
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ImportError {
    Certificate(String),
    Key(String),
    NotAnAuthority,
    NotSelfSigned,
    OtherKey,
    NotInForce,
    Unrecorded(String),
    Store(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Certificate(detail) => write!(
                formatter,
                "the certificate file must hold one PEM certificate: {detail}"
            ),
            Self::Key(detail) => {
                write!(
                    formatter,
                    "the key file must hold one PKCS#8 PEM private key (BEGIN PRIVATE KEY): {detail}"
                )
            }
            Self::NotAnAuthority => formatter.write_str(
                "the certificate is not a certificate authority that may sign certificates",
            ),
            Self::NotSelfSigned => formatter
                .write_str("the certificate is not a root: it is not signed by its own key"),
            Self::OtherKey => formatter.write_str("the key is not the certificate's key"),
            Self::NotInForce => {
                formatter.write_str("the certificate is not in force now (not yet, or expired)")
            }
            Self::Unrecorded(fingerprint) => write!(
                formatter,
                "the stored root {fingerprint} has no audit record yet, and a root is not replaced before its import is recorded"
            ),
            Self::Store(detail) => write!(formatter, "the root was not stored: {detail}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedRoot {
    pub fingerprint: String,
    pub replaced: Option<String>,
    pub not_after_secs: u64,
    pub by: ImportedBy,
}

const KEY_BEGIN: &str = "-----BEGIN PRIVATE KEY-----";
const KEY_END: &str = "-----END PRIVATE KEY-----";
const CERTIFICATE_BEGIN: &str = "-----BEGIN CERTIFICATE-----";
const CERTIFICATE_END: &str = "-----END CERTIFICATE-----";

fn only_block<'a>(text: &'a str, begin: &str, end: &str) -> Option<&'a str> {
    let block = text.trim();
    (block.starts_with(begin) && block.ends_with(end) && block.matches("-----BEGIN").count() == 1)
        .then_some(block)
}

fn only_certificate(cert_pem: &str) -> Result<Pem, ImportError> {
    let cert_pem = only_block(cert_pem, CERTIFICATE_BEGIN, CERTIFICATE_END)
        .ok_or_else(|| ImportError::Certificate("not one CERTIFICATE block".to_owned()))?;
    let mut found = Pem::iter_from_buffer(cert_pem.as_bytes());
    let first = found
        .next()
        .ok_or_else(|| ImportError::Certificate("no PEM block".to_owned()))?
        .map_err(|error| ImportError::Certificate(error.to_string()))?;
    if first.label != "CERTIFICATE" {
        return Err(ImportError::Certificate(format!("a {} block", first.label)));
    }
    if found.next().is_some() {
        return Err(ImportError::Certificate(
            "more than one PEM block".to_owned(),
        ));
    }
    Ok(first)
}

fn fingerprint_of(cert_pem: &str) -> Option<String> {
    only_certificate(cert_pem)
        .ok()
        .map(|pem| hex(&Sha256::digest(&pem.contents)))
}

fn checked(cert_pem: &str, key_pem: &str, now: SystemTime) -> Result<(String, u64), ImportError> {
    let pem = only_certificate(cert_pem)?;
    let certificate: X509Certificate<'_> = pem
        .parse_x509()
        .map_err(|error| ImportError::Certificate(error.to_string()))?;
    let signs = match certificate.key_usage() {
        Ok(Some(usage)) => usage.value.key_cert_sign(),
        Ok(None) => true,
        Err(_) => false,
    };
    if !certificate.is_ca() || !signs {
        return Err(ImportError::NotAnAuthority);
    }
    if certificate.subject().as_raw() != certificate.issuer().as_raw()
        || certificate.verify_signature(None).is_err()
    {
        return Err(ImportError::NotSelfSigned);
    }
    let key_pem = only_block(key_pem, KEY_BEGIN, KEY_END)
        .ok_or_else(|| ImportError::Key("not one PRIVATE KEY block".to_owned()))?;
    let key = KeyPair::from_pem(key_pem).map_err(|error| ImportError::Key(error.to_string()))?;
    if key.subject_public_key_info() != certificate.public_key().raw {
        return Err(ImportError::OtherKey);
    }
    let now_secs = now
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .ok_or(ImportError::NotInForce)?;
    let validity = certificate.validity();
    if validity.not_before.timestamp() > now_secs || validity.not_after.timestamp() <= now_secs {
        return Err(ImportError::NotInForce);
    }
    Issuer::from_ca_cert_pem(cert_pem.trim(), key)
        .map_err(|error| ImportError::Certificate(error.to_string()))?;
    let not_after_secs =
        u64::try_from(validity.not_after.timestamp()).map_err(|_| ImportError::NotInForce)?;
    Ok((hex(&Sha256::digest(&pem.contents)), not_after_secs))
}

fn expiry_of(cert_pem: &str) -> Option<u64> {
    let pem = only_certificate(cert_pem).ok()?;
    let certificate = pem.parse_x509().ok()?;
    u64::try_from(certificate.validity().not_after.timestamp()).ok()
}

fn stored(error: crate::application::SecretError) -> ImportError {
    ImportError::Store(error.to_string())
}

enum Held {
    Absent,
    Root(RootMaterial),
    Unreadable(String),
}

fn held(secrets: &dyn SandboxSecrets) -> Result<Held, ImportError> {
    let Some(row) = secrets.read(&sandbox_root_ca()).map_err(stored)? else {
        return Ok(Held::Absent);
    };
    Ok(match serde_json::from_slice::<RootMaterial>(&row) {
        Ok(material) => Held::Root(material),
        Err(error) => Held::Unreadable(format!(
            "the stored row is not a root ({:?} at line {} column {})",
            error.classify(),
            error.line(),
            error.column()
        )),
    })
}

fn keep(secrets: &dyn SandboxSecrets, material: RootMaterial) -> Result<(), ImportError> {
    let written = serde_json::to_vec(&material)
        .map(Zeroizing::new)
        .map_err(|error| ImportError::Store(error.to_string()));
    drop(Zeroizing::new(material.key_pem));
    secrets.write(&sandbox_root_ca(), &written?).map_err(stored)
}

pub fn stored_root(secrets: &dyn SandboxSecrets) -> Result<StoredRoot, ImportError> {
    let material = match held(secrets)? {
        Held::Absent => return Ok(StoredRoot::Absent),
        Held::Unreadable(why) => return Ok(StoredRoot::Unreadable(why)),
        Held::Root(material) => material,
    };
    drop(Zeroizing::new(material.key_pem));
    let Some(unrecorded) = material.unrecorded else {
        return Ok(StoredRoot::Recorded);
    };
    let (Some(fingerprint), Some(not_after_secs)) = (
        fingerprint_of(&material.cert_pem),
        expiry_of(&material.cert_pem),
    ) else {
        return Ok(StoredRoot::Unreadable(
            "the stored root's certificate could not be read back".to_owned(),
        ));
    };
    Ok(StoredRoot::Unrecorded(ImportedRoot {
        fingerprint,
        replaced: unrecorded.replaced,
        not_after_secs,
        by: ImportedBy {
            initiator: unrecorded.initiator,
            epoch: unrecorded.epoch,
        },
    }))
}

pub fn import_recorded(secrets: &dyn SandboxSecrets, fingerprint: &str) -> Result<(), ImportError> {
    let Held::Root(mut material) = held(secrets)? else {
        return Ok(());
    };
    if material.unrecorded.is_none()
        || fingerprint_of(&material.cert_pem).as_deref() != Some(fingerprint)
    {
        drop(Zeroizing::new(material.key_pem));
        return Ok(());
    }
    material.unrecorded = None;
    keep(secrets, material)
}

pub fn import_root(
    secrets: &dyn SandboxSecrets,
    cert_pem: &str,
    key_pem: &str,
    now: SystemTime,
    by: &ImportedBy,
) -> Result<ImportedRoot, ImportError> {
    let (fingerprint, not_after_secs) = checked(cert_pem, key_pem, now)?;
    let replaced = match held(secrets)? {
        Held::Absent | Held::Unreadable(_) => None,
        Held::Root(material) => {
            drop(Zeroizing::new(material.key_pem));
            let replaced = fingerprint_of(&material.cert_pem);
            if material.unrecorded.is_some() {
                return Err(ImportError::Unrecorded(
                    replaced.unwrap_or_else(|| "(unreadable)".to_owned()),
                ));
            }
            replaced
        }
    };
    keep(
        secrets,
        RootMaterial {
            cert_pem: format!("{}\n", cert_pem.trim()),
            key_pem: format!("{}\n", key_pem.trim()),
            unrecorded: Some(Unrecorded {
                initiator: by.initiator.clone(),
                epoch: by.epoch,
                replaced: replaced.clone(),
            }),
        },
    )?;
    Ok(ImportedRoot {
        fingerprint,
        replaced,
        not_after_secs,
        by: by.clone(),
    })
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
