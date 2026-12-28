//! Browser policy as a value, and the JSON document that carries it.
//!
//! The host matcher in `nessa-host-pattern` decides which names fit the
//! allowlist. This crate adds the proxy, the extra CA certificates, who
//! published the policy, and the revision. It also decides which host may
//! receive an extra CA, a client certificate, or a Kerberos allowlist, and
//! whether a passkey falls back. It does not decide who may publish a
//! policy, and it does not build a webview.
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
    blocked_document, blocked_page_url, ApplyFault, Cause, Decision, EnforcementGate,
    EnforcementRecord, Finished, HelperDesk, HelperRun, HelperStatus, InjectedCookie, Injection,
    InstallFault, Navigated, RunFault, RunId, Surface, APPLY_LIMIT_MS, AUDIT_CAP, BLOCKED_DOWNLOAD,
    BLOCKED_LINK, BLOCKED_SITE, BLOCKED_WINDOW, HELPER_RETRY_MS,
};
pub use domain::{
    audit_record, commit_tls, cookie_values, decide_tls, extra_ca_pem, hook_answer, kerberos_plan,
    leaf_fingerprint, passkey_support, trust_anchors, wire_action, AgentAccess, Allowlist,
    AllowlistError, BrowserAccess, BrowserPolicy, CaBundle, CaCertificate, CertificateError,
    ClientOffer, CookieHelper, CookieHelpers, DesktopOs, EnterpriseAuth, Fingerprint, HelperCookie,
    HelperHost, HookAnswer, KerberosPlan, OrgName, PasskeySupport, PolicyDiff, PolicyRevision,
    PolicySource, ProxyConfig, ProxyError, ProxyScheme, SameSite, SourceError, SubjectName,
    TlsAction, TlsAuditRecord, TlsCause, TlsChallenge, TlsContext, TlsDecision, TlsKind,
    WireAction, MAX_ACCEPTABLE_ISSUERS, MAX_AVAILABLE_CERTIFICATES, MAX_CACHE_SECONDS,
    MAX_CA_CERTIFICATES, MAX_CERTIFICATE_PEM_BYTES, MAX_CLIENT_CERTIFICATES, MAX_COOKIE_HELPERS,
    MAX_COOKIE_VALUE_BYTES, MAX_HELPER_COOKIES, MAX_HELPER_OUTPUT_BYTES, MAX_KERBEROS_HOSTS,
    MAX_ORG_NAME_CHARS, MAX_SUBJECT_BYTES, MIN_CACHE_SECONDS, PASSKEY_FALLBACK_MESSAGE,
};
pub use infrastructure::{
    apply_file, decode_enterprise_auth, decode_policy, encode_cookie_audit, encode_policy,
    encode_tls_audit, install_document, CertificateFault, CookieAudit, DecodedEnterpriseAuth,
    DecodedPolicy, DocumentError, DroppedCertificate, DroppedPattern, EnterpriseFault,
    PatternFault, MAX_DOCUMENT_BYTES,
};
