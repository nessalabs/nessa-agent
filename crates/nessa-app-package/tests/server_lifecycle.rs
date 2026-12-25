//! How a dynamic app's server starts and stops, played with substitutes for
//! everything outside the process (the clock, the program, the loopback,
//! the launch token and the files): a credential that cannot be read, a
//! runtime that is not installed, a folder that cannot be written, no free
//! port or randomness, a launch the computer refuses, a server that ends,
//! never answers, or cannot be read, and one that will not end when its
//! input closes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nessa_app_package::{
    ready_proof, start_server, verify_package, AppCredentialRecord, LaunchTokens, Loopback,
    RunningServer, ServerClock, ServerFiles, ServerLaunch, ServerPorts, ServerProcess,
    ServerProcesses, ServerRefusal, ServerRuntime, VerifiedPackage, APP_CREDENTIAL,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Time that passes only when the code under test pauses.
#[derive(Default)]
struct Passing {
    paused: Mutex<Duration>,
    start: Mutex<Option<Instant>>,
}

impl ServerClock for Passing {
    fn now(&self) -> Instant {
        let start = *self.start.lock().unwrap().get_or_insert_with(Instant::now);
        start + *self.paused.lock().unwrap()
    }

    fn pause(&self, pause: Duration) {
        *self.paused.lock().unwrap() += pause;
    }
}

/// How the played server behaves.
#[derive(Clone, Copy)]
enum Plays {
    /// Runs until its input closes.
    Honest,
    /// Runs until killed, whatever happens to its input.
    Stubborn,
    /// Has ended by the first look.
    Ended,
    /// Its state cannot be read.
    Unreadable,
}

/// What happened to the played server.
#[derive(Default)]
struct Seen {
    launches: Vec<ServerLaunch>,
    input_closed: bool,
    killed: u32,
}

struct Programs {
    plays: Plays,
    refuse: bool,
    kill_fails: bool,
    seen: Arc<Mutex<Seen>>,
}

impl ServerProcesses for Programs {
    fn launch(&self, launch: ServerLaunch) -> Result<Box<dyn ServerProcess>, String> {
        if self.refuse {
            return Err("node: no such file".into());
        }
        self.seen.lock().unwrap().launches.push(launch);
        Ok(Box::new(Program {
            plays: self.plays,
            kill_fails: self.kill_fails,
            seen: self.seen.clone(),
        }))
    }
}

struct Program {
    plays: Plays,
    kill_fails: bool,
    seen: Arc<Mutex<Seen>>,
}

impl ServerProcess for Program {
    fn running(&mut self) -> Result<bool, String> {
        let seen = self.seen.lock().unwrap();
        if seen.killed > 0 && !self.kill_fails {
            return Ok(false);
        }
        match self.plays {
            Plays::Honest => Ok(!seen.input_closed),
            Plays::Stubborn => Ok(true),
            Plays::Ended => Ok(false),
            Plays::Unreadable => Err("no such process".into()),
        }
    }

    fn close_input(&mut self) {
        self.seen.lock().unwrap().input_closed = true;
    }

    fn kill(&mut self) -> Result<(), String> {
        self.seen.lock().unwrap().killed += 1;
        if self.kill_fails {
            Err("operation not permitted".into())
        } else {
            Ok(())
        }
    }
}

/// Answers with the launch's proof from the `after`th look on, never when
/// None; or with someone else's proof when `wrong`. Has no free port when
/// `full`.
struct Answers {
    after: Option<u32>,
    wrong: bool,
    full: bool,
    looks: Mutex<u32>,
}

impl Loopback for Answers {
    fn free_port(&self) -> Result<u16, String> {
        if self.full {
            Err("no free port".into())
        } else {
            Ok(41_234)
        }
    }

    fn answers_ready(&self, port: u16, proof: &str) -> bool {
        assert_eq!(port, 41_234);
        let mut looks = self.looks.lock().unwrap();
        *looks += 1;
        let answered = if self.wrong {
            ready_proof("another launch")
        } else {
            proof.to_owned()
        };
        self.after.is_some_and(|after| *looks >= after) && answered == proof
    }
}

/// The launch token, or no randomness when `fails`.
struct Tokens {
    fails: bool,
}

impl LaunchTokens for Tokens {
    fn token(&self) -> Result<String, String> {
        if self.fails {
            Err("no randomness".into())
        } else {
            Ok("ab".repeat(32))
        }
    }
}

/// The launcher folder, held in memory.
#[derive(Default)]
struct Files {
    credential: Option<Vec<u8>>,
    read_only: bool,
    no_runtime: bool,
    log: String,
    written: Mutex<BTreeMap<PathBuf, Vec<u8>>>,
}

impl ServerFiles for Files {
    fn read_credential(&self, path: &Path, limit: usize) -> Result<Vec<u8>, String> {
        assert!(path.ends_with(APP_CREDENTIAL));
        let bytes = self.credential.clone().ok_or("permission denied")?;
        Ok(bytes.into_iter().take(limit + 1).collect())
    }

    fn replace_folder(
        &self,
        _root: &Path,
        files: BTreeMap<PathBuf, Vec<u8>>,
    ) -> Result<(), String> {
        if self.read_only {
            return Err("read-only file system".into());
        }
        *self.written.lock().unwrap() = files;
        Ok(())
    }

    fn log_tail(&self, _path: &Path, _bytes: u64) -> String {
        self.log.clone()
    }

    fn find_runtime(&self, _runtime: ServerRuntime) -> Option<PathBuf> {
        (!self.no_runtime).then(|| PathBuf::from("/usr/local/bin/node"))
    }
}

struct Stage {
    package: VerifiedPackage,
    folder: PathBuf,
    clock: Arc<Passing>,
    seen: Arc<Mutex<Seen>>,
    files: Arc<Files>,
    tokens_fail: bool,
}

fn declaration(path: &str, bytes: &[u8]) -> Value {
    json!({"path": path, "sizeBytes": bytes.len(), "sha256": hex::encode(Sha256::digest(bytes))})
}

fn credential() -> Vec<u8> {
    AppCredentialRecord {
        credential: "secret".into(),
        stage: "dev".into(),
        data_dir: None,
        instance: Some("ci-1".into()),
        expires_at: None,
    }
    .encode()
    .unwrap()
}

fn stage() -> Stage {
    stage_with(Files {
        credential: Some(credential()),
        ..Files::default()
    })
}

fn stage_with(files: Files) -> Stage {
    let assets = BTreeMap::from([
        ("index.html".to_owned(), b"abc".to_vec()),
        ("server/main.mjs".to_owned(), b"export {}".to_vec()),
    ]);
    let manifest = json!({
        "schemaVersion": 1, "appId": "calendar", "packageVersion": "1.0.0",
        "entrypoint": "index.html", "requestedCapabilities": ["sessions.read"],
        "assets": assets.iter().map(|(path, bytes)| declaration(path, bytes)).collect::<Vec<_>>(),
        "server": {"entry": "server/main.mjs", "runtime": "node"},
    });
    Stage {
        package: verify_package(serde_json::to_vec(&manifest).unwrap(), assets).unwrap(),
        folder: PathBuf::from("/launchers/calendar"),
        clock: Arc::new(Passing::default()),
        seen: Arc::default(),
        files: Arc::new(files),
        tokens_fail: false,
    }
}

impl Stage {
    fn start(&self, programs: Programs, answers: Answers) -> Result<RunningServer, ServerRefusal> {
        let ports = ServerPorts {
            clock: self.clock.clone(),
            processes: Arc::new(programs),
            loopback: Arc::new(answers),
            tokens: Arc::new(Tokens {
                fails: self.tokens_fail,
            }),
            files: self.files.clone(),
        };
        // None: the runtime is looked for, as the host does.
        start_server(&self.package, &self.folder, b"client", None, &ports)
    }

    fn programs(&self, plays: Plays) -> Programs {
        Programs {
            plays,
            refuse: false,
            kill_fails: false,
            seen: self.seen.clone(),
        }
    }

    fn paused(&self) -> Duration {
        *self.clock.paused.lock().unwrap()
    }

    fn launched(&self) -> bool {
        !self.seen.lock().unwrap().launches.is_empty()
    }
}

fn answers(after: Option<u32>) -> Answers {
    Answers {
        after,
        wrong: false,
        full: false,
        looks: Mutex::new(0),
    }
}

#[test]
fn a_server_that_answers_runs_with_this_launch_and_ends_when_let_go() {
    let stage = stage();
    let server = stage
        .start(stage.programs(Plays::Honest), answers(Some(3)))
        .unwrap();
    // Two looks went unanswered, one pause after each.
    assert_eq!(stage.paused(), Duration::from_millis(100));
    assert_eq!(server.port(), 41_234);
    assert_eq!(server.token(), "ab".repeat(32));
    {
        let seen = stage.seen.lock().unwrap();
        let launch = &seen.launches[0];
        let env: BTreeMap<_, _> = launch.env.iter().cloned().collect();
        assert_eq!(env["NESSA_APP_ID"], "calendar");
        assert_eq!(env["NESSA_APP_PORT"], "41234");
        assert_eq!(env["NESSA_APP_TOKEN"], server.token());
        assert_eq!(env["NESSA_APP_CREDENTIAL"], "secret");
        assert_eq!(env["NESSA_INSTANCE"], "ci-1");
        assert!(!env.contains_key("NESSA_DATA_DIR"));
        assert_eq!(launch.dir, stage.folder.join("server"));
        assert_eq!(launch.program, PathBuf::from("/usr/local/bin/node"));
        assert_eq!(launch.log, stage.folder.join("server.log"));
    }
    {
        // The package's files, then Nessa's own client and the bootstrap.
        let written = stage.files.written.lock().unwrap();
        let root = stage.folder.join("server");
        assert_eq!(written[&root.join("server/main.mjs")], b"export {}");
        assert_eq!(
            written[&root.join("node_modules/@nessa/client/index.mjs")],
            b"client"
        );
        assert!(written.contains_key(&root.join(".nessa-bootstrap.mjs")));
    }
    drop(server);
    let seen = stage.seen.lock().unwrap();
    // It ended when its input closed: nothing was killed.
    assert!(seen.input_closed);
    assert_eq!(seen.killed, 0);
}

#[test]
fn a_credential_that_cannot_be_read_or_is_not_whole_is_refused_before_anything_runs() {
    for bytes in [None, Some(b"{\"credential\":".to_vec())] {
        let stage = stage_with(Files {
            credential: bytes,
            ..Files::default()
        });
        let refusal = stage
            .start(stage.programs(Plays::Honest), answers(Some(1)))
            .unwrap_err();
        assert_eq!(refusal, ServerRefusal::Credential);
        assert!(!stage.launched());
    }
}

#[test]
fn a_runtime_that_is_not_installed_is_named() {
    let stage = stage_with(Files {
        credential: Some(credential()),
        no_runtime: true,
        ..Files::default()
    });
    let refusal = stage
        .start(stage.programs(Plays::Honest), answers(Some(1)))
        .unwrap_err();
    assert_eq!(refusal, ServerRefusal::NoRuntime(ServerRuntime::Node));
    assert!(!stage.launched());
}

#[test]
fn a_folder_that_cannot_be_written_is_said() {
    let stage = stage_with(Files {
        credential: Some(credential()),
        read_only: true,
        ..Files::default()
    });
    let refusal = stage
        .start(stage.programs(Plays::Honest), answers(Some(1)))
        .unwrap_err();
    assert_eq!(
        refusal,
        ServerRefusal::Files("read-only file system".into())
    );
    assert!(!stage.launched());
}

#[test]
fn no_free_port_or_no_randomness_starts_nothing() {
    let stage = stage();
    let mut full = answers(Some(1));
    full.full = true;
    let refusal = stage
        .start(stage.programs(Plays::Honest), full)
        .unwrap_err();
    assert_eq!(refusal, ServerRefusal::Spawn("no free port".into()));
    assert!(!stage.launched());

    let mut stage = self::stage();
    stage.tokens_fail = true;
    let refusal = stage
        .start(stage.programs(Plays::Honest), answers(Some(1)))
        .unwrap_err();
    assert_eq!(refusal, ServerRefusal::Spawn("no randomness".into()));
    assert!(!stage.launched());
}

#[test]
fn a_launch_the_computer_refuses_is_said() {
    let stage = stage();
    let mut programs = stage.programs(Plays::Honest);
    programs.refuse = true;
    let refusal = stage.start(programs, answers(Some(1))).unwrap_err();
    assert_eq!(refusal, ServerRefusal::Spawn("node: no such file".into()));
}

#[test]
fn a_server_that_ends_before_answering_did_not_start_and_its_log_says_why() {
    let stage = stage_with(Files {
        credential: Some(credential()),
        log: "SyntaxError: Unexpected token".into(),
        ..Files::default()
    });
    let refusal = stage
        .start(stage.programs(Plays::Ended), answers(Some(1)))
        .unwrap_err();
    assert_eq!(
        refusal,
        ServerRefusal::DidNotStart("SyntaxError: Unexpected token".into())
    );
    assert_eq!(stage.paused(), Duration::ZERO);
}

#[test]
fn a_server_whose_state_cannot_be_read_did_not_start_and_is_ended() {
    let stage = stage();
    let refusal = stage
        .start(stage.programs(Plays::Unreadable), answers(Some(1)))
        .unwrap_err();
    assert_eq!(
        refusal,
        ServerRefusal::DidNotStart("its state could not be read: no such process".into())
    );
    // Not known to have ended, so it is killed at once.
    assert_eq!(stage.seen.lock().unwrap().killed, 1);
}

#[test]
fn a_server_that_never_answers_is_refused_once_the_start_wait_passes() {
    let stage = stage();
    let refusal = stage
        .start(stage.programs(Plays::Honest), answers(None))
        .unwrap_err();
    let ServerRefusal::DidNotStart(said) = refusal else {
        panic!("refused as {refusal:?}");
    };
    assert!(
        said.starts_with("no answer on its port after 20 s"),
        "{said}"
    );
    // The 20 s start wait, at most one look past it; it then ended as soon
    // as its input closed.
    let paused = stage.paused();
    assert!(
        paused >= Duration::from_secs(20) && paused < Duration::from_millis(20_050),
        "{paused:?}"
    );
    assert_eq!(stage.seen.lock().unwrap().killed, 0);
}

#[test]
fn an_answer_with_another_launchs_proof_is_not_readiness() {
    let stage = stage();
    let mut wrong = answers(Some(1));
    wrong.wrong = true;
    let refusal = stage
        .start(stage.programs(Plays::Honest), wrong)
        .unwrap_err();
    assert!(
        matches!(refusal, ServerRefusal::DidNotStart(_)),
        "{refusal:?}"
    );
}

#[test]
fn a_server_that_ignores_its_closed_input_is_killed_once_the_stop_wait_passes() {
    let stage = stage();
    let server = stage
        .start(stage.programs(Plays::Stubborn), answers(Some(1)))
        .unwrap();
    drop(server);
    let paused = stage.paused();
    assert!(
        paused >= Duration::from_secs(2) && paused < Duration::from_millis(2_050),
        "{paused:?}"
    );
    let seen = stage.seen.lock().unwrap();
    assert!(seen.input_closed);
    assert_eq!(seen.killed, 1);
}

#[test]
fn a_kill_that_fails_does_not_stop_the_host_letting_go() {
    let stage = stage();
    let mut programs = stage.programs(Plays::Stubborn);
    programs.kill_fails = true;
    let server = stage.start(programs, answers(Some(1))).unwrap();
    drop(server);
    assert_eq!(stage.seen.lock().unwrap().killed, 1);
}
