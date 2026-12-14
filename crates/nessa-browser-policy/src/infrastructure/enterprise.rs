//! The enterprise auth file: host patterns, subjects, and fingerprints.
//!
//! A key, a passphrase, and any other unknown field is a fault code. The
//! fault does not store the field's text.

use std::fmt;

use serde_json::{Map, Value};

use crate::domain::{
    ClientOffer, CookieHelpers, EnterpriseAuth, Fingerprint, SubjectName, MAX_CLIENT_CERTIFICATES,
    MAX_KERBEROS_HOSTS, MAX_SUBJECT_BYTES,
};
use nessa_host_pattern::{HostPattern, PatternSet, MAX_PATTERNS};

use super::json;

/// Why an enterprise file did not yield what it asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnterpriseFault {
    /// The text is not one JSON object this decoder accepts.
    Document,
    /// A top-level field is not part of this file.
    UnknownField,
    /// One certificate entry is not an object.
    CertificateShape {
        /// Index in `clientCertificates`.
        index: usize,
    },
    /// One certificate entry names a field that can hold key material.
    CertificateMaterial {
        /// Index in `clientCertificates`.
        index: usize,
    },
    /// One certificate entry has no usable host.
    CertificateHosts {
        /// Index in `clientCertificates`.
        index: usize,
    },
    /// One certificate entry has no usable subject or issuer.
    CertificateSubject {
        /// Index in `clientCertificates`.
        index: usize,
    },
    /// One certificate entry has no usable fingerprint, or repeats one.
    CertificateFingerprint {
        /// Index in `clientCertificates`.
        index: usize,
    },
    /// `clientCertificates` is longer than [`MAX_CLIENT_CERTIFICATES`].
    TooManyCertificates,
    /// `kerberosHosts` is not an array.
    KerberosShape,
    /// One Kerberos host did not parse.
    KerberosHost {
        /// Index in `kerberosHosts`.
        index: usize,
    },
    /// `kerberosHosts` is longer than [`MAX_KERBEROS_HOSTS`].
    TooManyKerberosHosts,
    /// `cookieHelpers` is not an array, or is longer than
    /// [`crate::domain::MAX_COOKIE_HELPERS`].
    CookieHelpersShape,
    /// One cookie helper entry did not have the expected shape.
    CookieHelper {
        /// Index in `cookieHelpers`.
        index: usize,
    },
    /// One cookie helper lists a host an earlier helper lists.
    CookieHelperRepeatsHost {
        /// Index in `cookieHelpers`.
        index: usize,
    },
}

impl fmt::Display for EnterpriseFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Document => "enterprise auth document",
            Self::UnknownField => "enterprise auth field",
            Self::CertificateShape { .. } => "client certificate shape",
            Self::CertificateMaterial { .. } => "client certificate material",
            Self::CertificateHosts { .. } => "client certificate hosts",
            Self::CertificateSubject { .. } => "client certificate subject",
            Self::CertificateFingerprint { .. } => "client certificate fingerprint",
            Self::TooManyCertificates => "too many client certificates",
            Self::KerberosShape => "kerberos hosts",
            Self::KerberosHost { .. } => "kerberos host",
            Self::TooManyKerberosHosts => "too many kerberos hosts",
            Self::CookieHelpersShape => "cookie helpers",
            Self::CookieHelper { .. } => "cookie helper",
            Self::CookieHelperRepeatsHost { .. } => "cookie helper host repeated",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for EnterpriseFault {}

/// An enterprise file decoded as far as it was safe.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedEnterpriseAuth {
    auth: EnterpriseAuth,
    kerberos: Vec<HostPattern>,
    helpers: CookieHelpers,
    faults: Vec<EnterpriseFault>,
}

impl DecodedEnterpriseAuth {
    /// Client certificates that parsed. Material is not loaded yet.
    pub fn auth(&self) -> &EnterpriseAuth {
        &self.auth
    }

    /// Kerberos hosts that parsed, before the allowlist intersection.
    pub fn kerberos(&self) -> &[HostPattern] {
        &self.kerberos
    }

    /// Cookie helpers that parsed.
    pub fn cookie_helpers(&self) -> &CookieHelpers {
        &self.helpers
    }

    /// Faults, in the order they were found.
    pub fn faults(&self) -> &[EnterpriseFault] {
        &self.faults
    }

    fn empty(fault: EnterpriseFault) -> Self {
        Self {
            auth: EnterpriseAuth::empty(),
            kerberos: Vec::new(),
            helpers: CookieHelpers::empty(),
            faults: vec![fault],
        }
    }
}

/// Decode one enterprise file.
///
/// This does not panic. A document that is not JSON, repeats a key, or
/// names an unknown top-level field yields no offers and no Kerberos hosts.
pub fn decode_enterprise_auth(text: &str) -> DecodedEnterpriseAuth {
    if json::scan(text).is_err() {
        return DecodedEnterpriseAuth::empty(EnterpriseFault::Document);
    }
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => return DecodedEnterpriseAuth::empty(EnterpriseFault::Document),
    };
    let object = match value {
        Value::Object(object) => object,
        _ => return DecodedEnterpriseAuth::empty(EnterpriseFault::Document),
    };
    for key in object.keys() {
        if key != "clientCertificates" && key != "kerberosHosts" && key != "cookieHelpers" {
            return DecodedEnterpriseAuth::empty(EnterpriseFault::UnknownField);
        }
    }
    let mut faults = Vec::new();
    let auth = match object.get("clientCertificates") {
        None | Some(Value::Null) => EnterpriseAuth::empty(),
        Some(value) => certificates_of(value, &mut faults),
    };
    let kerberos = match object.get("kerberosHosts") {
        None | Some(Value::Null) => Vec::new(),
        Some(value) => kerberos_of(value, &mut faults),
    };
    let helpers = match object.get("cookieHelpers") {
        None | Some(Value::Null) => CookieHelpers::empty(),
        Some(value) => super::cookie_helper::helpers_of(value, &mut faults),
    };
    DecodedEnterpriseAuth {
        auth,
        kerberos,
        helpers,
        faults,
    }
}

fn certificates_of(value: &Value, faults: &mut Vec<EnterpriseFault>) -> EnterpriseAuth {
    let entries = match value {
        Value::Array(entries) => entries,
        _ => {
            faults.push(EnterpriseFault::CertificateShape { index: 0 });
            return EnterpriseAuth::empty();
        }
    };
    if entries.len() > MAX_CLIENT_CERTIFICATES {
        faults.push(EnterpriseFault::TooManyCertificates);
        return EnterpriseAuth::empty();
    }
    let mut offers = Vec::new();
    let mut seen = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Some(offer) = one_certificate(index, entry, &seen, faults) else {
            continue;
        };
        seen.push(offer.fingerprint());
        offers.push(offer);
    }
    EnterpriseAuth::try_from_offers(offers).unwrap_or_else(EnterpriseAuth::empty)
}

fn one_certificate(
    index: usize,
    entry: &Value,
    seen: &[Fingerprint],
    faults: &mut Vec<EnterpriseFault>,
) -> Option<ClientOffer> {
    let Value::Object(object) = entry else {
        faults.push(EnterpriseFault::CertificateShape { index });
        return None;
    };
    for key in object.keys() {
        if !matches!(key.as_str(), "fingerprint" | "hosts" | "issuer" | "subject") {
            faults.push(EnterpriseFault::CertificateMaterial { index });
            return None;
        }
    }
    let hosts = match hosts_of(object) {
        Ok(hosts) => hosts,
        Err(()) => {
            faults.push(EnterpriseFault::CertificateHosts { index });
            return None;
        }
    };
    let subject = match object.get("subject") {
        Some(Value::String(text)) => match SubjectName::parse(text) {
            Some(subject) => subject,
            None => {
                faults.push(EnterpriseFault::CertificateSubject { index });
                return None;
            }
        },
        _ => {
            faults.push(EnterpriseFault::CertificateSubject { index });
            return None;
        }
    };
    let issuer = match object.get("issuer") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => match SubjectName::parse(text) {
            Some(issuer) => Some(issuer),
            None => {
                faults.push(EnterpriseFault::CertificateSubject { index });
                return None;
            }
        },
        Some(_) => {
            faults.push(EnterpriseFault::CertificateSubject { index });
            return None;
        }
    };
    let fingerprint = match object.get("fingerprint") {
        Some(Value::String(text)) => match Fingerprint::parse_hex(text) {
            Some(fingerprint) if !seen.contains(&fingerprint) => fingerprint,
            _ => {
                faults.push(EnterpriseFault::CertificateFingerprint { index });
                return None;
            }
        },
        _ => {
            faults.push(EnterpriseFault::CertificateFingerprint { index });
            return None;
        }
    };
    match ClientOffer::new(hosts, subject, issuer, fingerprint, false) {
        Some(offer) => Some(offer),
        None => {
            faults.push(EnterpriseFault::CertificateHosts { index });
            None
        }
    }
}

fn hosts_of(object: &Map<String, Value>) -> Result<PatternSet, ()> {
    let entries = match object.get("hosts") {
        Some(Value::Array(entries)) => entries,
        _ => return Err(()),
    };
    if entries.is_empty() || entries.len() > MAX_PATTERNS.min(8) {
        return Err(());
    }
    let mut patterns = Vec::new();
    for entry in entries {
        let Value::String(text) = entry else {
            return Err(());
        };
        if text.len() > MAX_SUBJECT_BYTES {
            return Err(());
        }
        let pattern = HostPattern::parse(text).map_err(|_| ())?;
        if pattern.is_single_label_wildcard() {
            return Err(());
        }
        patterns.push(pattern);
    }
    let set = PatternSet::new(patterns).map_err(|_| ())?;
    if set.is_empty() {
        return Err(());
    }
    Ok(set)
}

fn kerberos_of(value: &Value, faults: &mut Vec<EnterpriseFault>) -> Vec<HostPattern> {
    let entries = match value {
        Value::Array(entries) => entries,
        _ => {
            faults.push(EnterpriseFault::KerberosShape);
            return Vec::new();
        }
    };
    if entries.len() > MAX_KERBEROS_HOSTS {
        faults.push(EnterpriseFault::TooManyKerberosHosts);
        return Vec::new();
    }
    let mut hosts = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Value::String(text) = entry else {
            faults.push(EnterpriseFault::KerberosHost { index });
            continue;
        };
        if text.len() > MAX_SUBJECT_BYTES {
            faults.push(EnterpriseFault::KerberosHost { index });
            continue;
        }
        match HostPattern::parse(text) {
            Ok(pattern) if !pattern.is_single_label_wildcard() => hosts.push(pattern),
            _ => faults.push(EnterpriseFault::KerberosHost { index }),
        }
    }
    hosts
}

/// JSON for one audit record.
///
/// The object has a fixed set of keys. It does not grow a field for key
/// material.
pub fn encode_tls_audit(record: &crate::domain::TlsAuditRecord) -> String {
    let mut object = Map::new();
    object.insert("host".to_string(), Value::String(record.host().to_string()));
    object.insert("port".to_string(), Value::from(record.port()));
    object.insert("proxy".to_string(), Value::Bool(record.proxy()));
    object.insert("kind".to_string(), Value::String(record.kind().to_string()));
    object.insert(
        "action".to_string(),
        Value::String(record.action().to_string()),
    );
    object.insert(
        "cause".to_string(),
        Value::String(record.cause().to_string()),
    );
    object.insert(
        "initiator".to_string(),
        Value::String(record.initiator().to_string()),
    );
    if let Some(subject) = record.subject() {
        object.insert("subject".to_string(), Value::String(subject.to_string()));
    }
    Value::Object(object).to_string()
}
