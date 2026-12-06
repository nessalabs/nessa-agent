use crate::cell::child::Probe;
use crate::server::entrypoint::origin::HEALTH;
use async_trait::async_trait;
use nessa_timer::clock;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const ANSWER_WITHIN: Duration = Duration::from_secs(2);

pub struct HttpProbe;

pub fn is_ok(answer: &[u8]) -> bool {
    answer.starts_with(b"HTTP/1.1 200 ") || answer.starts_with(b"HTTP/1.0 200 ")
}

async fn ask(address: SocketAddr) -> std::io::Result<bool> {
    let mut stream = TcpStream::connect(address).await?;
    let request = format!("GET {HEALTH} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut answer = [0u8; 13];
    stream.read_exact(&mut answer).await?;
    Ok(is_ok(&answer))
}

#[async_trait]
impl Probe for HttpProbe {
    async fn healthy(&self, address: SocketAddr) -> bool {
        tokio::select! {
            answer = ask(address) => answer.unwrap_or(false),
            () = clock::sleep(ANSWER_WITHIN) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    async fn answering(answer: &'static str) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 16];
            let _ = stream.read(&mut request).await;
            let _ = stream.write_all(answer.as_bytes()).await;
        });
        address
    }

    #[tokio::test]
    async fn spec_cellchild_005_only_a_200_on_health_is_healthy() {
        let ok = answering("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
        assert!(HttpProbe.healthy(ok).await);
        let failing = answering("HTTP/1.1 503 Service Unavailable\r\n\r\n").await;
        assert!(!HttpProbe.healthy(failing).await);
        let short = answering("HTTP").await;
        assert!(!HttpProbe.healthy(short).await);
        let closed = {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            listener.local_addr().unwrap()
        };
        assert!(!HttpProbe.healthy(closed).await);
    }
}
