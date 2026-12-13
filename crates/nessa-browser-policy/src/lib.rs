//! Browser policy as a value, and the JSON document that carries it.
//!
//! The host matcher in `nessa-host-pattern` decides which names fit the
//! allowlist. This crate adds the proxy, the extra CA certificates, who
//! published the policy, and the revision. It does not decide who may
//! publish one, and it does not build a webview.
//!
//! ```text
//! JSON ──document::decode_policy──▶ BrowserPolicy
//!                                      │
//!                    is_shrink / diff_from
//!                                      │
//!                                      ▼
//!                               PolicyDiff
//!                    close_and_reopen: allowlist covers less
//!                    close_apply_reopen: proxy or CA bundle differs
//! ```
//!
//! A list entry that does not parse is omitted and reported by index.
//! A proxy that wry would unwrap on macOS refuses the document.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::{
    blocked_document, blocked_page_url, Cause, Decision, EnforcementGate, EnforcementRecord,
    InstallFault, Surface, AUDIT_CAP, BLOCKED_DOWNLOAD, BLOCKED_SITE, BLOCKED_WINDOW,
};
pub use domain::{
    AgentAccess, Allowlist, AllowlistError, BrowserAccess, BrowserPolicy, CaBundle, CaCertificate,
    CertificateError, OrgName, PolicyDiff, PolicyRevision, PolicySource, ProxyConfig, ProxyError,
    ProxyScheme, SourceError, MAX_CA_CERTIFICATES, MAX_CERTIFICATE_PEM_BYTES, MAX_ORG_NAME_CHARS,
};
pub use infrastructure::{
    apply_file, decode_policy, encode_policy, install_document, CertificateFault, DecodedPolicy,
    DocumentError, DroppedCertificate, DroppedPattern, PatternFault, MAX_DOCUMENT_BYTES,
};
