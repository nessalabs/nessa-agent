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
    fn read(stderr: String) -> Self {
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

pub struct Master {
    program: SshProgram,
    alias: SshAlias,
    names: ForwardNames,
    child: Option<Child>,
    said: Arc<Mutex<String>>,
}

impl Master {
    pub fn start(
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
        if let Some(stderr) = child.stderr.take() {
            collect(stderr, said.clone());
        }
        let mut master = Self {
            program: program.clone(),
            alias: alias.clone(),
            names,
            child: Some(child),
            said,
        };
        let deadline = clock::now() + within;
        loop {
            if let Some(child) = master.child.as_mut() {
                if let Ok(Some(_)) = child.try_wait() {
                    master.child = None;
                    clock::sleep(POLL);
                    return Err(SshFailure::read(master.said()));
                }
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

    pub fn alive(&mut self) -> bool {
        match self.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn control(&self, request: Control) -> bool {
        self.program
            .command(&control_args(&self.names.control, &self.alias, request))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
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
        let output = self
            .program
            .command(&forward_args(
                &self.names.control,
                &self.alias,
                &self.names.local,
                remote,
            ))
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

    fn stop_now(&mut self) {
        if let Some(mut child) = self.child.take() {
            if matches!(child.try_wait(), Ok(None)) {
                self.control(Control::Exit);
                let deadline = clock::now() + STOP_WAIT;
                while matches!(child.try_wait(), Ok(None)) && clock::now() < deadline {
                    clock::sleep(POLL);
                }
                let _ = child.kill();
                let _ = child.wait();
            }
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
