//! The local gateway's client for the desktop browser bridge.
//!
//! ```text
//! exchange ──connect (same uid)──▶ hello ──▶ one request line ──▶ one response line
//! ```
//!
//! A missing socket is `Err`, and the next call tries again. The connection
//! is reused after hello.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use nessa_browser_contracts::{accept_hello_ok, hello_line};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::Mutex;

use crate::application::BrowserReadBridge;

const WAIT: Duration = Duration::from_secs(3);
const MAX_LINE: usize = 4 * 1024 * 1024;

/// A client of the desktop's browser socket.
pub struct BrowserBridgeClient {
    socket: PathBuf,
    token: PathBuf,
    stream: Mutex<Option<UnixStream>>,
}

impl BrowserBridgeClient {
    /// The socket for this user's desktop.
    pub fn open() -> Self {
        let uid = current_uid();
        Self::at(
            nessa_browser_contracts::bridge_socket(uid),
            nessa_browser_contracts::bridge_token(uid),
        )
    }

    /// A client of `socket` that reads its hello token from `token`.
    pub fn at(socket: PathBuf, token: PathBuf) -> Self {
        Self {
            socket,
            token,
            stream: Mutex::new(None),
        }
    }

    async fn connect(&self) -> Result<UnixStream, ()> {
        let mut stream = UnixStream::connect(&self.socket).await.map_err(|_| ())?;
        let cred = stream.peer_cred().map_err(|_| ())?;
        if cred.uid() != current_uid() {
            return Err(());
        }
        let token = tokio::fs::read_to_string(&self.token)
            .await
            .map_err(|_| ())?;
        let hello = hello_line(token.trim()).map_err(|_| ())?;
        write_line(&mut stream, &hello).await?;
        let (stream, line) = read_line(stream, 256).await?;
        accept_hello_ok(&line).map_err(|_| ())?;
        Ok(stream)
    }
}

fn current_uid() -> u32 {
    unsafe { libc::geteuid() }
}

async fn write_line(stream: &mut UnixStream, line: &str) -> Result<(), ()> {
    stream.write_all(line.as_bytes()).await.map_err(|_| ())?;
    stream.write_all(b"\n").await.map_err(|_| ())?;
    stream.flush().await.map_err(|_| ())
}

async fn read_line(stream: UnixStream, cap: usize) -> Result<(UnixStream, String), ()> {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    let read = (&mut reader)
        .take(cap as u64)
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| ())?;
    if read == 0 || !line.ends_with(b"\n") {
        return Err(());
    }
    line.pop();
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    if line.len() >= cap {
        return Err(());
    }
    let text = String::from_utf8(line).map_err(|_| ())?;
    Ok((reader.into_inner(), text))
}

async fn once(mut stream: UnixStream, request: &str) -> Result<(UnixStream, String), ()> {
    write_line(&mut stream, request).await?;
    read_line(stream, MAX_LINE).await
}

#[async_trait]
impl BrowserReadBridge for BrowserBridgeClient {
    async fn exchange(&self, request: String) -> Result<String, ()> {
        let mut cached = self.stream.lock().await;
        if let Some(stream) = cached.take() {
            if let Ok((stream, line)) = nessa_timer::clock::timeout(WAIT, once(stream, &request))
                .await
                .map_err(|_| ())?
            {
                *cached = Some(stream);
                return Ok(line);
            }
        }
        drop(cached);
        let stream = self.connect().await?;
        let (stream, line) = nessa_timer::clock::timeout(WAIT, once(stream, &request))
            .await
            .map_err(|_| ())??;
        *self.stream.lock().await = Some(stream);
        Ok(line)
    }
}
