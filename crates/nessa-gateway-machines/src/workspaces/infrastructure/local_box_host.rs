#![allow(clippy::disallowed_types)]
use crate::workspaces::{
    application::{BoxCloud, BoxFuture, Settings},
    domain::{BoatConnection, CloudBoxError, CloudConnection, Failure, MadeFrom, PublicOrigin},
};
use async_trait::async_trait;
use std::{
    collections::BTreeMap,
    io::{self, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    process::{Child, Command},
};
use workspace_sdk::{
    domain::machines::{
        Backstop, Idempotency, Limits, MachineError, MachineKey, MachineRequest, MachineState,
        Made, Proven, RefusalCause, Refused, StopReason, KEY_LABEL,
    },
    ports::{
        ConnectionStream, FileChannel, IConnection, IConnectionProcess, IMachineCloud, IMachines,
        IRetiredKeys, ProcessEnd, ProcessExit, RunOutput, Seen, SocketForward, Submitted,
    },
    providers::CloudMachines,
};

/// The helper's own directory under a VM's home (`NESSA_BOX_DIR`'s default).
const BOX_DIR: &str = ".nessa-box";
/// Written in a VM's home once its stop took effect; a connect removes it.
const STOPPED: &str = "stopped";
/// Written in a VM's home while a slow stop has not taken effect.
const STOPPING: &str = "stopping";
/// How long a slow stop takes to take effect, unless its file says.
const SLOW_STOP: Duration = Duration::from_secs(4);
const REMOVING: &str = "removing";
const LABELS: &str = "labels";
const SLOW_ANSWER: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct LocalBoxHost {
    root: PathBuf,
}

impl LocalBoxHost {
    /// A stop or a removal that had not taken effect ended with the gateway
    /// that waited for it, so its VM runs on until it is asked for again.
    pub fn new(root: PathBuf) -> Self {
        for vm in std::fs::read_dir(root.join("vms"))
            .into_iter()
            .flatten()
            .flatten()
        {
            for waiting in [STOPPING, REMOVING] {
                let _ = std::fs::remove_file(vm.path().join(waiting));
            }
        }
        Self { root }
    }

    fn vm_dir(&self, vm: &str) -> Result<PathBuf, MachineError> {
        if vm.is_empty()
            || !vm
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(MachineError::InvalidInput);
        }
        Ok(self.root.join("vms").join(vm))
    }

    fn log(&self, line: &str) {
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("events.log"))
            .and_then(|mut file| writeln!(file, "{line}"));
        if let Err(error) = written {
            tracing::warn!(%error, "the local box host could not log an event");
        }
    }

    /// End every process the helper started in `dir`, as an archived VM
    /// keeps its disk and runs nothing, and wait until each has ended: a
    /// stopped VM runs nothing, and a process still exiting would keep
    /// writing into a directory being removed.
    async fn end_processes(dir: &Path) {
        let mut groups = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir.join(BOX_DIR)) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("pid") {
                continue;
            }
            let Some(pid) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| text.trim().parse::<i32>().ok())
                .filter(|pid| *pid > 1)
            else {
                continue;
            };
            // Each was started in a session of its own: its group goes too.
            let ended = std::process::Command::new("kill")
                .args(["-TERM", "--", &format!("-{pid}")])
                .stderr(std::process::Stdio::null())
                .status();
            match ended {
                Ok(_) => groups.push(pid),
                Err(error) => {
                    tracing::warn!(%error, pid, "the local box host could not end a process");
                }
            }
            let _ = std::fs::remove_file(&path);
        }
        for _ in 0..END_WAIT_STEPS {
            groups.retain(|pid| group_runs(*pid));
            if groups.is_empty() {
                return;
            }
            nessa_timer::clock::sleep(END_WAIT_STEP).await;
        }
        for pid in groups {
            tracing::warn!(pid, "a local box process outlived its stop; killing it");
            let _ = std::process::Command::new("kill")
                .args(["-KILL", "--", &format!("-{pid}")])
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
}

/// How long a stop waits for the box's processes to end, in steps.
const END_WAIT_STEP: Duration = Duration::from_millis(100);
const END_WAIT_STEPS: usize = 150;

/// Whether any process of the group led by `pid` still runs.
fn group_runs(pid: i32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", "--", &format!("-{pid}")])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Copy `from` into `to`, keeping each entry's mode; a missing `from` is an
/// image that leaves nothing in the home.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let entries = match std::fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            std::fs::create_dir_all(&target)?;
            std::fs::set_permissions(&target, entry.metadata()?.permissions())?;
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Two free loopback ports, for one VM's gateway and its tunnel's metrics.
fn free_ports() -> io::Result<(u16, u16)> {
    let first = TcpListener::bind("127.0.0.1:0")?;
    let second = TcpListener::bind("127.0.0.1:0")?;
    Ok((first.local_addr()?.port(), second.local_addr()?.port()))
}

/// `KEY=VALUE` lines; anything else is skipped.
fn read_env(path: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .filter(|(key, _)| !key.is_empty() && !key.starts_with('#'))
        .collect()
}

#[async_trait]
impl IConnection for LocalConnection {
    async fn stream(
        self: Arc<Self>,
        command: &str,
        first_line: Option<&[u8]>,
    ) -> workspace_sdk::Result<ConnectionStream> {
        let mut child = self
            .shell(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(not_here());
        };
        if let Some(line) = first_line {
            input.write_all(line).await?;
        }
        Ok(ConnectionStream {
            input: Box::new(input),
            output: Box::new(output),
            process: Box::new(LocalProcess(child)),
        })
    }

    async fn run(
        &self,
        command: &str,
        input: Option<std::fs::File>,
        timeout: Duration,
    ) -> workspace_sdk::Result<RunOutput> {
        let mut process = self.shell(command);
        process.stdin(input.map_or_else(Stdio::null, Stdio::from));
        let output = nessa_timer::clock::timeout(timeout, process.output())
            .await
            .map_err(|_| workspace_sdk::Error::Timeout("the command".into()))??;
        Ok(RunOutput {
            end: end_of(output.status),
            output: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    async fn files(self: Arc<Self>) -> workspace_sdk::Result<FileChannel> {
        Err(not_here())
    }

    fn forwarded_socket(&self) -> Option<&str> {
        None
    }
}

fn not_here() -> workspace_sdk::Error {
    workspace_sdk::Error::Unsupported("the stand-in cloud only runs commands".into())
}

/// Marks what a VM runs, whatever session it runs in, so that all of it can
/// be ended with the VM.
const TAG: &str = "NESSA_EVAL_WORLD";
/// The gateway's own program, which a VM's stand-in bundle runs.
const PROGRAM: &str = "NESSA_BOX_PROGRAM";
/// The Nessa Cloud the gateway uses; a VM's gateway uses the same one.
const CLOUD_APP: &str = "NESSA_CLOUD_APP";

/// Linux adds ` (deleted)` to it once a new build took its place.
fn own_program() -> Option<String> {
    let program = std::env::current_exe().ok()?.into_os_string();
    let program = program.into_string().ok()?;
    Some(program.trim_end_matches(" (deleted)").to_owned())
}

struct LocalConnection {
    root: PathBuf,
    home: PathBuf,
}

impl LocalConnection {
    fn shell(&self, command: &str) -> Command {
        let mut process = Command::new("sh");
        process
            .arg("-c")
            .arg(command)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &self.home)
            .env(TAG, &self.home)
            .envs(own_program().map(|program| (PROGRAM, program)))
            .envs(std::env::var_os(CLOUD_APP).map(|app| (CLOUD_APP, app)))
            .envs(read_env(&self.root.join("env")))
            .envs(read_env(&self.home.join("box.env")))
            .kill_on_drop(true);
        process
    }
}

struct LocalProcess(Child);

#[async_trait]
impl IConnectionProcess for LocalProcess {
    async fn wait(&mut self) -> workspace_sdk::Result<ProcessExit> {
        Ok(ProcessExit {
            end: end_of(self.0.wait().await?),
            stderr: String::new(),
        })
    }
}

fn end_of(status: ExitStatus) -> ProcessEnd {
    status.code().map_or(ProcessEnd::Lost, ProcessEnd::Exited)
}

fn failed(_: io::Error) -> MachineError {
    MachineError::Provider
}

impl LocalBoxHost {
    fn has(&self, trouble: &str) -> bool {
        self.root.join(trouble).exists()
    }

    /// What the file `trouble` says as a number; `usual` when it says none.
    fn number(&self, trouble: &str, usual: u64) -> Option<u64> {
        let text = std::fs::read_to_string(self.root.join(trouble)).ok()?;
        Some(text.trim().parse().unwrap_or(usual))
    }

    fn wait(&self, trouble: &str, usual: Duration) -> Option<Duration> {
        let usual = u64::try_from(usual.as_millis()).unwrap_or(u64::MAX);
        self.number(trouble, usual).map(Duration::from_millis)
    }

    /// Whether as many VMs run as the file `most` allows.
    fn full(&self) -> Result<bool, MachineError> {
        let Some(most) = self.number("most", u64::MAX) else {
            return Ok(false);
        };
        let running = self.every()?;
        let running = running
            .iter()
            .filter(|vm| !matches!(vm.state, MachineState::Stopped | MachineState::Removing));
        Ok(running.count() as u64 >= most)
    }

    async fn asked(&self) -> Result<(), MachineError> {
        if let Some(wait) = self.wait("slow", SLOW_ANSWER) {
            nessa_timer::clock::sleep(wait).await;
        }
        if self.has("away") {
            return Err(MachineError::Provider);
        }
        Ok(())
    }

    fn refusal(&self) -> Result<Option<Refused>, MachineError> {
        let Ok(word) = std::fs::read_to_string(self.root.join("refuse")) else {
            return Ok(None);
        };
        match word.trim() {
            "funds" => Err(MachineError::Funds),
            "unauthorized" => Err(MachineError::Unauthorized),
            "image" => Err(MachineError::Missing),
            _ => Ok(Some(Refused {
                cause: RefusalCause::Failed,
                detail: "failed",
            })),
        }
    }

    fn seen(&self, id: &str) -> Option<Seen> {
        let dir = self.vm_dir(id).ok()?;
        if !dir.is_dir() {
            return None;
        }
        let state = if dir.join(REMOVING).exists() {
            MachineState::Removing
        } else if dir.join(STOPPED).exists() {
            MachineState::Stopped
        } else if dir.join(STOPPING).exists() {
            MachineState::Stopping
        } else {
            MachineState::Running
        };
        let labels = read_env(&dir.join(LABELS));
        let labels = labels
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()));
        Some(Seen::labelled(id, state, labels))
    }

    fn every(&self) -> Result<Vec<Seen>, MachineError> {
        let entries = match std::fs::read_dir(self.root.join("vms")) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(failed(error)),
        };
        let mut found = Vec::new();
        for entry in entries {
            let entry = entry.map_err(failed)?;
            found.extend(entry.file_name().to_str().and_then(|id| self.seen(id)));
        }
        Ok(found)
    }

    fn make(&self, request: &MachineRequest, key: &MachineKey) -> io::Result<String> {
        let id = format!("vm-{key}");
        let dir = self.root.join("vms").join(&id);
        std::fs::create_dir_all(&dir)?;
        copy_tree(&self.root.join("home"), &dir)?;
        let (port, metrics) = free_ports()?;
        std::fs::write(
            dir.join("box.env"),
            format!("NESSA_PORT={port}\nNESSA_APP_TUNNEL_METRICS=127.0.0.1:{metrics}\n"),
        )?;
        let mut labels = format!("{KEY_LABEL}={key}\n");
        for (name, value) in request.labels().iter() {
            labels.push_str(&format!("{name}={value}\n"));
        }
        std::fs::write(dir.join(LABELS), labels)?;
        Ok(id)
    }

    fn proven() -> Result<Proven, MachineError> {
        Proven::new("local:1".into(), None)
    }

    async fn away_in(&self, id: &str) -> Result<(), MachineError> {
        let dir = self.vm_dir(id)?;
        Self::end_processes(&dir).await;
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(failed(error)),
        }
        self.log(&format!("remove {id}"));
        Ok(())
    }
}

#[async_trait]
impl IMachineCloud for LocalBoxHost {
    fn limits(&self) -> Limits {
        let mut limits = Limits::new(Backstop::HardLifetime, Idempotency::Native);
        limits.connections = true;
        limits
    }

    async fn prepare(&self, _request: &MachineRequest) -> Result<(), MachineError> {
        self.asked().await
    }

    async fn find(&self, key: &MachineKey) -> Result<Vec<Seen>, MachineError> {
        self.asked().await?;
        let mut found = self.every()?;
        found.retain(|seen| seen.key.as_ref() == Some(key));
        Ok(found)
    }

    async fn read(&self, id: &str) -> Result<Option<Seen>, MachineError> {
        self.asked().await?;
        Ok(self.seen(id))
    }

    async fn list(&self) -> Result<Vec<Seen>, MachineError> {
        self.asked().await?;
        self.every()
    }

    async fn submit(
        &self,
        request: &MachineRequest,
        key: &MachineKey,
    ) -> Result<Submitted<Made>, MachineError> {
        self.asked().await?;
        let refusal = self.refusal()?;
        let made = self.vm_dir(&format!("vm-{key}"))?.exists();
        if !made && self.full()? {
            return Err(MachineError::Funds);
        }
        let id = self.make(request, key).map_err(failed)?;
        if std::fs::remove_file(self.root.join("lose-next-create")).is_ok() {
            self.log(&format!("create {id} lost"));
            return Ok(Submitted::Unknown);
        }
        self.log(&format!("create {id}"));
        Ok(Submitted::Named(Made::new(
            key.clone(),
            id,
            Self::proven()?,
            refusal,
        )))
    }

    async fn adopt(
        &self,
        _request: &MachineRequest,
        key: &MachineKey,
        id: &str,
    ) -> Result<Made, MachineError> {
        self.asked().await?;
        let refusal = self.refusal()?;
        self.log(&format!("adopt {id}"));
        Ok(Made::new(key.clone(), id, Self::proven()?, refusal))
    }

    async fn ready(
        &self,
        _request: &MachineRequest,
        id: &str,
        _proven: &Proven,
    ) -> Result<(), MachineError> {
        self.asked().await?;
        if let Some(refused) = self.refusal()? {
            return Err(MachineError::AdmissionRejected(refused));
        }
        if let Some(wait) = self.wait("slow-starts", Duration::ZERO) {
            nessa_timer::clock::sleep(wait).await;
        }
        let dir = self.vm_dir(id)?;
        if dir.join(STOPPED).exists() && self.full()? {
            return Err(MachineError::Funds);
        }
        for _ in 0..END_WAIT_STEPS {
            if !dir.join(STOPPING).exists() {
                let _ = std::fs::remove_file(dir.join(STOPPED));
                self.log(&format!("start {id}"));
                return Ok(());
            }
            nessa_timer::clock::sleep(END_WAIT_STEP).await;
        }
        Err(MachineError::Timeout)
    }

    async fn stop(&self, id: &str, _reason: StopReason) -> Result<(), MachineError> {
        self.asked().await?;
        let dir = self.vm_dir(id)?;
        if let Some(wait) = self.wait("slow-stops", SLOW_STOP) {
            std::fs::write(dir.join(STOPPING), b"").map_err(failed)?;
            self.log(&format!("stop {id} asked"));
            let host = self.clone();
            let id = id.to_owned();
            nessa_telemetry::spawn(async move {
                nessa_timer::clock::sleep(wait).await;
                Self::end_processes(&dir).await;
                let _ = std::fs::write(dir.join(STOPPED), b"");
                let _ = std::fs::remove_file(dir.join(STOPPING));
                host.log(&format!("stop {id}"));
            });
            return Ok(());
        }
        Self::end_processes(&dir).await;
        std::fs::write(dir.join(STOPPED), b"").map_err(failed)?;
        self.log(&format!("stop {id}"));
        Ok(())
    }

    async fn delete(&self, id: &str) -> Result<(), MachineError> {
        self.asked().await?;
        let dir = self.vm_dir(id)?;
        if let Some(wait) = self.wait("slow-removals", SLOW_STOP) {
            if dir.is_dir() && !dir.join(REMOVING).exists() {
                std::fs::write(dir.join(REMOVING), b"").map_err(failed)?;
                self.log(&format!("remove {id} asked"));
                let host = self.clone();
                let id = id.to_owned();
                nessa_telemetry::spawn(async move {
                    nessa_timer::clock::sleep(wait).await;
                    if let Err(error) = host.away_in(&id).await {
                        tracing::warn!(%error, "the local box host did not remove a VM");
                    }
                });
            }
            return Ok(());
        }
        self.away_in(id).await
    }

    async fn connect(
        &self,
        id: &str,
        _forward: Option<SocketForward>,
    ) -> Result<Arc<dyn IConnection>, MachineError> {
        self.asked().await?;
        let home = self.vm_dir(id)?;
        if home.join(STOPPED).exists() {
            return Err(MachineError::NotRunning);
        }
        self.log(&format!("connect {id}"));
        Ok(Arc::new(LocalConnection {
            root: self.root.clone(),
            home,
        }))
    }
}

pub struct LocalBoxCloud {
    host: LocalBoxHost,
    retired: Arc<dyn IRetiredKeys>,
}

impl LocalBoxCloud {
    pub fn new(host: LocalBoxHost, retired: Arc<dyn IRetiredKeys>) -> Self {
        Self { host, retired }
    }
}

#[async_trait]
impl BoxCloud for LocalBoxCloud {
    async fn validate(&self, _connection: &CloudConnection) -> Result<(), Failure> {
        Ok(())
    }

    fn machines(
        &self,
        _connection: &CloudConnection,
        _made_from: &MadeFrom,
    ) -> Result<Arc<dyn IMachines>, MachineError> {
        let machines = CloudMachines::builder(self.host.clone(), self.retired.clone()).build()?;
        Ok(Arc::new(machines))
    }

    fn new_box(&self, connection: &CloudConnection) -> MadeFrom {
        connection.new_box(None)
    }

    /// Each VM's gateway listens on a port of its own on this machine,
    /// fixed when the VM is made, in place of the image's gateway port:
    /// that port is the address this cloud serves the image's gateway port
    /// at. Any other port is refused, as it would be on a real VM where
    /// nothing listens there.
    async fn publish(
        &self,
        _connection: &CloudConnection,
        id: &str,
        port: u16,
    ) -> Result<Option<PublicOrigin>, MachineError> {
        if !self.host.has("publishes") {
            return Ok(None);
        }
        if Some(port) != super::box_setup::box_gateway_port() {
            self.host.log(&format!("publish {id} {port} refused"));
            return Err(MachineError::InvalidInput);
        }
        let env = read_env(&self.host.vm_dir(id)?.join("box.env"));
        let own = env
            .get("NESSA_PORT")
            .and_then(|port| port.parse::<u16>().ok())
            .ok_or(MachineError::Provider)?;
        self.host.log(&format!("publish {id}"));
        PublicOrigin::loopback(own)
            .map(Some)
            .map_err(|_| MachineError::Provider)
    }
}

/// The stand-in cloud's connection where no stand-in for Boat's sign-in runs
/// (`NESSA_BOAT_APP`): always there, never saved or cleared,
/// and its token reaches nothing but [`LocalBoxHost`].
pub struct LocalBoxSettings;

#[async_trait]
impl Settings for LocalBoxSettings {
    async fn read(&self) -> Result<CloudConnection, Failure> {
        BoatConnection::new(
            "local-box-host-token".into(),
            "nessa".into(),
            "local-box".into(),
        )
        .map(CloudConnection::Boat)
    }
    fn generation(&self) -> Result<u64, Failure> {
        Ok(0)
    }
    async fn save(&self, _generation: u64, _connection: CloudConnection) -> Result<(), Failure> {
        Err(Failure::InvalidInput)
    }
    async fn clear(&self) -> Result<(), Failure> {
        Err(Failure::InvalidInput)
    }
}

impl super::box_release::BoxReleases for LocalBoxHost {
    fn release(&self) -> BoxFuture<'_, Result<super::BoxRelease, CloudBoxError>> {
        Box::pin(async move {
            std::fs::read(self.root.join("release.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .ok_or_else(|| {
                    CloudBoxError::SetupFailed("the stand-in cloud names no release".into())
                })
        })
    }
}
