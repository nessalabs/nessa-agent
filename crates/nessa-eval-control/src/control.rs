use crate::Flag;
use nessa_timer::clock::{
    os,
    sim::{self, Jitter, Offsets},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    thread::JoinHandle,
    time::Duration,
};

const POLL: Duration = Duration::from_millis(10);
/// What an eval build can do, as its acknowledgements list it.
pub const FEATURES: [&str; 7] = [
    "sim-clock",
    "slow-store",
    "flags",
    "login-shell",
    "model-choices",
    "catalog-agents",
    "key-store",
];

/// One complete line of `clock.jsonl`: the totals after warp `seq`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockLine {
    /// The warp's place in the file.
    pub seq: u64,
    /// The monotonic total after it, in milliseconds.
    pub mono_ms: u64,
    /// The wall total after it, in milliseconds.
    pub wall_ms: u64,
}

/// The newest complete line of `clock.jsonl`, and the complete lines that
/// did not parse. A last line with no newline is still being written.
pub fn read_clock(text: &str) -> (Option<ClockLine>, Vec<String>) {
    let complete = match text.rfind('\n') {
        Some(end) => &text[..end],
        None => "",
    };
    let mut newest: Option<ClockLine> = None;
    let mut refused = Vec::new();
    for (number, line) in complete.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<ClockLine>(line) {
            Ok(read) if newest.is_none_or(|kept| read.seq > kept.seq) => newest = Some(read),
            Ok(_) => {}
            Err(error) => refused.push(format!("clock.jsonl line {}: {error}", number + 1)),
        }
    }
    (newest, refused)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Spread {
    seed: u64,
    max_ms: u64,
}

impl Spread {
    fn jitter(self) -> Jitter {
        Jitter {
            seed: self.seed,
            max: Duration::from_millis(self.max_ms),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FaultsFile {
    #[serde(default)]
    seq: u64,
    jitter: Option<Spread>,
    slow_store: Option<Spread>,
    #[serde(default)]
    flags: Vec<String>,
}

/// What `faults.json` asks of this process.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// The write it came from.
    pub seq: u64,
    /// The stretch of every sim sleep.
    pub jitter: Option<Jitter>,
    /// The delay before each store statement.
    pub slow_store: Option<Jitter>,
    /// The guards turned off.
    pub flags: BTreeSet<Flag>,
    /// Flag names this build does not know.
    pub refused: Vec<String>,
}

/// What `faults.json` says, or why it could not be read.
pub fn read_faults(text: &str) -> Result<Faults, String> {
    let file: FaultsFile =
        serde_json::from_str(text).map_err(|error| format!("faults.json: {error}"))?;
    let mut flags = BTreeSet::new();
    let mut refused = Vec::new();
    for name in file.flags {
        match Flag::named(&name) {
            Some(flag) => {
                flags.insert(flag);
            }
            None => refused.push(format!("flag {name}")),
        }
    }
    Ok(Faults {
        seq: file.seq,
        jitter: file.jitter.map(Spread::jitter),
        slow_store: file.slow_store.map(Spread::jitter),
        flags,
        refused,
    })
}

/// What this process applied, as `seen/<process>.json` says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ack {
    /// This process.
    pub pid: u32,
    /// What this build can do.
    pub features: Vec<String>,
    /// The newest warp applied.
    pub clock: u64,
    /// The newest `faults.json` applied.
    pub faults: u64,
    /// What could not be applied.
    pub refused: Vec<String>,
}

struct Applied {
    slow_store: Option<Jitter>,
    flags: BTreeSet<Flag>,
}

struct Live {
    folder: PathBuf,
    applied: RwLock<Applied>,
}

static LIVE: Mutex<Option<Arc<Live>>> = Mutex::new(None);
static STATEMENTS: AtomicU64 = AtomicU64::new(0);

fn live() -> Option<Arc<Live>> {
    LIVE.lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub(crate) fn flag(flag: Flag) -> bool {
    live().is_some_and(|live| {
        live.applied
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .flags
            .contains(&flag)
    })
}

pub(crate) fn before_statement() {
    let Some(live) = live() else { return };
    let slow = live
        .applied
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .slow_store;
    if let Some(slow) = slow {
        os::sleep(sim::stretch(
            slow,
            STATEMENTS.fetch_add(1, Ordering::Relaxed),
        ));
    }
}

pub(crate) fn agent_environment() -> Vec<(OsString, OsString)> {
    live().map_or_else(Vec::new, |live| {
        ["NESSA_EVAL_CONTROL", "MOCK_AGENTS_CONTROL"]
            .into_iter()
            .map(|name| (OsString::from(name), live.folder.clone().into_os_string()))
            .collect()
    })
}

pub(crate) fn login_shell() -> Option<PathBuf> {
    live()
        .map(|live| live.folder.join(LOGIN_SHELL))
        .filter(|shell| shell.is_file())
}

const LOGIN_SHELL: &str = "login-shell";
const CATALOG_AGENTS: &str = "catalog-agents.json";
const PROGRAMS: &str = "programs";
const KEY_STORE: &str = "key-store";

pub(crate) fn catalog_agents() -> Option<PathBuf> {
    live().map(|live| live.folder.join(CATALOG_AGENTS))
}

pub(crate) fn key_store() -> Option<PathBuf> {
    live()
        .map(|live| live.folder.join(KEY_STORE))
        .filter(|store| store.is_dir())
}

pub(crate) fn program(basename: &str) -> Option<PathBuf> {
    if basename.contains('/') || basename.starts_with('.') {
        return None;
    }
    live()
        .map(|live| live.folder.join(PROGRAMS).join(basename))
        .filter(|program| program.is_file())
}

/// Why the control reader could not start.
#[derive(Debug)]
pub enum StartError {
    /// A reader already runs in this process.
    Running,
    /// The control folder could not be used.
    Folder(io::Error),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Running => formatter.write_str("the eval control reader already runs"),
            StartError::Folder(error) => write!(formatter, "the eval control folder: {error}"),
        }
    }
}

impl std::error::Error for StartError {}

/// The running reader; dropping it stops the reader.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        *LIVE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        sim::set_jitter(None);
    }
}

struct Reader {
    live: Arc<Live>,
    ack: PathBuf,
    clock: u64,
    faults: Option<u64>,
    unknown_flags: Vec<String>,
    written: Option<Ack>,
}

impl Reader {
    fn poll(&mut self) -> io::Result<()> {
        let mut refused = Vec::new();
        let (line, unread) = read_clock(&read_or_empty(&self.live.folder.join("clock.jsonl"))?);
        refused.extend(unread);
        if let Some(line) = line.filter(|line| line.seq > self.clock) {
            sim::apply(Offsets {
                monotonic: Duration::from_millis(line.mono_ms),
                wall: Duration::from_millis(line.wall_ms),
            });
            self.clock = line.seq;
        }
        let text = read_or_empty(&self.live.folder.join("faults.json"))?;
        if !text.trim().is_empty() {
            match read_faults(&text) {
                Ok(faults)
                    if self.faults.is_none_or(|applied| faults.seq > applied)
                        && !faults.refused.is_empty() =>
                {
                    self.faults = Some(faults.seq);
                    self.unknown_flags = faults.refused;
                }
                Ok(faults) if self.faults.is_none_or(|applied| faults.seq > applied) => {
                    sim::set_jitter(faults.jitter);
                    *self
                        .live
                        .applied
                        .write()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Applied {
                        slow_store: faults.slow_store,
                        flags: faults.flags,
                    };
                    self.faults = Some(faults.seq);
                    self.unknown_flags = faults.refused;
                }
                Ok(_) => {}
                Err(reason) => refused.push(reason),
            }
        }
        refused.extend(self.unknown_flags.iter().cloned());
        let ack = Ack {
            pid: std::process::id(),
            features: FEATURES.map(str::to_owned).to_vec(),
            clock: self.clock,
            faults: self.faults.unwrap_or(0),
            refused,
        };
        if self.written.as_ref() != Some(&ack) {
            write_atomically(
                &self.ack,
                &serde_json::to_vec(&ack).map_err(io::Error::other)?,
            )?;
            self.written = Some(ack);
        }
        Ok(())
    }
}

fn read_or_empty(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let partial = path.with_extension(format!("{}.partial", std::process::id()));
    fs::write(&partial, bytes)?;
    fs::rename(&partial, path)
}

/// Starts reading `folder` as `process`: applies what it already says and
/// acknowledges it before returning, then polls it on a thread of its own.
pub fn start(folder: &Path, process: &str) -> Result<Running, StartError> {
    let mut slot = LIVE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_some() {
        return Err(StartError::Running);
    }
    let seen = folder.join("seen");
    fs::create_dir_all(&seen).map_err(StartError::Folder)?;
    let live = Arc::new(Live {
        folder: folder.to_owned(),
        applied: RwLock::new(Applied {
            slow_store: None,
            flags: BTreeSet::new(),
        }),
    });
    let mut reader = Reader {
        live: live.clone(),
        ack: seen.join(format!("{process}.json")),
        clock: 0,
        faults: None,
        unknown_flags: Vec::new(),
        written: None,
    };
    reader.poll().map_err(StartError::Folder)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let thread = std::thread::Builder::new()
        .name("eval-control".into())
        .spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                os::sleep(POLL);
                if let Err(error) = reader.poll() {
                    eprintln!("eval control: {error}");
                }
            }
        })
        .map_err(StartError::Folder)?;
    *slot = Some(live);
    drop(slot);
    Ok(Running {
        stop,
        thread: Some(thread),
    })
}
