use std::fmt;
use std::io::{Read, Write};
use std::time::Duration;

use reqwest::blocking::{Client, ClientBuilder};
use reqwest::redirect::Policy;
use rustls::crypto::CryptoProvider;

use crate::application::{ArchiveSource, SourceFailure, StagedArchive};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

pub const ARCHIVE_TRANSFER_TIMEOUT: Duration = Duration::from_secs(45 * 60);

const SILENCE_TIMEOUT: Duration = Duration::from_secs(60);

const REDIRECT_LIMIT: usize = 10;

const TRANSFER_CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoHttpsClient(String);

impl fmt::Display for NoHttpsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not start an https client: {}", self.0)
    }
}

impl std::error::Error for NoHttpsClient {}

pub struct HttpsArchives {
    client: Client,
}

impl HttpsArchives {
    pub fn new() -> Result<Self, NoHttpsClient> {
        install_tls_backend();
        ClientBuilder::from(reqwest::Client::builder().read_timeout(SILENCE_TIMEOUT))
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(ARCHIVE_TRANSFER_TIMEOUT)
            .https_only(true)
            .redirect(Policy::limited(REDIRECT_LIMIT))
            .user_agent(concat!("nessa/", env!("CARGO_PKG_VERSION")))
            .build()
            .map(|client| Self { client })
            .map_err(|error| NoHttpsClient(error.to_string()))
    }
}

pub fn install_tls_backend() {
    if CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

impl ArchiveSource for HttpsArchives {
    fn download(
        &self,
        url: &str,
        at_most: u64,
        staged: &mut StagedArchive,
    ) -> Result<(), SourceFailure> {
        let mut response = self
            .client
            .get(url)
            .send()
            .map_err(|error| SourceFailure::Unreachable(error.to_string()))?;
        if let Some(refusal) = refusal(response.status().as_u16()) {
            return Err(refusal);
        }
        store(&mut response, staged, at_most)
    }
}

fn refusal(status: u16) -> Option<SourceFailure> {
    (!(200..300).contains(&status)).then_some(SourceFailure::Refused(status))
}

fn store(
    body: &mut impl Read,
    staged: &mut StagedArchive,
    limit: u64,
) -> Result<(), SourceFailure> {
    let mut buffer = vec![0u8; TRANSFER_CHUNK];
    let mut written: u64 = 0;
    loop {
        let read = body
            .read(&mut buffer)
            .map_err(|error| SourceFailure::Unreachable(error.to_string()))?;
        if read == 0 {
            return Ok(());
        }
        written += read as u64;
        if written > limit {
            return Err(SourceFailure::TooLarge(limit));
        }
        staged
            .file_mut()
            .write_all(&buffer[..read])
            .map_err(|error| SourceFailure::NotStored(error.to_string()))?;
        staged.stored(written)?;
    }
}

#[cfg(test)]
#[path = "../../tests/https_archives.rs"]
mod tests;
