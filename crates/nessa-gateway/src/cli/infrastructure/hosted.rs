//! The CLI's hosted sign-in adapters: a loopback return address for the
//! provider's answer (RFC 8252 §7.3), and a private token file per gateway
//! origin beneath the auth directory.
use nessa_client_core::hosted::kept::{SlotTokenStore, TokenSlots, Turn};
use nessa_client_core::hosted::{HostedError, ReturnAddress};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};
use zeroize::Zeroizing;

const PAGE: &str = "<!doctype html><meta charset=utf-8><title>Nessa</title>\
<body style=\"font:15px system-ui;margin:4rem\">\
<p>You are signed in. You can close this tab and go back to the terminal.</p>";

const NOT_SIGNED_IN: &str = "<!doctype html><meta charset=utf-8><title>Nessa</title>\
<body style=\"font:15px system-ui;margin:4rem\">\
<p>You were not signed in. Go back to the terminal to see why.</p>";

/// Whether the provider's answer carries a code (a refusal carries `error`).
pub fn answered_with_code(path: &str) -> bool {
    path.split_once('?').is_some_and(|(_, query)| {
        query
            .split('&')
            .any(|pair| pair.starts_with("code=") && pair.len() > 5)
    })
}

/// A loopback port this one sign-in's answer comes back to.
pub struct LoopbackReturn {
    listener: TcpListener,
    port: u16,
    wait: Duration,
}

impl LoopbackReturn {
    pub fn open(wait: Duration) -> Result<Self, HostedError> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| HostedError::Unreachable)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| HostedError::Unreachable)?;
        let port = listener
            .local_addr()
            .map_err(|_| HostedError::Unreachable)?
            .port();
        Ok(Self {
            listener,
            port,
            wait,
        })
    }
}

impl ReturnAddress for LoopbackReturn {
    fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }
    fn wait(&mut self) -> Result<String, HostedError> {
        let deadline = nessa_timer::clock::os::now() + self.wait;
        while nessa_timer::clock::os::now() < deadline {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(path) = respond(stream) {
                        return Ok(format!("http://127.0.0.1:{}{path}", self.port));
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    nessa_timer::clock::os::sleep(Duration::from_millis(100));
                }
                Err(_) => return Err(HostedError::Unreachable),
            }
        }
        Err(HostedError::TimedOut)
    }
}

/// Answer one request; return its path when it is `GET /callback…`.
fn respond(mut stream: TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).ok()?;
    let path = callback_path(&line);
    let (status, body) = if path.as_deref().is_some_and(answered_with_code) {
        ("200 OK", PAGE)
    } else if path.is_some() {
        ("200 OK", NOT_SIGNED_IN)
    } else {
        ("404 Not Found", "")
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncache-control: no-store\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    path
}

/// The path of a `GET /callback?…` request line.
pub fn callback_path(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let path = parts.next()?;
    (path == "/callback" || path.starts_with("/callback?")).then(|| path.to_owned())
}

/// One private file per gateway origin, named by the origin's digest, in
/// `<auth directory>/hosted/`; a lock file beside it gives each holder its
/// turn, across processes.
struct TokenFiles {
    root: PathBuf,
}

/// The CLI's sign-ins, kept beneath `auth_directory`.
pub fn token_store(auth_directory: &Path) -> SlotTokenStore {
    SlotTokenStore::new(Arc::new(TokenFiles {
        root: auth_directory.to_path_buf(),
    }))
}

const DIRECTORY: &str = "hosted";

impl TokenFiles {
    fn name(origin: &str) -> String {
        let digest = Sha256::digest(origin.as_bytes());
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }
    fn file(&self, origin: &str) -> PathBuf {
        self.root
            .join(DIRECTORY)
            .join(format!("{}.json", Self::name(origin)))
    }
}

impl TokenSlots for TokenFiles {
    fn turn<'a>(&'a self, origin: &str) -> Result<Box<dyn Turn + 'a>, HostedError> {
        nessa_local_storage::create_directory(&self.root.join(DIRECTORY))
            .map_err(|_| HostedError::Store)?;
        let path = self
            .root
            .join(DIRECTORY)
            .join(format!("{}.lock", Self::name(origin)));
        let file = nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate)
            .map_err(|_| HostedError::Store)?;
        file.lock().map_err(|_| HostedError::Store)?;
        Ok(Box::new(file))
    }
    fn read(&self, origin: &str) -> Result<Option<Zeroizing<Vec<u8>>>, HostedError> {
        let path = self.file(origin);
        let mut file = match nessa_local_storage::open(&path, nessa_local_storage::OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(HostedError::Store),
        };
        let mut bytes = Zeroizing::new(Vec::new());
        Read::by_ref(&mut file)
            .take(64 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| HostedError::Store)?;
        Ok(Some(bytes))
    }
    fn write(&self, origin: &str, bytes: &[u8]) -> Result<(), HostedError> {
        nessa_local_storage::create_directory(&self.root.join(DIRECTORY))
            .map_err(|_| HostedError::Store)?;
        let mut file = nessa_local_storage::PrivateTempFile::new_in(&self.root.join(DIRECTORY))
            .map_err(|_| HostedError::Store)?;
        file.as_file_mut()
            .write_all(bytes)
            .and_then(|()| file.as_file_mut().sync_all())
            .map_err(|_| HostedError::Store)?;
        file.persist(&self.file(origin))
            .map_err(|_| HostedError::Store)
    }
}
