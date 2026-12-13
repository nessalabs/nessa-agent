use std::{
    cmp::Ordering,
    collections::BTreeSet,
    fmt,
    hash::{Hash, Hasher},
};

use sha2::{Digest, Sha256};
use x509_parser::certificate::X509Certificate;
use x509_parser::pem::Pem;
use x509_parser::prelude::FromDer;

/// Largest PEM text accepted for one certificate.
pub const MAX_CERTIFICATE_PEM_BYTES: usize = 64 * 1024;

/// Most certificates one bundle accepts before duplicates collapse.
pub const MAX_CA_CERTIFICATES: usize = 32;

/// Why PEM text was not an extra CA certificate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CertificateError {
    /// The text is not one CERTIFICATE block.
    NotPem,
    /// The block does not parse as one X.509 certificate.
    NotCertificate,
    /// The certificate is not a CA.
    NotAnAuthority,
    /// The PEM is longer than [`MAX_CERTIFICATE_PEM_BYTES`].
    TooLarge,
    /// More certificates were offered than [`MAX_CA_CERTIFICATES`].
    TooMany,
}

impl fmt::Display for CertificateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NotPem => "not one certificate pem",
            Self::NotCertificate => "not an x509 certificate",
            Self::NotAnAuthority => "certificate is not a ca",
            Self::TooLarge => "certificate pem is too large",
            Self::TooMany => "too many ca certificates",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for CertificateError {}

/// SHA-256 of the first CERTIFICATE block.
///
/// The block does not have to be a CA. A PEM that also carries a private
/// key is rejected, so a key file cannot be read as a certificate.
pub fn leaf_fingerprint(pem: &str) -> Result<[u8; 32], CertificateError> {
    if pem.len() > MAX_CERTIFICATE_PEM_BYTES || pem.contains("PRIVATE KEY") {
        return Err(CertificateError::NotCertificate);
    }
    let der = first_certificate_der(pem)?;
    Ok(Sha256::digest(&der).into())
}

fn first_certificate_der(pem: &str) -> Result<Vec<u8>, CertificateError> {
    let trimmed = pem.trim();
    if !trimmed.contains("-----BEGIN CERTIFICATE-----") {
        return Err(CertificateError::NotPem);
    }
    let mut blocks = Pem::iter_from_buffer(trimmed.as_bytes());
    let block = blocks
        .next()
        .ok_or(CertificateError::NotPem)?
        .map_err(|_| CertificateError::NotPem)?;
    if block.label != "CERTIFICATE" {
        return Err(CertificateError::NotPem);
    }
    let (rest, _certificate) =
        X509Certificate::from_der(&block.contents).map_err(|_| CertificateError::NotCertificate)?;
    if !rest.is_empty() || block.contents.is_empty() {
        return Err(CertificateError::NotCertificate);
    }
    Ok(block.contents)
}

/// One extra CA, stored as the DER encoding.
///
/// Equality is the SHA-256 of that encoding. PEM whitespace is not part of the value.
#[derive(Clone, Debug)]
pub struct CaCertificate {
    fingerprint: [u8; 32],
    der: Vec<u8>,
}

impl CaCertificate {
    /// Parse one PEM CERTIFICATE block that is an X.509 CA.
    pub fn parse_pem(pem: &str) -> Result<Self, CertificateError> {
        if pem.len() > MAX_CERTIFICATE_PEM_BYTES {
            return Err(CertificateError::TooLarge);
        }
        let trimmed = pem.trim();
        let one_block = trimmed.starts_with("-----BEGIN CERTIFICATE-----")
            && trimmed.ends_with("-----END CERTIFICATE-----")
            && trimmed.matches("-----BEGIN").count() == 1;
        if !one_block {
            return Err(CertificateError::NotPem);
        }
        let mut blocks = Pem::iter_from_buffer(trimmed.as_bytes());
        let block = blocks
            .next()
            .ok_or(CertificateError::NotPem)?
            .map_err(|_| CertificateError::NotPem)?;
        if block.label != "CERTIFICATE" || blocks.next().is_some() {
            return Err(CertificateError::NotPem);
        }
        let (rest, certificate) = X509Certificate::from_der(&block.contents)
            .map_err(|_| CertificateError::NotCertificate)?;
        if !rest.is_empty() {
            return Err(CertificateError::NotCertificate);
        }
        if !certificate.is_ca() {
            return Err(CertificateError::NotAnAuthority);
        }
        let der = block.contents;
        if der.is_empty() {
            return Err(CertificateError::NotCertificate);
        }
        let fingerprint = Sha256::digest(&der).into();
        Ok(Self { fingerprint, der })
    }

    /// SHA-256 of the DER encoding.
    pub fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }

    /// The DER encoding.
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// PEM with 64-character base64 lines.
    pub fn to_pem(&self) -> String {
        let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &self.der);
        let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
        let bytes = encoded.as_bytes();
        let mut offset = 0;
        while offset < bytes.len() {
            let end = (offset + 64).min(bytes.len());
            for byte in &bytes[offset..end] {
                pem.push(char::from(*byte));
            }
            pem.push('\n');
            offset = end;
        }
        pem.push_str("-----END CERTIFICATE-----\n");
        pem
    }
}

impl PartialEq for CaCertificate {
    fn eq(&self, other: &Self) -> bool {
        self.fingerprint == other.fingerprint
    }
}

impl Eq for CaCertificate {}

impl Ord for CaCertificate {
    fn cmp(&self, other: &Self) -> Ordering {
        self.fingerprint.cmp(&other.fingerprint)
    }
}

impl PartialOrd for CaCertificate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for CaCertificate {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.fingerprint.hash(state);
    }
}

/// Extra CA certificates, ordered by fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaBundle {
    certificates: BTreeSet<CaCertificate>,
}

impl CaBundle {
    /// An empty bundle.
    pub fn empty() -> Self {
        Self {
            certificates: BTreeSet::new(),
        }
    }

    /// Build a bundle. More than [`MAX_CA_CERTIFICATES`] inputs is an error.
    /// The same fingerprint once is one certificate.
    pub fn try_from_certificates(
        certificates: impl IntoIterator<Item = CaCertificate>,
    ) -> Result<Self, CertificateError> {
        let mut collected = Vec::new();
        for certificate in certificates {
            if collected.len() == MAX_CA_CERTIFICATES {
                return Err(CertificateError::TooMany);
            }
            collected.push(certificate);
        }
        Ok(Self {
            certificates: collected.into_iter().collect(),
        })
    }

    /// How many distinct certificates the bundle holds.
    pub fn len(&self) -> usize {
        self.certificates.len()
    }

    /// Whether [`Self::len`] is zero.
    pub fn is_empty(&self) -> bool {
        self.certificates.is_empty()
    }

    /// Certificates in fingerprint order.
    pub fn iter(&self) -> impl Iterator<Item = &CaCertificate> {
        self.certificates.iter()
    }
}

impl Default for CaBundle {
    fn default() -> Self {
        Self::empty()
    }
}
