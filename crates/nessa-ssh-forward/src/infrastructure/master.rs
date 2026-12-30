#![allow(clippy::disallowed_types)]
use crate::domain::{
    command_args, control_args, forward_args, master_args, read_exit, Control, ExitReading,
    ForwardNames, Resolved, SshAlias,
};
use nessa_timer::clock::os as clock;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const MAX_STDOUT: u64 = 16 * 1024 * 1024;
const MAX_STDERR: usize = 64 * 1024;
const POLL: Duration = Duration::from_millis(100);
const STOP_WAIT: Duration = Duration::from_secs(5);
const SAID_WAIT: Duration = Duration::from_secs(1);
const CONTROL_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct SshProgram {
    pub program: OsString,
    pub path: Option<OsString>,
}

impl SshProgram {
    fn command(&self, args: &[OsString]) -> Command {
        let mut command = Command::new(&self.program);
        command.args(args);
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        command
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshFailure {
    NeedsInteractiveAuth(String),
    ForwardingDisabled(String),
    Lost(String),
    TimedOut,
    Spawn(String),
}

impl SshFailure {
    pub(crate) fn read(stderr: String) -> Self {
        match read_exit(&stderr) {
            ExitReading::NeedsInteractiveAuth => Self::NeedsInteractiveAuth(stderr),
            ExitReading::ForwardingDisabled => Self::ForwardingDisabled(stderr),
            ExitReading::Other => Self::Lost(stderr),
        }
    }
}

impl std::fmt::Display for SshFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let said = |text: &str| text.trim().lines().last().unwrap_or("").to_owned();
        match self {
            Self::NeedsInteractiveAuth(text) => {
                write!(formatter, "ssh needs to ask for something: {}", said(text))
            }
            Self::ForwardingDisabled(text) => write!(
                formatter,
                "the server refuses socket forwarding: {}",
                said(text)
            ),
            Self::Lost(text) => write!(formatter, "the ssh connection failed: {}", said(text)),
            Self::TimedOut => formatter.write_str("ssh did not connect in time"),
            Self::Spawn(text) => write!(formatter, "ssh could not be started: {text}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteOutput {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

fn collect(mut reader: impl Read + Send + 'static, into: Arc<Mutex<String>>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        while let Ok(read) = reader.read(&mut buffer) {
            if read == 0 {
                break;
            }
            if let Ok(mut text) = into.lock() {
                if text.len() < MAX_STDERR {
                    text.push_str(&String::from_utf8_lossy(&buffer[..read]));
                }
            }
        }
    })
}

#[derive(Default)]
struct SlotState {
    stopped: bool,
    child: Option<Child>,
}

#[derive(Default)]
pub struct MasterSlot {
    state: Mutex<SlotState>,
}

impl MasterSlot {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn stop(&self) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        state.stopped = true;
        if let Some(child) = state.child.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                // SAFETY: the child is not reaped while this lock is held, so its pid is still ours.
                let _ = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
            }
        }
    }

    pub fn kill(&self) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        state.stopped = true;
        if let Some(child) = state.child.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
            }
        }
    }

    pub fn stopped(&self) -> bool {
        self.state.lock().map_or(true, |state| state.stopped)
    }

    fn put(&self, mut child: Child) -> bool {
        let Ok(mut state) = self.state.lock() else {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        };
        if state.stopped {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        state.child = Some(child);
        true
    }

    fn alive(&self) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        match state.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn take(&self) -> Option<Child> {
        self.state
            .lock()
            .ok()
            .and_then(|mut state| state.child.take())
    }
}

pub struct Master {
    program: SshProgram,
    alias: SshAlias,
    names: ForwardNames,
    slot: Arc<MasterSlot>,
    said: Arc<Mutex<String>>,
    reader: Option<JoinHandle<()>>,
}

impl Master {
    pub fn start(
        program: &SshProgram,
        alias: &SshAlias,
        names: ForwardNames,
        within: Duration,
    ) -> Result<Self, SshFailure> {
        Self::start_in(MasterSlot::new(), program, alias, names, within)
    }

    pub fn start_in(
        slot: Arc<MasterSlot>,
        program: &SshProgram,
        alias: &SshAlias,
        names: ForwardNames,
        within: Duration,
    ) -> Result<Self, SshFailure> {
        for stale in [&names.control, &names.local] {
            let _ = std::fs::remove_file(stale);
        }
        let mut child = program
            .command(&master_args(&names.control, alias))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| SshFailure::Spawn(error.to_string()))?;
        let said = Arc::new(Mutex::new(String::new()));
        let reader = child
            .stderr
            .take()
            .map(|stderr| collect(stderr, said.clone()));
        if !slot.put(child) {
            return Err(SshFailure::Lost("stopped".into()));
        }
        let mut master = Self {
            program: program.clone(),
            alias: alias.clone(),
            names,
            slot,
            said,
            reader,
        };
        let deadline = clock::now() + within;
        loop {
            if !master.alive() {
                return Err(SshFailure::read(master.said_after_exit()));
            }
            if master.control(Control::Check) {
                return Ok(master);
            }
            if clock::now() >= deadline {
                master.stop_now();
                return Err(SshFailure::TimedOut);
            }
            clock::sleep(POLL);
        }
    }

    pub fn names(&self) -> &ForwardNames {
        &self.names
    }

    pub fn said(&self) -> String {
        self.said
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    pub fn said_after_exit(&mut self) -> String {
        if let Some(reader) = self.reader.take() {
            let deadline = clock::now() + SAID_WAIT;
            while !reader.is_finished() && clock::now() < deadline {
                clock::sleep(Duration::from_millis(10));
            }
            if reader.is_finished() {
                let _ = reader.join();
            }
        }
        self.said()
    }

    pub fn alive(&self) -> bool {
        self.slot.alive()
    }

    fn control(&self, request: Control) -> bool {
        let Ok(mut client) = self
            .program
            .command(&control_args(&self.names.control, &self.alias, request))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let deadline = clock::now() + CONTROL_WAIT;
        loop {
            match client.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) if clock::now() < deadline => clock::sleep(Duration::from_millis(10)),
                _ => {
                    let _ = client.kill();
                    let _ = client.wait();
                    return false;
                }
            }
        }
    }

    pub fn run(&self, remote: &[&str], input: Vec<u8>) -> Result<RemoteOutput, SshFailure> {
        let mut child = self
            .program
            .command(&command_args(&self.names.control, &self.alias, remote))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| SshFailure::Spawn(error.to_string()))?;
        let writer = child.stdin.take().map(|mut stdin| {
            std::thread::spawn(move || {
                let _ = stdin.write_all(&input);
            })
        });
        let stderr = Arc::new(Mutex::new(String::new()));
        let reader = child
            .stderr
            .take()
            .map(|pipe| collect(pipe, stderr.clone()));
        let mut stdout = Vec::new();
        if let Some(pipe) = child.stdout.take() {
            let _ = pipe.take(MAX_STDOUT).read_to_end(&mut stdout);
        }
        let status = child
            .wait()
            .map_err(|error| SshFailure::Lost(error.to_string()))?;
        if let Some(writer) = writer {
            let _ = writer.join();
        }
        if let Some(reader) = reader {
            let _ = reader.join();
        }
        let stderr = stderr.lock().map(|text| text.clone()).unwrap_or_default();
        if status.code() == Some(255) {
            return Err(SshFailure::read(stderr));
        }
        Ok(RemoteOutput {
            code: status.code(),
            stdout,
            stderr,
        })
    }

    pub fn forward(&self, remote: &str) -> Result<&Path, SshFailure> {
        let args = forward_args(&self.names.control, &self.alias, &self.names.local, remote)
            .ok_or_else(|| {
                SshFailure::Lost("the host's gateway socket path is not a valid unix path".into())
            })?;
        let output = self
            .program
            .command(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| SshFailure::Spawn(error.to_string()))?;
        if output.status.success() {
            Ok(&self.names.local)
        } else {
            Err(SshFailure::read(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ))
        }
    }

    pub fn gateway_socket(&self) -> Result<String, SshFailure> {
        let nonce = super::status::fresh_nonce();
        let script =
            format!("exec \"$HOME/.nessa/host/current/nessa\" service status --nonce {nonce}\n");
        let output = self.run(&["sh", "-s"], script.into_bytes())?;
        let reading = super::status::read_status(&output.stdout, &nonce);
        match reading {
            Some(super::status::GatewayStatus::Serving { socket }) => Ok(socket),
            Some(super::status::GatewayStatus::NotServing(why)) => Err(SshFailure::Lost(why)),
            None => Err(SshFailure::Lost(format!(
                "nessa service status printed no receipt: {}",
                output.stderr.trim().lines().last().unwrap_or("")
            ))),
        }
    }

    fn stop_now(&mut self) {
        if self.slot.alive() {
            self.control(Control::Exit);
            let deadline = clock::now() + STOP_WAIT;
            while self.slot.alive() && clock::now() < deadline {
                clock::sleep(POLL);
            }
        }
        self.slot.kill();
        if let Some(mut child) = self.slot.take() {
            let _ = child.wait();
        }
        for socket in [&self.names.control, &self.names.local] {
            let _ = std::fs::remove_file(socket);
        }
    }

    pub fn stop(mut self) {
        self.stop_now();
    }
}

impl Drop for Master {
    fn drop(&mut self) {
        self.stop_now();
    }
}

pub fn resolve(program: &SshProgram, alias: &SshAlias) -> Result<Resolved, SshFailure> {
    let args: Vec<OsString> = vec!["-G".into(), "--".into(), alias.as_str().into()];
    let output = program
        .command(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| SshFailure::Spawn(error.to_string()))?;
    if !output.status.success() {
        return Err(SshFailure::read(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(crate::domain::resolved_from(&String::from_utf8_lossy(
        &output.stdout,
    )))
}
