//! Browser HTTP sign-in, cookie parsing, and origin checks.
//! HTTPS cookies and loopback development cookies remain separate.
mod http;

#[cfg(test)]
pub use http::encode_session_id;
pub use http::{check, claim, login, logout, new_login_code, Claim, Login};
