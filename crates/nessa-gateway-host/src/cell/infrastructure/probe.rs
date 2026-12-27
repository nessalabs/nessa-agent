use crate::cell::child::Probe;
use crate::env::GATEWAY_SOCKET;
use async_trait::async_trait;
use nessa_gateway::server::entrypoint::origin::HEALTH;
use nessa_timer::clock;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

const ANSWER_WITHIN: Duration = Duration::from_secs(2);

pub struct HttpProbe;

pub fn is_ok(answer: &[u8]) -> bool {
    answer.starts_with(b"HTTP/1.1 200 ") || answer.starts_with(b"HTTP/1.0 200 ")
}

async fn only_socket(sockets: &Path) -> Option<PathBuf> {
    let mut entries = tokio::fs::read_dir(sockets).await.ok()?;
    let mut found = None;
    while let Some(entry) = entries.next_entry().await.ok()? {
        let socket = entry.path().join(GATEWAY_SOCKET);
        if tokio::fs::try_exists(&socket).await.unwrap_or(false) && found.replace(socket).is_some()
        {
            return None;
        }
    }
    found
}

async fn ask(socket: &Path) -> std::io::Result<bool> {
    let mut stream = UnixStream::connect(socket).await?;
    let request = format!("GET {HEALTH} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut answer = [0u8; 13];
    stream.read_exact(&mut answer).await?;
    Ok(is_ok(&answer))
}

async fn answering(sockets: &Path) -> Option<PathBuf> {
    let socket = only_socket(sockets).await?;
    ask(&socket).await.ok()?.then_some(socket)
}

#[async_trait]
impl Probe for HttpProbe {
    async fn healthy(&self, sockets: &Path) -> Option<PathBuf> {
        tokio::select! {
            socket = answering(sockets) => socket,
            () = clock::sleep(ANSWER_WITHIN) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::UnixListener;

    fn gateway(sockets: &Path, name: &str, answer: Option<&'static str>) -> PathBuf {
        let directory = sockets.join(name);
        std::fs::create_dir(&directory).unwrap();
        let socket = directory.join(GATEWAY_SOCKET);
        let listener = UnixListener::bind(&socket).unwrap();
        if let Some(answer) = answer {
            tokio::spawn(async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut request = [0u8; 16];
                    let _ = stream.read(&mut request).await;
                    let _ = stream.write_all(answer.as_bytes()).await;
                }
            });
        }
        socket
    }

    #[tokio::test]
    async fn spec_cellchild_005_only_a_200_on_health_is_healthy() {
        const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
        let ok = tempfile::tempdir().unwrap();
        let socket = gateway(ok.path(), "a", Some(OK));
        assert_eq!(HttpProbe.healthy(ok.path()).await, Some(socket));
        let failing = tempfile::tempdir().unwrap();
        gateway(
            failing.path(),
            "a",
            Some("HTTP/1.1 503 Service Unavailable\r\n\r\n"),
        );
        assert_eq!(HttpProbe.healthy(failing.path()).await, None);
        let short = tempfile::tempdir().unwrap();
        gateway(short.path(), "a", Some("HTTP"));
        assert_eq!(HttpProbe.healthy(short.path()).await, None);
        let closed = tempfile::tempdir().unwrap();
        drop(gateway(closed.path(), "a", None));
        assert_eq!(HttpProbe.healthy(closed.path()).await, None);
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(HttpProbe.healthy(empty.path()).await, None);
    }

    #[tokio::test]
    async fn spec_cellchild_005_a_directory_with_two_sockets_names_no_gateway() {
        const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
        let two = tempfile::tempdir().unwrap();
        gateway(two.path(), "a", Some(OK));
        gateway(two.path(), "b", Some(OK));
        assert_eq!(HttpProbe.healthy(two.path()).await, None);
    }
}
