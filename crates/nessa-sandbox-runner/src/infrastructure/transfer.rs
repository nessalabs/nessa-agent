use std::{path::Path, time::Duration};

use futures_util::StreamExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const MAX_FETCH_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug)]
pub enum TransferError {
    Refused(u16),
    UnsupportedUrl,
    TooLarge { max_bytes: u64 },
    Network(String),
    Io(std::io::Error),
}

impl std::fmt::Display for TransferError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(status) => write!(formatter, "the blob store answered {status}"),
            Self::UnsupportedUrl => formatter.write_str("unsupported transfer url"),
            Self::TooLarge { max_bytes } => {
                write!(formatter, "transfer exceeded {max_bytes} bytes")
            }
            Self::Network(error) => write!(formatter, "transfer: {error}"),
            Self::Io(error) => write!(formatter, "transfer: {error}"),
        }
    }
}

impl std::error::Error for TransferError {}

impl From<std::io::Error> for TransferError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

fn client() -> Result<reqwest::Client, TransferError> {
    nessa_https_archives::infrastructure::https_archives::install_tls_backend();
    reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| TransferError::Network(error.to_string()))
}

pub async fn upload(file: &Path, url: &str, allow_file: bool) -> Result<(), TransferError> {
    if let Some(target) = url.strip_prefix("file://") {
        if !allow_file {
            return Err(TransferError::UnsupportedUrl);
        }
        tokio::fs::copy(file, target).await?;
        return Ok(());
    }
    if !url.starts_with("https://") {
        return Err(TransferError::UnsupportedUrl);
    }
    let length = tokio::fs::metadata(file).await?.len();
    let body = tokio::fs::File::open(file).await?;
    let stream = tokio_util_stream(body);
    let answer = client()?
        .put(url)
        .header("content-length", length)
        .body(reqwest::Body::wrap_stream(stream))
        .send()
        .await
        .map_err(|error| TransferError::Network(error.to_string()))?;
    if answer.status().is_success() {
        Ok(())
    } else {
        Err(TransferError::Refused(answer.status().as_u16()))
    }
}

fn tokio_util_stream(
    file: tokio::fs::File,
) -> impl futures_util::Stream<Item = std::io::Result<Vec<u8>>> {
    futures_util::stream::unfold(file, |mut file| async move {
        let mut buffer = vec![0; 256 * 1024];
        match file.read(&mut buffer).await {
            Ok(0) => None,
            Ok(read) => {
                buffer.truncate(read);
                Some((Ok(buffer), file))
            }
            Err(error) => Some((Err(error), file)),
        }
    })
}

async fn copy_bounded(
    source: &str,
    destination: &Path,
    max_bytes: u64,
) -> Result<(), TransferError> {
    let mut input = tokio::fs::File::open(source).await?;
    let mut out = tokio::fs::File::create(destination).await?;
    let mut written = 0u64;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = input.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        written = written.saturating_add(read as u64);
        if written > max_bytes {
            drop(out);
            let _ = tokio::fs::remove_file(destination).await;
            return Err(TransferError::TooLarge { max_bytes });
        }
        out.write_all(&buffer[..read]).await?;
    }
    out.flush().await?;
    Ok(())
}

pub async fn fetch(
    url: &str,
    destination: &Path,
    allow_file: bool,
    max_bytes: u64,
) -> Result<(), TransferError> {
    if let Some(source) = url.strip_prefix("file://") {
        if !allow_file {
            return Err(TransferError::UnsupportedUrl);
        }
        return copy_bounded(source, destination, max_bytes).await;
    }
    if !url.starts_with("https://") {
        return Err(TransferError::UnsupportedUrl);
    }
    let answer = client()?
        .get(url)
        .send()
        .await
        .map_err(|error| TransferError::Network(error.to_string()))?;
    if !answer.status().is_success() {
        return Err(TransferError::Refused(answer.status().as_u16()));
    }
    if answer.content_length().is_some_and(|len| len > max_bytes) {
        return Err(TransferError::TooLarge { max_bytes });
    }
    let mut out = tokio::fs::File::create(destination).await?;
    let mut body = answer.bytes_stream();
    let mut written = 0u64;
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|error| TransferError::Network(error.to_string()))?;
        written = written.saturating_add(chunk.len() as u64);
        if written > max_bytes {
            drop(out);
            let _ = tokio::fs::remove_file(destination).await;
            return Err(TransferError::TooLarge { max_bytes });
        }
        out.write_all(&chunk).await?;
    }
    out.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn file_urls_are_rejected_in_system_mode() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.bin");
        let dst = dir.path().join("dst.bin");
        std::fs::write(&src, b"hello").unwrap();
        let url = format!("file://{}", src.display());
        assert!(matches!(
            fetch(&url, &dst, false, 1024).await,
            Err(TransferError::UnsupportedUrl)
        ));
        assert!(!dst.exists());
        assert!(matches!(
            upload(&src, &format!("file://{}", dst.display()), false).await,
            Err(TransferError::UnsupportedUrl)
        ));
        assert!(!dst.exists());
    }

    #[tokio::test]
    async fn fetch_enforces_streaming_byte_cap_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("big.bin");
        let dst = dir.path().join("out.bin");
        std::fs::write(&src, vec![b'a'; 2048]).unwrap();
        let url = format!("file://{}", src.display());
        assert!(matches!(
            fetch(&url, &dst, true, 1024).await,
            Err(TransferError::TooLarge { max_bytes: 1024 })
        ));
        assert!(!dst.exists());
        fetch(&url, &dst, true, 2048).await.unwrap();
        assert_eq!(std::fs::read(&dst).unwrap().len(), 2048);
    }

    #[test]
    fn http_client_builds_with_timeouts() {
        assert!(client().is_ok());
    }
}
