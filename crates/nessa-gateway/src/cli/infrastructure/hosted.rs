//! The CLI's hosted sign-in adapters: HTTP to the gateway and its provider,
//! a loopback return address for the provider's answer (RFC 8252 §7.3), and
//! a private token file per gateway origin beneath the auth directory.
use crate::cli::application::hosted::{
    Answer, HeldTokens, HostedError, HostedHttp, HostedTokens, ReturnAddress, TokenStore,
};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};

/// Blocking HTTP that never follows a redirect.
pub struct ReqwestHttp(reqwest::blocking::Client);

impl ReqwestHttp {
    pub fn new() -> Result<Self, HostedError> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Nessa")
            .build()
            .map(Self)
            .map_err(|_| HostedError::Unreachable)
    }
}

const BODY_LIMIT: u64 = 1 << 20;

/// The provider's answer, refused once its body passes `BODY_LIMIT`: read no
/// further than one byte past it, never cut short and parsed.
fn answer(response: reqwest::blocking::Response) -> Result<Answer, HostedError> {
    let status = response.status().as_u16();
    let mut body = Vec::new();
    response
        .take(BODY_LIMIT + 1)
        .read_to_end(&mut body)
        .map_err(|_| HostedError::Unreachable)?;
    if body.len() as u64 > BODY_LIMIT {
        return Err(HostedError::Unreachable);
    }
    Ok(Answer::from_bytes(status, &body))
}

impl HostedHttp for ReqwestHttp {
    fn get(&self, url: &str) -> Result<Answer, HostedError> {
        self.0
            .get(url)
            .header("accept", "application/json")
            .send()
            .map_err(|_| HostedError::Unreachable)
            .and_then(answer)
    }
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, HostedError> {
        self.0
            .post(url)
            .header("accept", "application/json")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(
                url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(form)
                    .finish(),
            )
            .send()
            .map_err(|_| HostedError::Unreachable)
            .and_then(answer)
    }
}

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
/// `<auth directory>/hosted/`.
pub struct FileTokenStore {
    root: PathBuf,
}

const DIRECTORY: &str = "hosted";

impl FileTokenStore {
    pub fn new(auth_directory: &Path) -> Self {
        Self {
            root: auth_directory.to_path_buf(),
        }
    }
    fn name(origin: &str) -> String {
        let digest = Sha256::digest(origin.as_bytes());
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }
    fn file(&self, origin: &str) -> PathBuf {
        self.root
            .join(DIRECTORY)
            .join(format!("{}.json", Self::name(origin)))
    }
    /// `origin`'s lock file, held by whoever holds its tokens; another
    /// process taking the same gateway's tokens waits for it.
    fn lock(&self, origin: &str) -> Result<std::fs::File, HostedError> {
        nessa_local_storage::create_directory(&self.root.join(DIRECTORY))
            .map_err(|_| HostedError::Store)?;
        let path = self
            .root
            .join(DIRECTORY)
            .join(format!("{}.lock", Self::name(origin)));
        let file = nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate)
            .map_err(|_| HostedError::Store)?;
        file.lock().map_err(|_| HostedError::Store)?;
        Ok(file)
    }
    fn replace(
        &self,
        origin: &str,
        tokens: Option<&HostedTokens>,
        generation: u64,
    ) -> Result<(), HostedError> {
        let path = self.file(origin);
        nessa_local_storage::create_directory(&self.root.join(DIRECTORY))
            .map_err(|_| HostedError::Store)?;
        let bytes = zeroize::Zeroizing::new(
            serde_json::to_vec(&Held {
                origin: origin.to_owned(),
                tokens: tokens.cloned(),
                generation,
            })
            .map_err(|_| HostedError::Store)?,
        );
        let mut file = nessa_local_storage::PrivateTempFile::new_in(&self.root.join(DIRECTORY))
            .map_err(|_| HostedError::Store)?;
        file.as_file_mut()
            .write_all(&bytes)
            .and_then(|()| file.as_file_mut().sync_all())
            .map_err(|_| HostedError::Store)?;
        file.persist(&path).map_err(|_| HostedError::Store)
    }
}

impl FileTokenStore {
    fn load(&self, origin: &str) -> Result<(Option<HostedTokens>, u64), HostedError> {
        let path = self.file(origin);
        let mut file = match nessa_local_storage::open(&path, nessa_local_storage::OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok((None, 0)),
            Err(_) => return Err(HostedError::Store),
        };
        let mut bytes = zeroize::Zeroizing::new(Vec::new());
        Read::by_ref(&mut file)
            .take(64 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|_| HostedError::Store)?;
        let held: Held = serde_json::from_slice(&bytes).map_err(|_| HostedError::Store)?;
        if held.origin != origin {
            return Err(HostedError::Store);
        }
        Ok((held.tokens, held.generation))
    }
}

impl TokenStore for FileTokenStore {
    fn hold<'a>(&'a self, origin: &'a str) -> Result<Box<dyn HeldTokens + 'a>, HostedError> {
        let lock = self.lock(origin)?;
        let (tokens, generation) = self.load(origin)?;
        Ok(Box::new(HeldFile {
            store: self,
            origin,
            tokens,
            generation,
            _lock: lock,
        }))
    }
}

struct HeldFile<'a> {
    store: &'a FileTokenStore,
    origin: &'a str,
    tokens: Option<HostedTokens>,
    generation: u64,
    _lock: std::fs::File,
}

impl HeldTokens for HeldFile<'_> {
    fn tokens(&self) -> Option<&HostedTokens> {
        self.tokens.as_ref()
    }
    fn generation(&self) -> u64 {
        self.generation
    }
    fn replace(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError> {
        self.store
            .replace(self.origin, next.as_ref(), self.generation)?;
        self.tokens = next;
        Ok(())
    }
    fn renew(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError> {
        let generation = self.generation + 1;
        self.store.replace(self.origin, next.as_ref(), generation)?;
        self.tokens = next;
        self.generation = generation;
        Ok(())
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Held {
    origin: String,
    tokens: Option<HostedTokens>,
    generation: u64,
}
