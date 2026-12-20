//! The JSON document for a [`crate::BrowserPolicy`].
//!
//! The scanner refuses a repeated key, including one written with a `\u`
//! escape, before a JSON value keeps one of the copies. List entries that
//! do not parse are omitted. A proxy that does not validate refuses the
//! document.

mod cookie_helper;
mod document;
mod enterprise;
mod error;
mod json;
mod publish;

pub use cookie_helper::{encode_cookie_audit, CookieAudit};
pub use document::{
    decode_policy, encode_policy, CertificateFault, DecodedPolicy, DroppedCertificate,
    DroppedPattern, PatternFault,
};
pub use enterprise::{
    decode_enterprise_auth, encode_tls_audit, DecodedEnterpriseAuth, EnterpriseFault,
};
pub use error::DocumentError;
pub use json::MAX_DOCUMENT_BYTES;
pub use publish::{apply_file, install_document};
