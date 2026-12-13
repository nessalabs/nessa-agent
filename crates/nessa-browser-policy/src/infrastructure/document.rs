use nessa_host_pattern::{HostPattern, MAX_PATTERNS};
use serde_json::{Map, Number, Value};

use crate::domain::{
    AgentAccess, Allowlist, AllowlistError, BrowserAccess, BrowserPolicy, CaBundle, CaCertificate,
    CertificateError, OrgName, PolicyRevision, PolicySource, ProxyConfig, ProxyScheme,
    MAX_CA_CERTIFICATES,
};

use super::{error::DocumentError, json};

/// Why one allowlist entry was omitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatternFault {
    /// The entry is not a string.
    NotText,
    /// The text is not a host pattern.
    Malformed,
    /// The wildcard is `*` or a single label.
    TooBroad,
    /// The host does not normalize.
    NotAHost,
    /// The port is not in range.
    NotAPort,
}

/// Why one certificate entry was omitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CertificateFault {
    /// The entry is not a string.
    NotText,
    /// The text is not one CERTIFICATE block.
    NotPem,
    /// The block is not one X.509 certificate.
    NotCertificate,
    /// The certificate is not a CA.
    NotAnAuthority,
    /// The PEM exceeds the size cap.
    TooLarge,
}

/// One omitted allowlist entry, by its index in the array.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DroppedPattern {
    /// Index in the document array.
    pub index: usize,
    /// Why the entry was omitted.
    pub fault: PatternFault,
}

/// One omitted certificate, by its index in the array.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DroppedCertificate {
    /// Index in the document array.
    pub index: usize,
    /// Why the entry was omitted.
    pub fault: CertificateFault,
}

/// A policy decoded from JSON, plus the list entries that were omitted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedPolicy {
    policy: BrowserPolicy,
    dropped_allowlist: Vec<DroppedPattern>,
    dropped_certificates: Vec<DroppedCertificate>,
}

impl DecodedPolicy {
    /// The policy built from the entries that parsed.
    pub fn policy(&self) -> &BrowserPolicy {
        &self.policy
    }

    /// Allowlist entries that were omitted, in index order.
    pub fn dropped_allowlist(&self) -> &[DroppedPattern] {
        &self.dropped_allowlist
    }

    /// Certificate entries that were omitted, in index order.
    pub fn dropped_certificates(&self) -> &[DroppedCertificate] {
        &self.dropped_certificates
    }
}

/// Decode one policy document.
///
/// A repeated key refuses the document. An allowlist or certificate entry
/// that does not parse is omitted. A proxy object that does not validate
/// refuses the document rather than clearing the proxy.
pub fn decode_policy(text: &str) -> Result<DecodedPolicy, DocumentError> {
    json::scan(text)?;
    let value: Value = serde_json::from_str(text).map_err(|_| DocumentError::NotJson)?;
    let object = match value {
        Value::Object(object) => object,
        _ => return Err(DocumentError::NotAnObject),
    };
    policy_from_object(&object)
}

/// The canonical JSON document for `policy`.
pub fn encode_policy(policy: &BrowserPolicy) -> String {
    serde_json::to_string(&policy_value(policy))
        .unwrap_or_else(|error| panic!("encoding a policy document: {error}"))
}

fn policy_from_object(object: &Map<String, Value>) -> Result<DecodedPolicy, DocumentError> {
    for key in object.keys() {
        if !matches!(
            key.as_str(),
            "agentAccess"
                | "allowlist"
                | "browserAccess"
                | "caBundle"
                | "proxy"
                | "revision"
                | "source"
        ) {
            return Err(DocumentError::UnknownField);
        }
    }
    let revision = match object.get("revision") {
        Some(value) => revision_of(value)?,
        None => return Err(DocumentError::MissingField),
    };
    let source = match object.get("source") {
        Some(value) => source_of(value)?,
        None => return Err(DocumentError::MissingField),
    };
    let (allowlist, dropped_allowlist) = match object.get("allowlist") {
        Some(value) => allowlist_of(value)?,
        None => return Err(DocumentError::MissingField),
    };
    let agent_access = match object.get("agentAccess") {
        Some(value) => access_of(value)?,
        None => return Err(DocumentError::MissingField),
    };
    let browser_access = match object.get("browserAccess") {
        None => BrowserAccess::Full,
        Some(value) => browser_access_of(value)?,
    };
    let proxy = match object.get("proxy") {
        None | Some(Value::Null) => None,
        Some(value) => Some(proxy_of(value)?),
    };
    let (ca_bundle, dropped_certificates) = match object.get("caBundle") {
        None => (CaBundle::empty(), Vec::new()),
        Some(value) => certificates_of(value)?,
    };
    Ok(DecodedPolicy {
        policy: BrowserPolicy::new(
            revision,
            source,
            allowlist,
            proxy,
            ca_bundle,
            agent_access,
            browser_access,
        ),
        dropped_allowlist,
        dropped_certificates,
    })
}

fn u64_number(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) if number.is_u64() => number.as_u64(),
        _ => None,
    }
}

fn revision_of(value: &Value) -> Result<PolicyRevision, DocumentError> {
    u64_number(value)
        .map(PolicyRevision::new)
        .ok_or(DocumentError::InvalidRevision)
}

fn source_of(value: &Value) -> Result<PolicySource, DocumentError> {
    let object = object_fields(value, &["kind", "orgName"])?;
    let kind = match object.get("kind") {
        Some(Value::String(kind)) => kind.as_str(),
        _ => return Err(DocumentError::InvalidSource),
    };
    match kind {
        "local" => {
            if object.contains_key("orgName") {
                return Err(DocumentError::InvalidSource);
            }
            Ok(PolicySource::Local)
        }
        "orgManaged" => {
            let name = match object.get("orgName") {
                Some(Value::String(name)) => name.as_str(),
                _ => return Err(DocumentError::InvalidSource),
            };
            let org_name = OrgName::new(name).map_err(|_| DocumentError::InvalidSource)?;
            Ok(PolicySource::OrgManaged { org_name })
        }
        _ => Err(DocumentError::InvalidSource),
    }
}

fn access_of(value: &Value) -> Result<AgentAccess, DocumentError> {
    match value {
        Value::String(text) => AgentAccess::parse(text).ok_or(DocumentError::InvalidAgentAccess),
        _ => Err(DocumentError::InvalidAgentAccess),
    }
}

fn browser_access_of(value: &Value) -> Result<BrowserAccess, DocumentError> {
    match value {
        Value::String(text) => {
            BrowserAccess::parse(text).ok_or(DocumentError::InvalidBrowserAccess)
        }
        _ => Err(DocumentError::InvalidBrowserAccess),
    }
}

fn allowlist_of(value: &Value) -> Result<(Allowlist, Vec<DroppedPattern>), DocumentError> {
    let entries = match value {
        Value::Array(entries) => entries,
        _ => return Err(DocumentError::AllowlistShape),
    };
    if entries.len() > MAX_PATTERNS {
        return Err(DocumentError::TooManyAllowlistEntries);
    }
    let mut patterns = Vec::new();
    let mut dropped = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Value::String(text) = entry else {
            dropped.push(DroppedPattern {
                index,
                fault: PatternFault::NotText,
            });
            continue;
        };
        match HostPattern::parse(text) {
            Ok(pattern) => patterns.push(pattern),
            Err(error) => dropped.push(DroppedPattern {
                index,
                fault: pattern_fault(error),
            }),
        }
    }
    let allowlist = Allowlist::try_from_patterns(patterns).map_err(allowlist_error)?;
    Ok((allowlist, dropped))
}

fn allowlist_error(error: AllowlistError) -> DocumentError {
    match error {
        AllowlistError::TooBroad => DocumentError::AllowlistShape,
        AllowlistError::TooMany => DocumentError::TooManyAllowlistEntries,
    }
}

fn pattern_fault(error: nessa_host_pattern::PatternError) -> PatternFault {
    match error {
        nessa_host_pattern::PatternError::Malformed => PatternFault::Malformed,
        nessa_host_pattern::PatternError::TooBroad => PatternFault::TooBroad,
        nessa_host_pattern::PatternError::NotAHost => PatternFault::NotAHost,
        nessa_host_pattern::PatternError::NotAPort => PatternFault::NotAPort,
    }
}

fn proxy_of(value: &Value) -> Result<ProxyConfig, DocumentError> {
    let object =
        object_fields(value, &["host", "kind", "port"]).map_err(|_| DocumentError::InvalidProxy)?;
    if object.len() != 3 {
        return Err(DocumentError::InvalidProxy);
    }
    let kind = match object.get("kind") {
        Some(Value::String(kind)) => kind.as_str(),
        _ => return Err(DocumentError::InvalidProxy),
    };
    let Some(scheme) = ProxyScheme::parse(kind) else {
        return Err(DocumentError::InvalidProxy);
    };
    let host = match object.get("host") {
        Some(Value::String(host)) => nessa_host_pattern::EndpointHost::parse(host)
            .map_err(|_| DocumentError::InvalidProxy)?,
        _ => return Err(DocumentError::InvalidProxy),
    };
    let port = match object.get("port").and_then(u64_number) {
        Some(raw) => u16::try_from(raw).map_err(|_| DocumentError::InvalidProxy)?,
        None => return Err(DocumentError::InvalidProxy),
    };
    ProxyConfig::new(scheme, host, port).map_err(|_| DocumentError::InvalidProxy)
}

fn certificates_of(value: &Value) -> Result<(CaBundle, Vec<DroppedCertificate>), DocumentError> {
    let entries = match value {
        Value::Array(entries) => entries,
        _ => return Err(DocumentError::CertificateShape),
    };
    if entries.len() > MAX_CA_CERTIFICATES {
        return Err(DocumentError::TooManyCertificates);
    }
    let mut certificates = Vec::new();
    let mut dropped = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Value::String(text) = entry else {
            dropped.push(DroppedCertificate {
                index,
                fault: CertificateFault::NotText,
            });
            continue;
        };
        match CaCertificate::parse_pem(text) {
            Ok(certificate) => certificates.push(certificate),
            Err(error) => dropped.push(DroppedCertificate {
                index,
                fault: certificate_fault(error)?,
            }),
        }
    }
    let bundle = CaBundle::try_from_certificates(certificates)
        .map_err(|_| DocumentError::TooManyCertificates)?;
    Ok((bundle, dropped))
}

fn certificate_fault(error: CertificateError) -> Result<CertificateFault, DocumentError> {
    match error {
        CertificateError::NotPem => Ok(CertificateFault::NotPem),
        CertificateError::NotCertificate => Ok(CertificateFault::NotCertificate),
        CertificateError::NotAnAuthority => Ok(CertificateFault::NotAnAuthority),
        CertificateError::TooLarge => Ok(CertificateFault::TooLarge),
        CertificateError::TooMany => Err(DocumentError::TooManyCertificates),
    }
}

fn object_fields<'a>(
    value: &'a Value,
    allowed: &[&str],
) -> Result<&'a Map<String, Value>, DocumentError> {
    let Value::Object(object) = value else {
        return Err(DocumentError::InvalidSource);
    };
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(DocumentError::UnknownField);
    }
    Ok(object)
}

fn policy_value(policy: &BrowserPolicy) -> Value {
    let mut object = Map::new();
    object.insert(
        "agentAccess".to_owned(),
        Value::String(policy.agent_access().as_str().to_owned()),
    );
    object.insert(
        "browserAccess".to_owned(),
        Value::String(policy.browser_access().as_str().to_owned()),
    );
    object.insert(
        "allowlist".to_owned(),
        Value::Array(
            policy
                .allowlist()
                .iter()
                .map(|pattern| Value::String(pattern.to_string()))
                .collect(),
        ),
    );
    object.insert(
        "caBundle".to_owned(),
        Value::Array(
            policy
                .ca_bundle()
                .iter()
                .map(|certificate| Value::String(certificate.to_pem()))
                .collect(),
        ),
    );
    object.insert("proxy".to_owned(), proxy_value(policy.proxy()));
    object.insert(
        "revision".to_owned(),
        Value::Number(Number::from(policy.revision().get())),
    );
    object.insert("source".to_owned(), source_value(policy.source()));
    Value::Object(object)
}

fn source_value(source: &PolicySource) -> Value {
    let mut object = Map::new();
    match source {
        PolicySource::Local => {
            object.insert("kind".to_owned(), Value::String("local".to_owned()));
        }
        PolicySource::OrgManaged { org_name } => {
            object.insert("kind".to_owned(), Value::String("orgManaged".to_owned()));
            object.insert(
                "orgName".to_owned(),
                Value::String(org_name.as_str().to_owned()),
            );
        }
    }
    Value::Object(object)
}

fn proxy_value(proxy: Option<&ProxyConfig>) -> Value {
    let Some(proxy) = proxy else {
        return Value::Null;
    };
    let mut object = Map::new();
    object.insert("host".to_owned(), Value::String(proxy.wry_host()));
    object.insert(
        "kind".to_owned(),
        Value::String(proxy.scheme().as_str().to_owned()),
    );
    object.insert("port".to_owned(), Value::Number(Number::from(proxy.port())));
    Value::Object(object)
}

#[cfg(test)]
mod error_mapping {
    use super::{allowlist_error, certificate_fault, CertificateFault, DocumentError};
    use crate::domain::{AllowlistError, CertificateError};

    #[test]
    fn spec_bropol_002_error_mapping() {
        assert_eq!(
            allowlist_error(AllowlistError::TooBroad),
            DocumentError::AllowlistShape
        );
        assert_eq!(
            allowlist_error(AllowlistError::TooMany),
            DocumentError::TooManyAllowlistEntries
        );
        assert_eq!(
            certificate_fault(CertificateError::TooMany),
            Err(DocumentError::TooManyCertificates)
        );
        assert_eq!(
            certificate_fault(CertificateError::NotPem),
            Ok(CertificateFault::NotPem)
        );
    }
}
