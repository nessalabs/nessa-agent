//! How a dynamic app's server starts and stops, played with substitutes for
//! the clock, the program and the readiness probe: a launch the computer
//! refuses, a server that ends, never answers, or cannot be read, and one
//! that will not end when its input closes.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nessa_app_package::{
    ready_proof, start_server, verify_package, AppCredentialRecord, ReadyProbe, ServerClock,
    ServerLaunch, ServerPorts, ServerProcess, ServerProcesses, ServerRefusal, VerifiedPackage,
    APP_CREDENTIAL,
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
/// None; or with someone else's proof when `wrong`.
struct Answers {
    after: Option<u32>,
    wrong: bool,
    looks: Mutex<u32>,
}

impl ReadyProbe for Answers {
    fn answers_ready(&self, _port: u16, proof: &str) -> bool {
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

struct Stage {
    package: VerifiedPackage,
    folder: tempfile::TempDir,
    clock: Arc<Passing>,
    seen: Arc<Mutex<Seen>>,
}

fn declaration(path: &str, bytes: &[u8]) -> Value {
    json!({"path": path, "sizeBytes": bytes.len(), "sha256": hex::encode(Sha256::digest(bytes))})
}

fn stage() -> Stage {
    let assets = BTreeMap::from([
        ("index.html".to_owned(), b"abc".to_vec()),
        ("server/main.mjs".to_owned(), b"export {}".to_vec()),
    ]);
    let manifest = json!({
        "schemaVersion": 1, "appId": "calendar", "packageVersion": "1.0.0",
        "entrypoint": "index.html", "requestedCapabilities": ["list"],
        "assets": assets.iter().map(|(path, bytes)| declaration(path, bytes)).collect::<Vec<_>>(),
        "server": {"entry": "server/main.mjs", "runtime": "node"},
    });
    let package = verify_package(serde_json::to_vec(&manifest).unwrap(), assets).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let record = AppCredentialRecord {
        credential: "secret".into(),
        stage: "dev".into(),
        data_dir: None,
        instance: Some("ci-1".into()),
        expires_at: None,
    };
    std::fs::write(folder.path().join(APP_CREDENTIAL), record.encode().unwrap()).unwrap();
    Stage {
        package,
        folder,
        clock: Arc::new(Passing::default()),
        seen: Arc::default(),
    }
}

impl Stage {
    fn start(
        &self,
        programs: Programs,
        answers: Answers,
    ) -> Result<nessa_app_package::RunningServer, ServerRefusal> {
        let ports = ServerPorts {
            clock: self.clock.clone(),
            processes: Arc::new(programs),
            ready: Arc::new(answers),
        };
        start_server(
            &self.package,
            self.folder.path(),
            b"export {}",
            Some("node".into()),
            &ports,
        )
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
}

fn answers(after: Option<u32>) -> Answers {
    Answers {
        after,
        wrong: false,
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
    {
        let seen = stage.seen.lock().unwrap();
        let launch = &seen.launches[0];
        let env: BTreeMap<_, _> = launch.env.iter().cloned().collect();
        assert_eq!(env["NESSA_APP_ID"], "calendar");
        assert_eq!(env["NESSA_APP_PORT"], server.port().to_string());
        assert_eq!(env["NESSA_APP_TOKEN"], server.token());
        assert_eq!(env["NESSA_APP_CREDENTIAL"], "secret");
        assert_eq!(env["NESSA_INSTANCE"], "ci-1");
        assert!(!env.contains_key("NESSA_DATA_DIR"));
        assert_eq!(launch.dir, stage.folder.path().join("server"));
    }
    drop(server);
    let seen = stage.seen.lock().unwrap();
    // It ended when its input closed: nothing was killed.
    assert!(seen.input_closed);
    assert_eq!(seen.killed, 0);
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
fn a_server_that_ends_before_answering_did_not_start() {
    let stage = stage();
    std::fs::write(stage.folder.path().join("server.log"), "").unwrap();
    let refusal = stage
        .start(stage.programs(Plays::Ended), answers(Some(1)))
        .unwrap_err();
    assert!(
        matches!(refusal, ServerRefusal::DidNotStart(_)),
        "{refusal:?}"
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
