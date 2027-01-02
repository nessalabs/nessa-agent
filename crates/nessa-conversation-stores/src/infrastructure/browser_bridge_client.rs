use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use nessa_browser_contracts::{
    accept_hello_ok, bridge_directory, bridge_socket, bridge_token, caps::BRIDGE_ANSWER_WAIT,
    hello_line,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::Mutex;

use crate::application::BrowserReadBridge;

const WAIT: Duration = BRIDGE_ANSWER_WAIT;
const MAX_LINE: usize = 4 * 1024 * 1024;

pub struct BrowserBridgeClient {
    socket: PathBuf,
    token: PathBuf,
    stream: Mutex<Option<UnixStream>>,
}

impl BrowserBridgeClient {
    pub fn open(namespace: &Path) -> Self {
        let directory = bridge_directory(namespace);
        Self::at(bridge_socket(&directory), bridge_token(&directory))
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
        let (stream, line) = read_line(stream, 256).await?;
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
        use std::io::{BufRead, Write};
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
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|_| false)?;
        if !line.ends_with('\n') {
            return Err(false);
        }
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
        accept_hello_ok(&line).map_err(|_| false)?;
        reader
            .get_mut()
            .write_all(request.as_bytes())
            .and_then(|()| reader.get_mut().write_all(b"\n"))
            .and_then(|()| reader.get_mut().flush())
            .map_err(|_| false)?;
        let mut answer = String::new();
        reader.read_line(&mut answer).map_err(|_| true)?;
        if !answer.ends_with('\n') {
            return Err(true);
        }
        answer.pop();
        if answer.ends_with('\r') {
            answer.pop();
        }
        Ok(answer)
    }
}
