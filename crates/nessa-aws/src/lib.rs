#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod credentials;
pub mod sigv4;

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
pub struct CredentialsError(pub String);

impl fmt::Display for CredentialsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "no AWS keys to sign with: {}", self.0)
    }
}

impl std::error::Error for CredentialsError {}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn endpoint_host(endpoint: &str) -> Option<&str> {
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))?;
    let default_port = if endpoint.starts_with("https://") {
        ":443"
    } else {
        ":80"
    };
    let rest = rest.strip_suffix(default_port).unwrap_or(rest);
    (!rest.is_empty() && !rest.contains(['/', '@', '?', '#'])).then_some(rest)
}

pub fn install_tls_backend() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

#[cfg(test)]
mod tests {
    use super::endpoint_host;

    #[test]
    fn the_signed_host_leaves_the_default_port_out() {
        assert_eq!(
            endpoint_host("https://kms.example:443"),
            Some("kms.example")
        );
        assert_eq!(endpoint_host("http://127.0.0.1:80"), Some("127.0.0.1"));
        assert_eq!(endpoint_host("http://127.0.0.1:443"), Some("127.0.0.1:443"));
        assert_eq!(endpoint_host("https://kms.example/path"), None);
        assert_eq!(endpoint_host("kms.example"), None);
        assert_eq!(endpoint_host("https://user@kms.example"), None);
    }
}
