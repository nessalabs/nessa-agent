use std::path::Path;

use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;

#[derive(Debug)]
pub enum TransferError {
    Refused(u16),
    UnsupportedUrl,
    Network(String),
    Io(std::io::Error),
}

impl std::fmt::Display for TransferError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(status) => write!(formatter, "the blob store answered {status}"),
            Self::UnsupportedUrl => formatter.write_str("only https:// and file:// are supported"),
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
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| TransferError::Network(error.to_string()))
}

pub async fn upload(file: &Path, url: &str) -> Result<(), TransferError> {
    if let Some(target) = url.strip_prefix("file://") {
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
        use tokio::io::AsyncReadExt;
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

pub async fn fetch(url: &str, destination: &Path) -> Result<(), TransferError> {
    if let Some(source) = url.strip_prefix("file://") {
        tokio::fs::copy(source, destination).await?;
        return Ok(());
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
    let mut out = tokio::fs::File::create(destination).await?;
    let mut body = answer.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|error| TransferError::Network(error.to_string()))?;
        out.write_all(&chunk).await?;
    }
    out.flush().await?;
    Ok(())
}
