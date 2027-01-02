#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod credentials;
pub mod json;
pub mod query;
pub mod rest;
pub mod s3;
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

#[cfg(test)]
mod s3_endpoint_tests {
    use super::s3::S3Bucket;
    use super::{AwsKeys, SecretValue, StaticKeys};
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn a_non_loopback_http_bucket_endpoint_is_refused() {
        let try_bucket = |endpoint| {
            S3Bucket::new(
                "blobs",
                "us-east-1",
                Some(endpoint),
                Arc::new(StaticKeys(AwsKeys {
                    access_key: "AKIDEXAMPLE".to_owned(),
                    secret_key: SecretValue::new("secret"),
                    session_token: None,
                    expires_at_ms: None,
                })),
                Duration::from_secs(5),
            )
        };
        assert!(try_bucket("http://blobs.example").is_err());
        assert!(try_bucket("http://127.0.0.1:4566").is_ok());
        assert!(try_bucket("https://acct.r2.cloudflarestorage.com").is_ok());
    }

    async fn capture_create_bucket_body(region: &str) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let header_end = loop {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0);
                raw.extend_from_slice(&buf[..n]);
                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
            };
            let head = String::from_utf8_lossy(&raw[..header_end]).into_owned();
            let content_length = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while raw.len() < header_end + content_length {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0);
                raw.extend_from_slice(&buf[..n]);
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
            String::from_utf8(raw[header_end..header_end + content_length].to_vec()).unwrap()
        });
        let endpoint = format!("http://{addr}");
        let s3 = S3Bucket::new(
            "blobs",
            region,
            Some(&endpoint),
            Arc::new(StaticKeys(AwsKeys {
                access_key: "AKIDEXAMPLE".to_owned(),
                secret_key: SecretValue::new("secret"),
                session_token: None,
                expires_at_ms: None,
            })),
            Duration::from_secs(5),
        )
        .unwrap();
        s3.create_bucket().await.unwrap();
        handle.join().unwrap()
    }

    #[tokio::test]
    async fn create_bucket_omits_location_constraint_in_us_east_1_and_sends_it_elsewhere() {
        assert_eq!(capture_create_bucket_body("us-east-1").await, "");
        assert_eq!(
            capture_create_bucket_body("eu-west-1").await,
            "<CreateBucketConfiguration><LocationConstraint>eu-west-1</LocationConstraint></CreateBucketConfiguration>"
        );
    }
}
