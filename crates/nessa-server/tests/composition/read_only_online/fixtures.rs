//! Canonical gateway setup, with the real native listener and a device paired
//! through it, and separate client process support.
#[path = "fixtures/catalogue.rs"]
mod catalogue;
#[path = "fixtures/client.rs"]
mod client;
#[cfg(unix)]
#[path = "fixtures/edge.rs"]
mod edge;
#[path = "fixtures/gateway.rs"]
mod gateway;
#[path = "fixtures/semantic.rs"]
mod semantic;
pub(super) use client::{command, FollowChild, WireClient};
#[cfg(unix)]
pub(super) use edge::{Edge, EndsProcess};
use nessa_local_storage::OpenMode;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use uuid::Uuid;

const GATEWAY: &str = "composition::read_only_online_tests::fixtures::gateway::gateway_child";
const CLIENT: &str = "composition::read_only_online_tests::fixtures::client::client_child";
#[cfg(unix)]
const CLOUDFLARED: &str =
    "composition::read_only_online_tests::fixtures::edge::fake_cloudflared_child";
#[derive(Serialize, Deserialize)]
pub(super) struct Setup {
    pub(super) gateway: String,
    pub(super) organization: String,
    pub(super) owner: String,
    /// The paired device's issued credential id.
    pub(super) credential: String,
    /// Public key captured from authenticated owner status after the native claim.
    pub(super) claimed_device_key: [u8; 32],
    pub(super) receiver: String,
    pub(super) epoch: u64,
    pub(super) conversation: String,
    pub(super) empty: String,
    /// The second paired device's receiver; `live` mode only.
    pub(super) second_receiver: Option<String>,
    /// The second paired device's issued credential; `live` mode only.
    pub(super) second_credential: Option<String>,
}
/// A profile for this gateway's paired device whose cache is `cache`: the
/// fixture's own profile with that one field, in a new private file.
pub(super) fn profile_for(root: &Path, cache: &Path) -> String {
    profile_for_device(root, "profile.json", cache)
}
/// The same for the device whose fixture profile is `device` under `root`
/// (`profile-b.json` is live mode's second device).
pub(super) fn profile_for_device(root: &Path, device: &str, cache: &Path) -> String {
    let mut profile: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join(device)).unwrap()).unwrap();
    profile["cache"] = serde_json::json!(cache);
    let path = root.join(format!("profile-{}.json", uuid()));
    private_write(&path, &serde_json::to_vec(&profile).unwrap());
    path.to_string_lossy().into_owned()
}
pub(super) fn uuid() -> String {
    Uuid::new_v4().to_string()
}
pub(super) fn private_write(path: &Path, bytes: &[u8]) {
    nessa_local_storage::open(path, OpenMode::CreateNew)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}
pub(super) struct Gateway {
    child: Child,
    // Retained so a live gateway can answer later control lines; the other
    // modes print nothing after readiness.
    output: GatewayOutput,
    control: Option<ChildStdin>,
    stderr: StderrTail,
}

enum GatewayOutput {
    Pipe(BufReader<ChildStdout>),
    RecordPilot(RecordPilotOutput),
}

#[derive(Debug, Eq, PartialEq)]
enum RecordPilotReply {
    Ready,
    Committed,
    Revoked,
}

struct RecordPilotOutput {
    replies: Receiver<RecordPilotReply>,
    reader: Option<JoinHandle<()>>,
}

impl RecordPilotOutput {
    fn spawn(stdout: ChildStdout) -> Self {
        let (sender, replies) = sync_channel(3);
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                let reply = match line.trim() {
                    "ONLINE_READY" => RecordPilotReply::Ready,
                    "DONE commit" => RecordPilotReply::Committed,
                    "DONE revoke" => RecordPilotReply::Revoked,
                    _ => continue,
                };
                if sender.try_send(reply).is_err() {
                    return;
                }
            }
        });
        Self {
            replies,
            reader: Some(reader),
        }
    }

    fn expect(&self, expected: RecordPilotReply) {
        let actual = self
            .replies
            .recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|error| panic!("record pilot did not send {expected:?}: {error}"));
        assert_eq!(actual, expected);
    }
}

impl Gateway {
    pub(super) fn start(root: &Path) -> Self {
        Self::start_mode(root, "")
    }
    pub(super) fn start_mode(root: &Path, mode: &str) -> Self {
        Self::spawn(root, mode, Stdio::null(), None)
    }
    /// A gateway in `mode` that also serves a relay in its own process and
    /// is registered at it; the relay's address is in `relay-address`.
    pub(super) fn start_relayed(root: &Path, mode: &str) -> Self {
        Self::spawn(root, mode, Stdio::null(), Some("here"))
    }
    /// A relayed record pilot fixture that can append one complete save.
    pub(super) fn start_relayed_record_pilot(root: &Path) -> Self {
        Self::spawn(
            root,
            "record-head-native-pilot",
            Stdio::piped(),
            Some("here"),
        )
    }
    /// A direct record pilot fixture with no relay dispatcher.
    pub(super) fn start_direct_record_pilot(root: &Path) -> Self {
        Self::spawn(root, "record-head-native-pilot", Stdio::piped(), None)
    }
    pub(super) fn start_relayed_issued_owner_pilot(root: &Path) -> Self {
        Self::spawn(
            root,
            "record-head-owner-pilot",
            Stdio::piped(),
            Some("here"),
        )
    }

    pub(super) fn start_peer_view(root: &Path) -> Self {
        Self::spawn(root, "granted-peer-view", Stdio::piped(), None)
    }

    pub(super) fn start_direct_issued_owner_pilot(root: &Path) -> Self {
        Self::spawn(root, "record-head-owner-pilot", Stdio::piped(), None)
    }

    /// A gateway in `mode` registered at the relay the test serves at
    /// `relay`, which outlives it.
    pub(super) fn start_relayed_at(root: &Path, mode: &str, relay: &str) -> Self {
        Self::spawn(root, mode, Stdio::null(), Some(relay))
    }
    /// A gateway that also commits and revokes on request, from inside its own
    /// process, so its process-local watch producer sees the change.
    pub(super) fn start_live(root: &Path) -> Self {
        Self::spawn(root, "live", Stdio::piped(), None)
    }
    pub(super) fn start_catalogue(root: &Path) -> Self {
        Self::spawn(root, "catalogue", Stdio::piped(), None)
    }
    #[cfg(unix)]
    /// A catalogue gateway that also serves its web tunnel, with `program`
    /// (an [`Edge::program`]) standing in for cloudflared.
    pub(super) fn start_tunneled(root: &Path, program: &Path) -> Self {
        Self::spawn_with(root, "catalogue", Stdio::piped(), None, Some(program))
    }
    /// Actual Agent-produced semantic prefix and controlled terminal suffix.
    pub(super) fn start_semantic(root: &Path) -> Self {
        Self::spawn(root, "semantic", Stdio::piped(), None)
    }
    fn spawn(root: &Path, mode: &str, input: Stdio, relay: Option<&str>) -> Self {
        Self::spawn_with(root, mode, input, relay, None)
    }
    fn spawn_with(
        root: &Path,
        mode: &str,
        input: Stdio,
        relay: Option<&str>,
        tunnel: Option<&Path>,
    ) -> Self {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", GATEWAY, "--nocapture"])
            .env("NESSA_ONLINE_GATEWAY", root)
            .env("NESSA_ONLINE_GATE", mode);
        if let Some(relay) = relay {
            command.env("NESSA_ONLINE_RELAY", relay);
        } else {
            command.env_remove("NESSA_ONLINE_RELAY");
        }
        match tunnel {
            Some(program) => command.env("NESSA_TUNNEL_PROGRAM", program),
            None => command.env_remove("NESSA_TUNNEL_PROGRAM"),
        };
        let mut child = command
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let control = child.stdin.take();
        let mut stderr = StderrTail::spawn(child.stderr.take().unwrap());
        let stdout = child.stdout.take().unwrap();
        if matches!(
            mode,
            "record-head-native-pilot" | "record-head-owner-pilot" | "granted-peer-view"
        ) {
            let output = RecordPilotOutput::spawn(stdout);
            let gateway = Self {
                child,
                output: GatewayOutput::RecordPilot(output),
                control,
                stderr,
            };
            if let GatewayOutput::RecordPilot(output) = &gateway.output {
                output.expect(RecordPilotReply::Ready);
            }
            return gateway;
        }
        let mut output = BufReader::new(stdout);
        let mut line = String::new();
        loop {
            line.clear();
            if output.read_line(&mut line).unwrap() == 0 {
                let status = child.wait().unwrap();
                panic!("gateway failed ({status}): {}", stderr.finish());
            }
            if line.trim() == "ONLINE_READY" {
                break;
            }
        }
        Self {
            child,
            output: GatewayOutput::Pipe(output),
            control,
            stderr,
        }
    }
    fn send_control(&mut self, action: &str) {
        let control = self.control.as_mut().expect("live gateway control");
        writeln!(control, "{action}").unwrap();
        control.flush().unwrap();
    }

    /// Append one fixture record and require its post-commit acknowledgement.
    pub(super) fn commit_record_pilot(&mut self) {
        self.send_control("commit");
        let GatewayOutput::RecordPilot(output) = &self.output else {
            panic!("record pilot control requires a record pilot gateway");
        };
        output.expect(RecordPilotReply::Committed);
    }

    pub(super) fn revoke_record_pilot(&mut self) {
        self.send_control("revoke");
        let GatewayOutput::RecordPilot(output) = &self.output else {
            panic!("record pilot control requires a record pilot gateway");
        };
        output.expect(RecordPilotReply::Revoked);
    }

    /// Ask a live gateway to act and wait until it reports the effect done.
    pub(super) fn act(&mut self, action: &str) {
        self.send_control(action);
        let GatewayOutput::Pipe(output) = &mut self.output else {
            panic!("live control requires a live gateway");
        };
        let mut line = String::new();
        loop {
            line.clear();
            if output.read_line(&mut line).unwrap() == 0 {
                let status = self.child.wait().unwrap();
                panic!(
                    "gateway ended during {action} ({status}): {}",
                    self.stderr.finish()
                );
            }
            if line.trim() == format!("DONE {action}") {
                return;
            }
        }
    }
}

/// The child's stderr, kept to a tail so a full pipe cannot stall it and a
/// death still names the panic that closed stdout.
struct StderrTail {
    text: Arc<Mutex<String>>,
    reader: Option<JoinHandle<()>>,
}
impl StderrTail {
    fn spawn(stderr: ChildStderr) -> Self {
        let text = Arc::new(Mutex::new(String::new()));
        let shared = text.clone();
        let reader = std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let mut tail = shared.lock().unwrap();
                        tail.push_str(&line);
                        const LIMIT: usize = 8 * 1024;
                        if tail.len() > LIMIT {
                            // `drain` panics when the cut falls inside a multibyte character.
                            let mut excess = tail.len() - LIMIT;
                            while !tail.is_char_boundary(excess) {
                                excess += 1;
                            }
                            tail.drain(..excess);
                        }
                    }
                }
            }
        });
        Self {
            text,
            reader: Some(reader),
        }
    }

    fn finish(&mut self) -> String {
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        self.text.lock().unwrap().clone()
    }
}
impl Drop for Gateway {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let GatewayOutput::RecordPilot(output) = &mut self.output {
            if let Some(reader) = output.reader.take() {
                let _ = reader.join();
            }
        }
        let diagnostics = self.stderr.finish();
        if std::thread::panicking() {
            // Only these fixture-owned lines contain typed read state and timing.
            // Other child stderr may contain data unrelated to this failure.
            for line in diagnostics
                .lines()
                .filter(|line| line.starts_with("record fixture "))
            {
                eprintln!("{line}");
            }
        }
    }
}
