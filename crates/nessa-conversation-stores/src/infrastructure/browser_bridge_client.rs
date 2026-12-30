use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use nessa_browser_contracts::{accept_hello_ok, hello_line};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::Mutex;

use crate::application::BrowserReadBridge;

const WAIT: Duration = Duration::from_secs(3);
const MAX_HELLO_LINE: usize = 256;
const MAX_LINE: usize = 4 * 1024 * 1024;

pub struct BrowserBridgeClient {
    socket: PathBuf,
    token: PathBuf,
    stream: Mutex<Option<UnixStream>>,
}

impl BrowserBridgeClient {
    pub fn open() -> Self {
        let uid = current_uid();
        Self::at(
            nessa_browser_contracts::bridge_socket(uid),
            nessa_browser_contracts::bridge_token(uid),
        )
    }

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
        let (stream, line) = read_line(stream, MAX_HELLO_LINE).await?;
        accept_hello_ok(&line).map_err(|_| ())?;
        Ok(stream)
    }
}

fn current_uid() -> u32 {
    unsafe { libc::geteuid() }
}

fn peer_uid(stream: &std::os::unix::net::UnixStream) -> Result<u32, bool> {
    use std::os::unix::io::AsRawFd;
    #[cfg(target_os = "linux")]
    {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let rc = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                &mut cred as *mut libc::ucred as *mut libc::c_void,
                &mut len,
            )
        };
        if rc == 0 {
            Ok(cred.uid)
        } else {
            Err(false)
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut uid: libc::uid_t = 0;
        let mut gid: libc::gid_t = 0;
        let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
        if rc == 0 {
            Ok(uid)
        } else {
            Err(false)
        }
    }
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

fn read_line_bounded<R: std::io::BufRead>(reader: &mut R, cap: usize) -> Result<String, ()> {
    let mut line = Vec::new();
    let read = std::io::BufRead::read_until(
        &mut std::io::Read::take(reader, cap as u64),
        b'\n',
        &mut line,
    )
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
    String::from_utf8(line).map_err(|_| ())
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
        let (stream, line) = nessa_timer::clock::timeout(WAIT, async {
            let stream = self.connect().await?;
            once(stream, &request).await
        })
        .await
        .map_err(|_| ())??;
        *self.stream.lock().await = Some(stream);
        Ok(line)
    }
}

impl crate::application::EffectLink for BrowserBridgeClient {
    fn exchange(&self, request: String) -> Result<String, crate::application::EffectLinkFault> {
        self.blocking(&request).map_err(|wrote| {
            if wrote {
                crate::application::EffectLinkFault::After
            } else {
                crate::application::EffectLinkFault::Before
            }
        })
    }
}

impl BrowserBridgeClient {
    fn blocking(&self, request: &str) -> Result<String, bool> {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        let mut stream = UnixStream::connect(&self.socket).map_err(|_| false)?;
        stream.set_read_timeout(Some(WAIT)).map_err(|_| false)?;
        stream.set_write_timeout(Some(WAIT)).map_err(|_| false)?;
        if peer_uid(&stream)? != current_uid() {
            return Err(false);
        }
        let token = std::fs::read_to_string(&self.token).map_err(|_| false)?;
        let hello = hello_line(token.trim()).map_err(|_| false)?;
        stream
            .write_all(hello.as_bytes())
            .and_then(|()| stream.write_all(b"\n"))
            .and_then(|()| stream.flush())
            .map_err(|_| false)?;
        let mut reader = std::io::BufReader::new(stream);
        let line = read_line_bounded(&mut reader, MAX_HELLO_LINE).map_err(|()| false)?;
        accept_hello_ok(&line).map_err(|_| false)?;
        reader
            .get_mut()
            .write_all(request.as_bytes())
            .and_then(|()| reader.get_mut().write_all(b"\n"))
            .and_then(|()| reader.get_mut().flush())
            .map_err(|_| false)?;
        read_line_bounded(&mut reader, MAX_LINE).map_err(|()| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{EffectLink, EffectLinkFault};
    use std::io::{BufRead, Write};

    #[test]
    fn read_line_bounded_rejects_oversized_or_unterminated_lines() {
        let mut exact = std::io::Cursor::new(b"ok\n".as_slice());
        assert_eq!(read_line_bounded(&mut exact, 8), Ok("ok".to_owned()));

        let mut crlf = std::io::Cursor::new(b"ok\r\n".as_slice());
        assert_eq!(read_line_bounded(&mut crlf, 8), Ok("ok".to_owned()));

        let mut too_long = std::io::Cursor::new(vec![b'a'; 64]);
        assert_eq!(read_line_bounded(&mut too_long, 16), Err(()));

        let mut no_newline = std::io::Cursor::new(b"partial".as_slice());
        assert_eq!(read_line_bounded(&mut no_newline, 16), Err(()));
    }

    #[test]
    fn blocking_rejects_oversized_hello_without_reading_unbounded_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("bridge.sock");
        let token = dir.path().join("token");
        std::fs::write(&token, "0123456789abcdef0123456789abcdef\n").unwrap();
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = std::io::BufReader::new(stream);
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            // Send more than MAX_HELLO_LINE bytes with no newline.
            let _ = reader.get_mut().write_all(&vec![b'x'; MAX_HELLO_LINE + 64]);
            let _ = reader.get_mut().flush();
        });

        let client = BrowserBridgeClient::at(socket, token);
        let result = EffectLink::exchange(&client, "{}".to_owned());
        assert!(matches!(result, Err(EffectLinkFault::Before)));
        server.join().unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn exchange_times_out_when_connect_handshake_stalls() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("bridge.sock");
        let token = dir.path().join("token");
        std::fs::write(&token, "0123456789abcdef0123456789abcdef\n").unwrap();
        let listener = tokio::net::UnixListener::bind(&socket).unwrap();
        let _server = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.unwrap();
            // Keep the connection open without sending hello_ok.
            std::future::pending::<()>().await;
        });

        let client = BrowserBridgeClient::at(socket, token);
        let result = BrowserReadBridge::exchange(&client, "{}".to_owned()).await;
        assert_eq!(result, Err(()));
    }
}
