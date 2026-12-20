//! The policy value. JSON parsing lives in [`crate::infrastructure`].
//!
//! ```text
//! Allowlist ── nessa_host_pattern::PatternSet
//! ProxyConfig ── scheme, host, port
//! CaBundle ── SHA-256 of each CA's DER
//! PolicyRevision + PolicySource
//!        │
//!        └── BrowserPolicy ── diff_from ──▶ PolicyDiff
//!
//! TlsChallenge + BrowserPolicy + EnterpriseAuth ──decide_tls──▶ TlsDecision
//! HostPattern list + Allowlist ──kerberos_plan──▶ KerberosPlan
//! ```
//!
//! `decide_tls` and `kerberos_plan` read the policy. They do not decode JSON.

mod access;
mod browser_access;
mod certificate;
mod cookie_helper;
mod enterprise;
mod error;
mod policy;
mod proxy;
mod revision;
mod source;

pub use access::AgentAccess;
pub use browser_access::BrowserAccess;
pub use certificate::{
    leaf_fingerprint, CaBundle, CaCertificate, CertificateError, MAX_CA_CERTIFICATES,
    MAX_CERTIFICATE_PEM_BYTES,
};
pub use cookie_helper::{
    cookie_values, CookieHelper, CookieHelpers, HelperCookie, HelperHost, SameSite,
    MAX_CACHE_SECONDS, MAX_COOKIE_HELPERS, MAX_COOKIE_NAME_BYTES, MAX_COOKIE_VALUE_BYTES,
    MAX_HELPER_ARGS, MAX_HELPER_ARG_BYTES, MAX_HELPER_COMMAND_BYTES, MAX_HELPER_COOKIES,
    MAX_HELPER_HOSTS, MAX_HELPER_OUTPUT_BYTES, MIN_CACHE_SECONDS,
};
pub use enterprise::{
    audit_record, commit_tls, decide_tls, extra_ca_pem, hook_answer, kerberos_plan,
    passkey_support, trust_anchors, wire_action, ClientOffer, DesktopOs, EnterpriseAuth,
    Fingerprint, HookAnswer, KerberosPlan, PasskeySupport, SubjectName, TlsAction, TlsAuditRecord,
    TlsCause, TlsChallenge, TlsContext, TlsDecision, TlsKind, WireAction, MAX_ACCEPTABLE_ISSUERS,
    MAX_AVAILABLE_CERTIFICATES, MAX_CLIENT_CERTIFICATES, MAX_KERBEROS_HOSTS, MAX_SUBJECT_BYTES,
    PASSKEY_FALLBACK_MESSAGE,
};
pub use error::AllowlistError;
pub use policy::{Allowlist, BrowserPolicy, PolicyDiff};
pub use proxy::{ProxyConfig, ProxyError, ProxyScheme};
pub use revision::PolicyRevision;
pub use source::{OrgName, PolicySource, SourceError, MAX_ORG_NAME_CHARS};
