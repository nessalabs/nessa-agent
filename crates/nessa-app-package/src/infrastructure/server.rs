use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{AppServer, ServerRuntime, VerifiedPackage};

pub const APP_CREDENTIAL: &str = "credential.json";
pub const MAX_APP_CREDENTIAL_BYTES: usize = 32 * 1024;
pub const SERVER_FOLDER: &str = "server";
pub const SERVER_LOG: &str = "server.log";

const BOOTSTRAP: &str = ".nessa-bootstrap.mjs";
const CLIENT_PACKAGE: &str = r#"{"name":"@nessa/client","type":"module","main":"./index.mjs","exports":{".":"./index.mjs"}}"#;
const START_WAIT: Duration = Duration::from_secs(20);
const STOP_WAIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(50);
pub const READY_PATH: &str = "/.nessa-ready";
const READY_BYTES: u64 = 4 * 1024;
const LOG_TAIL: u64 = 2 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppCredentialRecord {
    pub credential: String,
    pub stage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

impl AppCredentialRecord {
    pub fn encode(&self) -> Result<Vec<u8>, ServerRefusal> {
        serde_json::to_vec(self).map_err(|_| ServerRefusal::Credential)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ServerRefusal> {
        if bytes.len() > MAX_APP_CREDENTIAL_BYTES {
            return Err(ServerRefusal::Credential);
        }
        let record: Self = serde_json::from_slice(bytes).map_err(|_| ServerRefusal::Credential)?;
        let segment = |value: &str| {
            !value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        };
        if record.credential.is_empty()
            || record.credential.chars().any(char::is_control)
            || !segment(&record.stage)
            || record
                .instance
                .as_deref()
                .is_some_and(|value| !segment(value))
            || record
                .data_dir
                .as_deref()
                .is_some_and(|value| !Path::new(value).is_absolute())
        {
            return Err(ServerRefusal::Credential);
        }
        Ok(record)
    }

    pub fn lasts_past(&self, now: u64, margin: u64) -> bool {
        self.expires_at
            .is_none_or(|at| at > now.saturating_add(margin))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ServerRefusal {
    NotDynamic,
    Credential,
    NoRuntime(ServerRuntime),
    Files(String),
    Spawn(String),
    DidNotStart(String),
}

impl std::fmt::Display for ServerRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotDynamic => formatter.write_str("the app has no server"),
            Self::Credential => formatter
                .write_str("the app has no credential: install it again from Nessa's Settings"),
            Self::NoRuntime(runtime) => write!(
                formatter,
                "the app's server needs {}, which is not installed",
                runtime.as_str()
            ),
            Self::Files(error) => write!(formatter, "could not write the app's server: {error}"),
            Self::Spawn(error) => write!(formatter, "could not run the app's server: {error}"),
            Self::DidNotStart(log) => write!(formatter, "the app's server did not start: {log}"),
        }
    }
}

pub trait ServerClock: Send + Sync {
    fn now(&self) -> Instant;
    fn pause(&self, pause: Duration);
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemServerClock;

impl ServerClock for SystemServerClock {
    fn now(&self) -> Instant {
        nessa_timer::clock::os::now()
    }

    fn pause(&self, pause: Duration) {
        nessa_timer::clock::os::sleep(pause);
    }
}

#[derive(Debug)]
pub struct ServerLaunch {
    pub program: PathBuf,
    pub script: String,
    pub dir: PathBuf,
    pub env: Vec<(String, String)>,
    pub log: PathBuf,
}

pub trait ServerProcesses: Send + Sync {
    fn launch(&self, launch: ServerLaunch) -> Result<Box<dyn ServerProcess>, String>;
}

pub trait ServerProcess: Send {
    fn running(&mut self) -> Result<bool, String>;
    fn close_input(&mut self);
    fn kill(&mut self) -> Result<(), String>;
}

pub trait Loopback: Send + Sync {
    fn free_port(&self) -> Result<u16, String>;
    fn answers_ready(&self, port: u16, proof: &str) -> bool;
}

pub trait LaunchTokens: Send + Sync {
    fn token(&self) -> Result<String, String>;
}

pub trait ServerFiles: Send + Sync {
    fn read_credential(&self, path: &Path, limit: usize) -> Result<Vec<u8>, String>;
    fn replace_folder(&self, root: &Path, files: BTreeMap<PathBuf, Vec<u8>>) -> Result<(), String>;
    fn log_tail(&self, path: &Path, bytes: u64) -> String;
    fn find_runtime(&self, runtime: ServerRuntime) -> Option<PathBuf>;
}

#[derive(Clone)]
pub struct ServerPorts {
    pub clock: Arc<dyn ServerClock>,
    pub processes: Arc<dyn ServerProcesses>,
    pub loopback: Arc<dyn Loopback>,
    pub tokens: Arc<dyn LaunchTokens>,
    pub files: Arc<dyn ServerFiles>,
}

impl ServerPorts {
    pub fn system() -> Self {
        Self {
            clock: Arc::new(SystemServerClock),
            processes: Arc::new(super::server_process::SystemServerProcesses),
            loopback: Arc::new(SystemLoopback),
            tokens: Arc::new(SystemLaunchTokens),
            files: Arc::new(SystemServerFiles),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemLoopback;

impl Loopback for SystemLoopback {
    fn free_port(&self) -> Result<u16, String> {
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|listener| listener.local_addr())
            .map(|address| address.port())
            .map_err(|error| error.to_string())
    }

    fn answers_ready(&self, port: u16, proof: &str) -> bool {
        answers_ready(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), proof)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemLaunchTokens;

impl LaunchTokens for SystemLaunchTokens {
    fn token(&self) -> Result<String, String> {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
        Ok(hex::encode(bytes))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemServerFiles;

impl ServerFiles for SystemServerFiles {
    fn read_credential(&self, path: &Path, limit: usize) -> Result<Vec<u8>, String> {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    fn replace_folder(&self, root: &Path, files: BTreeMap<PathBuf, Vec<u8>>) -> Result<(), String> {
        let written = || -> io::Result<()> {
            match fs::remove_dir_all(root) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            for (path, bytes) in files {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(path, bytes)?;
            }
            Ok(())
        };
        written().map_err(|error| error.to_string())
    }

    fn log_tail(&self, path: &Path, bytes: u64) -> String {
        let Ok(mut file) = File::open(path) else {
            return String::new();
        };
        let length = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
        let _ = file.seek(SeekFrom::Start(length.saturating_sub(bytes)));
        let mut tail = Vec::new();
        let _ = file.read_to_end(&mut tail);
        String::from_utf8_lossy(&tail).trim().to_owned()
    }

    fn find_runtime(&self, runtime: ServerRuntime) -> Option<PathBuf> {
        find_runtime(runtime)
    }
}

pub struct RunningServer {
    process: Box<dyn ServerProcess>,
    port: u16,
    token: String,
    clock: Arc<dyn ServerClock>,
}

impl std::fmt::Debug for RunningServer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RunningServer")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl RunningServer {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn token(&self) -> &str {
        &self.token
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.process.close_input();
        let deadline = self.clock.now() + STOP_WAIT;
        while self.clock.now() < deadline {
            if !matches!(self.process.running(), Ok(true)) {
                break;
            }
            self.clock.pause(POLL);
        }
        if matches!(self.process.running(), Ok(false)) {
            return;
        }
        let _ = self.process.kill();
    }
}

pub fn start_server(
    package: &VerifiedPackage,
    folder: &Path,
    client: &[u8],
    runtime: Option<PathBuf>,
    ports: &ServerPorts,
) -> Result<RunningServer, ServerRefusal> {
    let server = package
        .manifest()
        .server()
        .ok_or(ServerRefusal::NotDynamic)?;
    let record = ports
        .files
        .read_credential(&folder.join(APP_CREDENTIAL), MAX_APP_CREDENTIAL_BYTES)
        .map_err(|_| ServerRefusal::Credential)
        .and_then(|bytes| AppCredentialRecord::decode(&bytes))?;
    let program = match runtime {
        Some(program) => program,
        None => ports
            .files
            .find_runtime(server.runtime())
            .ok_or(ServerRefusal::NoRuntime(server.runtime()))?,
    };
    let root = folder.join(SERVER_FOLDER);
    ports
        .files
        .replace_folder(&root, server_files(package, server, &root, client))
        .map_err(ServerRefusal::Files)?;
    let port = ports.loopback.free_port().map_err(ServerRefusal::Spawn)?;
    let token = ports.tokens.token().map_err(ServerRefusal::Spawn)?;
    let log_path = folder.join(SERVER_LOG);

    let mut env = vec![
        (
            "NESSA_APP_ID".to_owned(),
            package.manifest().app_id().as_str().to_owned(),
        ),
        ("NESSA_APP_HOST".to_owned(), Ipv4Addr::LOCALHOST.to_string()),
        ("NESSA_APP_PORT".to_owned(), port.to_string()),
        ("NESSA_APP_TOKEN".to_owned(), token.clone()),
        ("NESSA_APP_CREDENTIAL".to_owned(), record.credential.clone()),
        ("NESSA_STAGE".to_owned(), record.stage.clone()),
    ];
    if let Some(dir) = &record.data_dir {
        env.push(("NESSA_DATA_DIR".to_owned(), dir.clone()));
    }
    if let Some(instance) = &record.instance {
        env.push(("NESSA_INSTANCE".to_owned(), instance.clone()));
    }
    let process = ports
        .processes
        .launch(ServerLaunch {
            program,
            script: BOOTSTRAP.to_owned(),
            dir: root,
            env,
            log: log_path.clone(),
        })
        .map_err(ServerRefusal::Spawn)?;
    let mut running = RunningServer {
        process,
        port,
        token,
        clock: ports.clock.clone(),
    };
    let proof = ready_proof(&running.token);
    let deadline = running.clock.now() + START_WAIT;
    loop {
        match running.process.running() {
            Ok(true) => {}
            Ok(false) => {
                return Err(ServerRefusal::DidNotStart(
                    ports.files.log_tail(&log_path, LOG_TAIL),
                ))
            }
            Err(error) => {
                return Err(ServerRefusal::DidNotStart(format!(
                    "its state could not be read: {error}"
                )))
            }
        }
        if ports.loopback.answers_ready(port, &proof) {
            return Ok(running);
        }
        if running.clock.now() >= deadline {
            return Err(ServerRefusal::DidNotStart(format!(
                "no answer on its port after {} s. {}",
                START_WAIT.as_secs(),
                ports.files.log_tail(&log_path, LOG_TAIL)
            )));
        }
        running.clock.pause(POLL);
    }
}

pub fn ready_proof(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn answers_ready(address: &SocketAddr, proof: &str) -> bool {
    use std::io::Write;
    let Ok(mut stream) = TcpStream::connect_timeout(address, POLL) else {
        return false;
    };
    let wait = Some(Duration::from_secs(1));
    if stream.set_read_timeout(wait).is_err() || stream.set_write_timeout(wait).is_err() {
        return false;
    }
    let request = format!("GET {READY_PATH} HTTP/1.0\r\nHost: {address}\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = Vec::new();
    let _ = stream.take(READY_BYTES).read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    let Some((head, body)) = answer.split_once("\r\n\r\n") else {
        return false;
    };
    head.lines()
        .next()
        .is_some_and(|status| status.split(' ').nth(1) == Some("200"))
        && body.trim() == proof
}

fn server_files(
    package: &VerifiedPackage,
    server: &AppServer,
    root: &Path,
    client: &[u8],
) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files: BTreeMap<PathBuf, Vec<u8>> = package
        .assets()
        .map(|(path, bytes)| (root.join(path), bytes.to_vec()))
        .collect();
    let client_folder = root.join("node_modules").join("@nessa").join("client");
    files.insert(
        client_folder.join("package.json"),
        CLIENT_PACKAGE.as_bytes().to_vec(),
    );
    files.insert(client_folder.join("index.mjs"), client.to_vec());
    files.insert(root.join(BOOTSTRAP), bootstrap(server.entry()).into_bytes());
    files
}

fn bootstrap(entry: &str) -> String {
    let entry = serde_json::to_string(&format!("./{entry}")).unwrap_or_default();
    format!(
        "process.stdin.on(\"end\", () => process.exit(0))\n\
         process.stdin.on(\"error\", () => process.exit(0))\n\
         process.stdin.resume()\n\
         if (typeof globalThis.WebSocket !== \"function\") {{\n\
         \x20 console.error(`Nessa apps need Node.js 22 or later, or Bun; this is ${{process.version}}`)\n\
         \x20 process.exit(1)\n\
         }}\n\
         await import({entry})\n"
    )
}

pub fn find_runtime(runtime: ServerRuntime) -> Option<PathBuf> {
    let name = format!("{}{}", runtime.as_str(), std::env::consts::EXE_SUFFIX);
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut places: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = &home {
        places.push(home.join(".bun").join("bin"));
        places.push(home.join(".volta").join("bin"));
        places.push(home.join(".local").join("bin"));
        places.push(home.join(".local").join("share").join("mise").join("shims"));
        places.push(home.join(".asdf").join("shims"));
        if let Ok(versions) = fs::read_dir(home.join(".nvm").join("versions").join("node")) {
            let mut found: Vec<(Vec<u64>, PathBuf)> = versions
                .filter_map(Result::ok)
                .map(|entry| {
                    (
                        nvm_version(&entry.file_name().to_string_lossy()),
                        entry.path(),
                    )
                })
                .collect();
            found.sort();
            places.extend(found.into_iter().rev().map(|(_, path)| path.join("bin")));
        }
    }
    if cfg!(windows) {
        if let Some(programs) = std::env::var_os("ProgramFiles") {
            places.push(PathBuf::from(programs).join("nodejs"));
        }
    } else {
        places.push(PathBuf::from("/opt/homebrew/bin"));
        places.push(PathBuf::from("/usr/local/bin"));
        places.push(PathBuf::from("/usr/bin"));
    }
    places
        .into_iter()
        .filter(|place| place.is_absolute())
        .map(|place| place.join(&name))
        .find(|candidate| candidate.is_file())
}

fn nvm_version(name: &str) -> Vec<u64> {
    name.trim_start_matches('v')
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> AppCredentialRecord {
        AppCredentialRecord {
            credential: "secret".into(),
            stage: "dev".into(),
            data_dir: Some(if cfg!(windows) { "C:\\data" } else { "/data" }.into()),
            instance: Some("ci-1".into()),
            expires_at: Some(1_000),
        }
    }

    #[test]
    fn a_credential_record_reads_back_only_whole() {
        let bytes = record().encode().unwrap();
        assert_eq!(AppCredentialRecord::decode(&bytes).unwrap(), record());
        for broken in [
            AppCredentialRecord {
                stage: "../x".into(),
                ..record()
            },
            AppCredentialRecord {
                instance: Some("a/b".into()),
                ..record()
            },
            AppCredentialRecord {
                data_dir: Some("relative".into()),
                ..record()
            },
            AppCredentialRecord {
                credential: String::new(),
                ..record()
            },
            AppCredentialRecord {
                credential: "a\nb".into(),
                ..record()
            },
        ] {
            let bytes = serde_json::to_vec(&broken).unwrap();
            assert_eq!(
                AppCredentialRecord::decode(&bytes),
                Err(ServerRefusal::Credential)
            );
        }
        assert_eq!(
            AppCredentialRecord::decode(br#"{"credential":"a","stage":"dev","url":"ws://x"}"#),
            Err(ServerRefusal::Credential)
        );
        assert_eq!(
            AppCredentialRecord::decode(&vec![b' '; MAX_APP_CREDENTIAL_BYTES + 1]),
            Err(ServerRefusal::Credential)
        );
    }

    #[test]
    fn a_record_lasts_until_its_expiry_less_the_margin() {
        assert!(record().lasts_past(900, 50));
        assert!(!record().lasts_past(950, 50));
        assert!(AppCredentialRecord {
            expires_at: None,
            ..record()
        }
        .lasts_past(u64::MAX, 50));
    }

    #[test]
    fn nvm_versions_sort_as_numbers() {
        let mut names = ["v9.11.2", "v22.11.0", "v20.18.1"].map(nvm_version);
        names.sort();
        assert_eq!(names.last(), Some(&nvm_version("v22.11.0")));
    }

    #[test]
    fn only_the_launch_holding_the_token_answers_ready() {
        use std::io::Write;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let proof = ready_proof("token");
        let serve = |body: String| {
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = [0_u8; 512];
            let _ = stream.read(&mut head);
            assert!(!String::from_utf8_lossy(&head).contains("token"));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        };
        std::thread::scope(|scope| {
            scope.spawn(|| serve(proof.clone()));
            assert!(answers_ready(&address, &proof));
        });
        std::thread::scope(|scope| {
            scope.spawn(|| serve(ready_proof("another")));
            assert!(!answers_ready(&address, &proof));
        });
    }

    #[test]
    fn the_bootstrap_imports_the_declared_entry_as_a_string() {
        let script = bootstrap("server/a\"b.mjs");
        assert!(
            script.ends_with("await import(\"./server/a\\\"b.mjs\")\n"),
            "{script}"
        );
    }
}
