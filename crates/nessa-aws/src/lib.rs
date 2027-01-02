#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod credentials;
pub mod json;
pub mod query;
pub mod rest;
pub mod s3;
mod s3_options;
pub mod sigv4;
pub mod transport;
pub mod xml;

pub use credentials::{AwsCredentials, AwsKeys, InstanceRoleKeys, StaticKeys, METADATA_SERVICE};

use std::fmt;

#[derive(Clone, Eq, PartialEq)]
pub struct SecretValue(zeroize::Zeroizing<String>);

impl SecretValue {
    pub fn new(value: impl Into<String>) -> Self {
        Self(zeroize::Zeroizing::new(value.into()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue(<hidden>)")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CredentialsError {
    SignedOut(String),
    Unavailable(String),
}

impl CredentialsError {
    pub fn reason(&self) -> &str {
        match self {
            Self::SignedOut(reason) | Self::Unavailable(reason) => reason,
        }
    }
}

impl fmt::Display for CredentialsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "no AWS keys to sign with: {}", self.reason())
    }
}

impl std::error::Error for CredentialsError {}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn install_tls_backend() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}
