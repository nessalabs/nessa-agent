//! The policy value. JSON parsing lives in [`crate::infrastructure`].
//!
//! ```text
//! Allowlist ── nessa_host_pattern::PatternSet
//! ProxyConfig ── scheme, host, port
//! CaBundle ── SHA-256 of each CA's DER
//! PolicyRevision + PolicySource
//!        │
//!        └── BrowserPolicy ── diff_from ──▶ PolicyDiff
//! ```

mod access;
mod browser_access;
mod certificate;
mod error;
mod policy;
mod proxy;
mod revision;
mod source;

pub use access::AgentAccess;
pub use browser_access::BrowserAccess;
pub use certificate::{
    CaBundle, CaCertificate, CertificateError, MAX_CA_CERTIFICATES, MAX_CERTIFICATE_PEM_BYTES,
};
pub use error::AllowlistError;
pub use policy::{Allowlist, BrowserPolicy, PolicyDiff};
pub use proxy::{ProxyConfig, ProxyError, ProxyScheme};
pub use revision::PolicyRevision;
pub use source::{OrgName, PolicySource, SourceError, MAX_ORG_NAME_CHARS};
