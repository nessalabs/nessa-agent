// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::caller_wake::contain_caller_wake;
use nessa_agent_ports::agent_execution::providers::{CloseOutcome, HarnessControl, HarnessProcess};
use nessa_timer::clock::timeout;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt, io,
    path::Path,
    path::PathBuf,
    pin::Pin,
    process::Stdio,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
#[cfg(all(test, unix))]
use std::{collections::VecDeque, sync::Mutex};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    process::{Child, ChildStdin, ChildStdout, Command},
    task::JoinHandle,
};

#[cfg(all(test, unix))]
use tokio::sync::oneshot;

use super::start_stderr::StartStderr;
use nessa_agent_ports::clock::{within, Clock, ClockInstant};
#[cfg(unix)]
use nessa_processes::Hold;
use nessa_processes::NotStarted;
#[cfg(windows)]
use nessa_processes::{
    groups,
    jobs::{self, HELD},
};
use nessa_types::agents::launch::{OpeningLease, OpeningRefusal};

/// For explicitly restricted, non-detaching subprocess profiles only.
/// A process group is deliberately not offered as arbitrary command containment.
pub(crate) struct ProcessScope {
    process: Process,
    pub stdin: Option<ProcessInput>,
    pub stdout: Option<ProcessOutput>,
    preview_lifetime: Option<tokio::sync::watch::Sender<u32>>,
    forced: bool,
    outcome: Option<CloseOutcome>,
    retained_directory: Option<RetainedDirectory>,
    stderr: Option<StartStderr>,
    #[cfg(all(test, unix))]
    fail_next_cleanup: bool,
    #[cfg(all(test, unix))]
    cleanup_confirmation: Option<oneshot::Sender<CloseOutcome>>,
}

/// Where the scope's harness runs: a child of this process, in a process
/// group of its own, or on a host that supervises it ([`HarnessProcess`]).
/// Both variants are boxed: a `Child` is several hundred bytes on Windows.
enum Process {
    Local(Box<LocalProcess>),
    Remote(Box<dyn HarnessControl>),
}

/// A harness run as this process's child, in a process group of its own.
struct LocalProcess {
    child: Child,
    group: u32,
    #[cfg(windows)]
    started: u64,
    /// The admission this process runs under, dropped with it.
    _lease: Option<Box<dyn OpeningLease>>,
}

#[cfg(unix)]
type GroupKey = u32;
#[cfg(windows)]
type GroupKey = (u32, u64);

impl LocalProcess {
    fn key(&self) -> GroupKey {
        #[cfg(unix)]
        return self.group;
        #[cfg(windows)]
        return (self.group, self.started);
    }
}

/// The harness's standard input: this process's pipe to its child, or the
/// stream a host carries to its own.
pub(crate) enum ProcessInput {
    Local(ChildStdin),
    Remote(Box<dyn AsyncWrite + Send + Unpin>),
}

/// The harness's standard output: this process's pipe from its child, or the
/// stream a host carries from its own.
pub(crate) enum ProcessOutput {
    Local(ChildStdout),
    Remote(Box<dyn AsyncRead + Send + Unpin>),
}

impl AsyncWrite for ProcessInput {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Local(pipe) => Pin::new(pipe).poll_write(cx, bytes),
            Self::Remote(stream) => Pin::new(stream).poll_write(cx, bytes),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Local(pipe) => Pin::new(pipe).poll_flush(cx),
            Self::Remote(stream) => Pin::new(stream).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Local(pipe) => Pin::new(pipe).poll_shutdown(cx),
            Self::Remote(stream) => Pin::new(stream).poll_shutdown(cx),
        }
    }
}

impl AsyncRead for ProcessOutput {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Local(pipe) => Pin::new(pipe).poll_read(cx, buffer),
            Self::Remote(stream) => Pin::new(stream).poll_read(cx, buffer),
        }
    }
}

#[cfg(all(test, unix))]
impl ProcessInput {
    /// The child's pipe, for tests that drive a local harness's descriptor.
    pub(crate) fn local(&self) -> &ChildStdin {
        match self {
            Self::Local(pipe) => pipe,
            Self::Remote(_) => panic!("a local harness's input"),
        }
    }
}

#[cfg(all(test, unix))]
impl ProcessOutput {
    /// The child's pipe, for tests that read a local harness directly.
    pub(crate) fn into_local(self) -> ChildStdout {
        match self {
            Self::Local(pipe) => pipe,
            Self::Remote(_) => panic!("a local harness's output"),
        }
    }
}

pub(crate) struct ProcessStartFailure {
    cause: AgentError,
    recovery: Option<RetainedDirectory>,
}

pub(crate) struct RetainedDirectory {
    state: DirectoryRelease,
    releaser: Arc<dyn DirectoryReleaser>,
    #[cfg(all(test, unix))]
    cleanup_confirmation: Option<oneshot::Sender<()>>,
}

enum DirectoryRelease {
    Retained(PathBuf),
    Releasing {
        path: PathBuf,
        task: JoinHandle<io::Result<()>>,
    },
}

trait DirectoryReleaser: Send + Sync {
    fn start(&self, path: PathBuf) -> JoinHandle<io::Result<()>>;
}

#[cfg(all(test, unix))]
pub(crate) struct DirectoryCleanupStep {
    started: oneshot::Sender<PathBuf>,
    release: oneshot::Receiver<io::Result<()>>,
}

#[cfg(all(test, unix))]
impl DirectoryCleanupStep {
    pub(crate) fn new(
        started: oneshot::Sender<PathBuf>,
        release: oneshot::Receiver<io::Result<()>>,
    ) -> Self {
        Self { started, release }
    }
}

#[cfg(all(test, unix))]
struct ScriptedDirectoryReleaser(Mutex<VecDeque<DirectoryCleanupStep>>);

#[cfg(all(test, unix))]
impl DirectoryReleaser for ScriptedDirectoryReleaser {
    fn start(&self, path: PathBuf) -> JoinHandle<io::Result<()>> {
        let step = self
            .0
            .lock()
            .expect("scripted directory cleanup lock")
            .pop_front()
            .expect("one scripted step per cleanup attempt");
        tokio::spawn(async move {
            let _ = step.started.send(path.clone());
            step.release.await.map_err(|_| {
                io::Error::new(io::ErrorKind::Interrupted, "cleanup release was dropped")
            })??;
            tokio::task::spawn_blocking(move || std::fs::remove_dir_all(path))
                .await
                .map_err(io::Error::other)?
        })
    }
}

struct FilesystemDirectoryReleaser;

impl DirectoryReleaser for FilesystemDirectoryReleaser {
    fn start(&self, path: PathBuf) -> JoinHandle<io::Result<()>> {
        tokio::task::spawn_blocking(move || std::fs::remove_dir_all(path))
    }
}

impl ProcessStartFailure {
    fn with_recovery(cause: AgentError, recovery: RetainedDirectory) -> Self {
        Self {
            cause,
            recovery: Some(recovery),
        }
    }

    pub(crate) fn into_parts(self) -> (AgentError, Option<RetainedDirectory>) {
        (self.cause, self.recovery)
    }

    #[cfg(all(test, unix))]
    pub(crate) fn observe_confirmed_cleanup(&mut self, confirmation: oneshot::Sender<()>) {
        if let Some(directory) = self.recovery.as_mut() {
            directory.observe_confirmed_cleanup(confirmation);
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn script_directory_cleanup(&mut self, steps: Vec<DirectoryCleanupStep>) {
        let directory = self
            .recovery
            .as_mut()
            .expect("scripted cleanup requires a retained directory");
        directory.releaser = Arc::new(ScriptedDirectoryReleaser(Mutex::new(steps.into())));
    }
}

impl fmt::Debug for ProcessStartFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProcessStartFailure")
            .field("cause", &self.cause)
            .field("cleanup_pending", &self.recovery.is_some())
            .finish()
    }
}

impl From<AgentError> for ProcessStartFailure {
    fn from(cause: AgentError) -> Self {
        Self {
            cause,
            recovery: None,
        }
    }
}

impl RetainedDirectory {
    fn with_releaser(path: PathBuf, releaser: Arc<dyn DirectoryReleaser>) -> Self {
        Self {
            state: DirectoryRelease::Retained(path),
            releaser,
            #[cfg(all(test, unix))]
            cleanup_confirmation: None,
        }
    }

    pub(crate) fn path(&self) -> &Path {
        match &self.state {
            DirectoryRelease::Retained(path) | DirectoryRelease::Releasing { path, .. } => path,
        }
    }

    pub(crate) async fn release(&mut self, budget: Duration) -> Result<(), AgentError> {
        if let DirectoryRelease::Retained(path) = &self.state {
            let path = path.clone();
            let task = self.releaser.start(path.clone());
            self.state = DirectoryRelease::Releasing { path, task };
        }
        let result = {
            let DirectoryRelease::Releasing { task, .. } = &mut self.state else {
                unreachable!("retained directory is either waiting or releasing")
            };
            timeout(budget, task).await
        };
        match result {
            Ok(Ok(Ok(()))) => {
                #[cfg(all(test, unix))]
                if let Some(confirmation) = self.cleanup_confirmation.take() {
                    let _ = confirmation.send(());
                }
                Ok(())
            }
            Ok(Ok(Err(error))) if error.kind() == io::ErrorKind::NotFound => {
                #[cfg(all(test, unix))]
                if let Some(confirmation) = self.cleanup_confirmation.take() {
                    let _ = confirmation.send(());
                }
                Ok(())
            }
            Ok(Ok(Err(_))) | Ok(Err(_)) => {
                self.state = DirectoryRelease::Retained(self.path().to_path_buf());
                Err(AgentError::CleanupUncertain)
            }
            Err(_) => Err(AgentError::CleanupUncertain),
        }
    }

    #[cfg(all(test, unix))]
    fn observe_confirmed_cleanup(&mut self, confirmation: oneshot::Sender<()>) {
        self.cleanup_confirmation = Some(confirmation);
    }
}

impl ProcessScope {
    pub fn spawn(command: Command) -> Result<Self, AgentError> {
        Self::spawn_leased(command, None)
    }

    /// Start `command` under `lease`: the child is held before it runs
    /// anything until the lease has recorded its process group, so no
    /// process runs that its lease does not name. A child whose gateway dies
    /// while it is held never runs
    /// (`docs/state/services/gateway/agent-accounts.md`).
    ///
    /// # Errors
    /// [`AgentError::Transport`] when the process could not be started, and
    /// [`AgentError::Configuration`] when the lease refused it; nothing runs
    /// then.
    pub fn spawn_admitted(
        command: Command,
        lease: Box<dyn OpeningLease>,
    ) -> Result<Self, AgentError> {
        Self::spawn_leased(command, Some(lease))
    }

    fn spawn_leased(
        mut command: Command,
        lease: Option<Box<dyn OpeningLease>>,
    ) -> Result<Self, AgentError> {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let environment: Vec<(String, String)> = command
            .as_std()
            .get_envs()
            .filter_map(|(name, value)| {
                Some((name.to_str()?.to_owned(), value?.to_str()?.to_owned()))
            })
            .collect();
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        let mut lease = lease;
        #[cfg(windows)]
        let (mut child, started) = spawn_held(command, &mut lease)?;
        #[cfg(unix)]
        let (mut child, lease) = match lease {
            None => (
                command
                    .spawn()
                    .map_err(|error| AgentError::Transport(error.to_string()))?,
                None,
            ),
            Some(lease) => {
                let (child, lease) = spawn_held(command, lease)?;
                (child, Some(lease))
            }
        };
        // Tokio only clears this ID after the Child is polled to completion.
        // This freshly spawned child has not been polled or exposed to another task.
        let group = child.id().expect("newly spawned, unpolled child has an ID");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().expect("piped stdout");
        let stderr = child
            .stderr
            .take()
            .map(|stderr| StartStderr::read(stderr, environment));
        Ok(Self {
            process: Process::Local(Box::new(LocalProcess {
                child,
                group,
                #[cfg(windows)]
                started,
                _lease: lease,
            })),
            stdin: stdin.map(ProcessInput::Local),
            stdout: Some(ProcessOutput::Local(stdout)),
            preview_lifetime: None,
            forced: false,
            outcome: None,
            retained_directory: None,
            stderr,
            #[cfg(all(test, unix))]
            fail_next_cleanup: false,
            #[cfg(all(test, unix))]
            cleanup_confirmation: None,
        })
    }

    /// The scope of a harness a host started: its streams are the host's,
    /// and releasing it is the host's confirmation ([`HarnessControl`]).
    pub(crate) fn remote(process: HarnessProcess) -> Self {
        Self {
            process: Process::Remote(process.control),
            stdin: Some(ProcessInput::Remote(process.input)),
            stdout: Some(ProcessOutput::Remote(process.output)),
            preview_lifetime: None,
            forced: false,
            outcome: None,
            retained_directory: None,
            stderr: None,
            #[cfg(all(test, unix))]
            fail_next_cleanup: false,
            #[cfg(all(test, unix))]
            cleanup_confirmation: None,
        }
    }

    /// A failed spawn with retained private storage still returns a cleanup
    /// owner to the host. Its output fails immediately; no child exists.
    pub(crate) fn failed_private_start(failure: ProcessStartFailure) -> Result<Self, AgentError> {
        let (cause, recovery) = failure.into_parts();
        let Some(directory) = recovery else {
            return Err(cause);
        };
        let process = HarnessProcess {
            input: Box::new(tokio::io::sink()),
            output: Box::new(FailedStartOutput(cause)),
            control: Box::new(NoStartedChild),
        };
        let mut scope = Self::remote(process);
        scope.retained_directory = Some(directory);
        Ok(scope)
    }
    /// This receiver closes before cleanup begins. A replacement process
    /// gets its own channel even when the OS reuses a process group ID.
    pub(crate) fn preview_group(&mut self) -> Option<tokio::sync::watch::Receiver<u32>> {
        let Process::Local(local) = &self.process else {
            return None;
        };
        Some(
            self.preview_lifetime
                .get_or_insert_with(|| tokio::sync::watch::Sender::new(local.group))
                .subscribe(),
        )
    }

    pub(crate) fn stop_keeping_stderr(&self) {
        if let Some(stderr) = &self.stderr {
            stderr.stop_keeping();
        }
    }

    pub(crate) async fn failed_start_output(
        &mut self,
        clock: &dyn Clock,
        deadline: ClockInstant,
    ) -> Option<(String, Option<std::process::ExitStatus>)> {
        let tail = self.stderr.as_mut()?.tail_by(clock, deadline).await;
        let status = match &mut self.process {
            Process::Local(local) => match within(clock, deadline, local.child.wait()).await {
                Some(status) => status.ok(),
                None => local.child.try_wait().ok().flatten(),
            },
            Process::Remote(_) => None,
        };
        Some((tail, status))
    }

    /// The local child's process group, for tests that probe it directly.
    #[cfg(all(test, unix))]
    pub(crate) fn group(&self) -> u32 {
        match &self.process {
            Process::Local(local) => local.group,
            Process::Remote(_) => panic!("a local harness's group"),
        }
    }

    /// Spawn a process with a fresh private directory retained until confirmed cleanup.
    ///
    /// The builder receives the directory only while constructing the command;
    /// callers cannot attach an arbitrary path to this process's cleanup authority.
    /// A builder that refuses spawns nothing: its refusal comes back with the
    /// directory, for the failure's recovery to release.
    pub(crate) fn spawn_with_private_directory(
        build: impl FnOnce(&Path) -> Result<Command, AgentError>,
    ) -> Result<(Self, PathBuf), ProcessStartFailure> {
        Self::spawn_with_private_directory_using(build, None, Arc::new(FilesystemDirectoryReleaser))
    }

    /// [`Self::spawn_with_private_directory`] under `lease`, as
    /// [`Self::spawn_admitted`] holds its child.
    pub(crate) fn spawn_admitted_with_private_directory(
        build: impl FnOnce(&Path) -> Result<Command, AgentError>,
        lease: Box<dyn OpeningLease>,
    ) -> Result<(Self, PathBuf), ProcessStartFailure> {
        Self::spawn_with_private_directory_using(
            build,
            Some(lease),
            Arc::new(FilesystemDirectoryReleaser),
        )
    }

    fn spawn_with_private_directory_using(
        build: impl FnOnce(&Path) -> Result<Command, AgentError>,
        lease: Option<Box<dyn OpeningLease>>,
        releaser: Arc<dyn DirectoryReleaser>,
    ) -> Result<(Self, PathBuf), ProcessStartFailure> {
        let directory = tempfile::Builder::new()
            .prefix("nessa-agent-")
            .tempdir()
            .map_err(|error| AgentError::Transport(error.to_string()))?;
        let path = directory.path().to_path_buf();
        let retained = RetainedDirectory::with_releaser(directory.keep(), releaser);
        let command = match build(&path) {
            Ok(command) => command,
            Err(cause) => return Err(ProcessStartFailure::with_recovery(cause, retained)),
        };
        match Self::spawn_leased(command, lease) {
            Ok(mut scope) => {
                scope.retained_directory = Some(retained);
                Ok((scope, path))
            }
            Err(cause) => Err(ProcessStartFailure::with_recovery(cause, retained)),
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn fail_next_cleanup(&mut self) {
        self.fail_next_cleanup = true;
    }

    #[cfg(all(test, unix))]
    pub(crate) fn observe_confirmed_cleanup(
        &mut self,
        confirmation: oneshot::Sender<CloseOutcome>,
    ) {
        self.cleanup_confirmation = Some(confirmation);
    }

    pub async fn cleanup(
        &mut self,
        grace: Duration,
        kill_timeout: Duration,
    ) -> Result<CloseOutcome, AgentError> {
        contain_caller_wake("process cleanup", self.cleanup_owned(grace, kill_timeout)).await
    }

    async fn cleanup_owned(
        &mut self,
        grace: Duration,
        kill_timeout: Duration,
    ) -> Result<CloseOutcome, AgentError> {
        self.preview_lifetime.take();
        if let Some(outcome) = self.outcome {
            self.release_retained_directory(kill_timeout).await?;
            return Ok(outcome);
        }
        #[cfg(all(test, unix))]
        if std::mem::take(&mut self.fail_next_cleanup) {
            return Err(AgentError::CleanupUncertain);
        }
        self.stdin.take(); // EOF asks the adapter to tear down every owned query.
        let outcome = match &mut self.process {
            // The host stops its own process tree and says what that took.
            Process::Remote(control) => control.cleanup(grace, kill_timeout).await?,
            Process::Local(_) => self.cleanup_local(grace, kill_timeout).await?,
        };
        self.outcome = Some(outcome);
        #[cfg(all(test, unix))]
        if let Some(confirmation) = self.cleanup_confirmation.take() {
            let _ = confirmation.send(outcome);
        }
        self.release_retained_directory(kill_timeout).await?;
        Ok(outcome)
    }

    async fn cleanup_local(
        &mut self,
        grace: Duration,
        kill_timeout: Duration,
    ) -> Result<CloseOutcome, AgentError> {
        let Process::Local(local) = &self.process else {
            unreachable!("only a local scope is waited on here")
        };
        let group = local.key();
        let mut gone = self.wait_scope(grace).await;
        if !gone {
            // Forced only if a signal reached the group; a group that already
            // left on EOF exited by itself.
            if signal_group(group, false)? == SignalDelivery::Delivered {
                self.forced = true;
            }
            gone = self.wait_scope(kill_timeout).await;
        }
        if !gone {
            if signal_group(group, true)? == SignalDelivery::Delivered {
                self.forced = true;
            }
            gone = self.wait_scope(kill_timeout).await;
        }
        let Process::Local(local) = &mut self.process else {
            unreachable!("only a local scope is waited on here")
        };
        let LocalProcess { child, .. } = &mut **local;
        if !gone {
            return Err(AgentError::CleanupUncertain);
        }
        // Reap the direct child, even if the process group disappeared first.
        timeout(kill_timeout, child.wait())
            .await
            .map_err(|_| AgentError::CleanupUncertain)?
            .map_err(|_| AgentError::CleanupUncertain)?;
        Ok(CloseOutcome {
            forced: self.forced,
        })
    }

    async fn release_retained_directory(&mut self, budget: Duration) -> Result<(), AgentError> {
        let Some(directory) = self.retained_directory.as_mut() else {
            return Ok(());
        };
        directory.release(budget).await?;
        self.retained_directory = None;
        Ok(())
    }

    async fn wait_scope(&mut self, budget: Duration) -> bool {
        let Process::Local(local) = &mut self.process else {
            return false;
        };
        let group = local.key();
        let child = &mut local.child;
        let end = nessa_timer::clock::now() + budget;
        loop {
            // try_wait reaps the parent; unreaped descendants still count as live.
            // An interrupted wait is not a liveness fact: keep the same budget.
            let watched = match child.try_wait() {
                Ok(_) => watch_scope(Ok(()), group_exists(group)),
                Err(error) => watch_scope(Err(error), Ok(true)),
            };
            match watched {
                ScopeWatch::Gone => return true,
                ScopeWatch::Lost => return false,
                ScopeWatch::Pending => {}
            }
            if nessa_timer::clock::now() >= end {
                return false;
            }
            nessa_timer::clock::sleep(Duration::from_millis(20)).await;
        }
    }
}
#[cfg(unix)]
fn spawn_held(
    mut command: Command,
    mut lease: Box<dyn OpeningLease>,
) -> Result<(Child, Box<dyn OpeningLease>), AgentError> {
    let hold = Hold::new().map_err(transport)?;
    // SAFETY: the hook calls only async-signal-safe getpid, close, poll, read and write.
    unsafe {
        command.pre_exec(hold.hook());
    }
    let runtime = tokio::runtime::Handle::try_current().ok();
    let child = hold
        .spawn(
            move || {
                let _entered = runtime.as_ref().map(tokio::runtime::Handle::enter);
                command.spawn()
            },
            |group| lease.spawned(group),
        )
        .map_err(not_started)?;
    Ok((child, lease))
}

/// Start a plain `command` held, as a binding's own child is: in a process group of its own, which `lease` records
/// before the child runs, so a process that forks and exits at once is still
/// named to the lease by a start time that can be read.
///
/// # Errors
/// `Configuration` when the lease refuses the group, `Transport` when the
/// child cannot start or never reports itself.
#[cfg(unix)]
pub fn spawn_held_std(
    mut command: std::process::Command,
    lease: &mut dyn OpeningLease,
) -> Result<std::process::Child, AgentError> {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    let hold = Hold::new().map_err(transport)?;
    // SAFETY: the hook calls only async-signal-safe getpid, close, poll, read and write.
    unsafe {
        command.pre_exec(hold.hook());
    }
    hold.spawn(move || command.spawn(), |group| lease.spawned(group))
        .map_err(not_started)
}

fn transport(error: io::Error) -> AgentError {
    AgentError::Transport(error.to_string())
}

fn not_started(why: NotStarted<OpeningRefusal>) -> AgentError {
    match why {
        NotStarted::Refused(refusal) => {
            AgentError::Configuration(format!("opening refused: {}", refusal.code))
        }
        NotStarted::Failed(error) => transport(error),
    }
}

#[cfg(windows)]
fn spawn_held(
    mut command: Command,
    lease: &mut Option<Box<dyn OpeningLease>>,
) -> Result<(Child, u64), AgentError> {
    use std::os::windows::io::BorrowedHandle;
    let child = command.creation_flags(HELD).spawn().map_err(transport)?;
    let process = child.raw_handle().expect("newly spawned, unpolled child");
    // SAFETY: the child owns this handle and is neither polled nor dropped here.
    let process = unsafe { BorrowedHandle::borrow_raw(process) };
    let started = jobs::let_run_recorded(process, |group| match lease {
        Some(lease) => lease.spawned(group),
        None => Ok(()),
    })
    .map_err(not_started)?;
    Ok((child, started))
}

/// [`spawn_held_std`] on Windows: the child starts suspended, in a job object
/// that everything it starts stays in, and runs once `lease` has recorded it.
///
/// # Errors
/// `Configuration` when the lease refuses the child, `Transport` when it
/// cannot start, be contained, or be let run.
#[cfg(windows)]
pub fn spawn_held_std(
    mut command: std::process::Command,
    lease: &mut dyn OpeningLease,
) -> Result<std::process::Child, AgentError> {
    use std::os::windows::{io::AsHandle, process::CommandExt};
    let mut child = command.creation_flags(HELD).spawn().map_err(transport)?;
    let ran = jobs::let_run_recorded(child.as_handle(), |group| lease.spawned(group));
    if let Err(why) = ran {
        let _ended = child.kill();
        let _reaped = child.wait();
        return Err(not_started(why));
    }
    Ok(child)
}

impl Drop for ProcessScope {
    fn drop(&mut self) {
        // A remote scope's control asks its host for a forced stop when it is
        // dropped unconfirmed (`HarnessControl`).
        if let Process::Local(local) = &self.process {
            if self.outcome.is_none() {
                let _ = signal_group(local.key(), true);
            }
        }
    }
}
/// Whether a group signal reached the group. Neither answer says the scope is
/// gone; `wait_scope` alone decides that, and only on `ESRCH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignalDelivery {
    Delivered,
    NotDelivered,
}
/// One `kill` of a process group. Rows are the cleanup probe table in
/// `docs/state/services/sdk/runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md`.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupSignal {
    /// `kill` returned 0. A real signal was delivered; a probe saw a member.
    Reached,
    /// `ESRCH`: no such group.
    Empty,
    /// `EPERM`: no verdict. On macOS this is also an exiting or unreaped leader.
    Refused,
    /// `EINTR`: the call was interrupted. Not a verdict.
    Interrupted,
}
/// What one wait-and-probe step established. The budget, not one interrupt,
/// is what ends a wait that has not yet seen `ESRCH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScopeWatch {
    Gone,
    Pending,
    Lost,
}
#[cfg(unix)]
fn classify_kill(result: i32, errno: Option<i32>) -> Result<GroupSignal, AgentError> {
    if result == 0 {
        return Ok(GroupSignal::Reached);
    }
    match errno {
        Some(libc::EINTR) => Ok(GroupSignal::Interrupted),
        Some(libc::ESRCH) => Ok(GroupSignal::Empty),
        Some(libc::EPERM) => Ok(GroupSignal::Refused),
        _ => Err(AgentError::CleanupUncertain),
    }
}
#[cfg(unix)]
fn signal_verdict(signal: GroupSignal) -> SignalDelivery {
    match signal {
        GroupSignal::Reached => SignalDelivery::Delivered,
        GroupSignal::Empty | GroupSignal::Refused | GroupSignal::Interrupted => {
            SignalDelivery::NotDelivered
        }
    }
}
/// An interrupted reap is pending. Any other wait error cannot be told from a
/// live leader, so the phase stops. A probe error, including `EPERM`, is pending
/// until `ESRCH` or the budget. The group probe is ignored when the wait itself
/// returned an error.
fn watch_scope(waited: Result<(), io::Error>, group_gone: Result<bool, AgentError>) -> ScopeWatch {
    match waited {
        Err(error) if error.kind() == io::ErrorKind::Interrupted => ScopeWatch::Pending,
        Err(_) => ScopeWatch::Lost,
        Ok(()) => match group_gone {
            Ok(false) => ScopeWatch::Gone,
            Ok(true) | Err(_) => ScopeWatch::Pending,
        },
    }
}
/// Repeated `EINTR` from `kill(2)`. macOS documents that a caught signal
/// interrupts `kill`. Past this bound the call is still not a verdict.
#[cfg(unix)]
const SIGNAL_INTERRUPT_RETRIES: u32 = 16;
/// Asks `kill` again only for `EINTR`. `kill` is the process-group signal:
/// the process passes [`libc_group_kill`], and a test passes a substitute
/// that returns the scripted verdicts.
#[cfg(unix)]
fn kill_group(
    group: u32,
    signal: i32,
    kill: impl Fn(u32, i32) -> Result<GroupSignal, AgentError>,
) -> Result<GroupSignal, AgentError> {
    for _ in 0..SIGNAL_INTERRUPT_RETRIES {
        match kill(group, signal)? {
            GroupSignal::Interrupted => continue,
            verdict => return Ok(verdict),
        }
    }
    Ok(GroupSignal::Interrupted)
}
/// The real process-group `kill`. The group id is the one assigned when this
/// child was spawned with `process_group(0)`.
#[cfg(unix)]
fn libc_group_kill(group: u32, signal: i32) -> Result<GroupSignal, AgentError> {
    let result = unsafe { libc::kill(-(group as i32), signal) };
    let errno = if result == 0 {
        None
    } else {
        io::Error::last_os_error().raw_os_error()
    };
    classify_kill(result, errno)
}
#[cfg(unix)]
fn signal_group(group: u32, force: bool) -> Result<SignalDelivery, AgentError> {
    let signal = if force { libc::SIGKILL } else { libc::SIGTERM };
    let killed = kill_group(group, signal, libc_group_kill)?;
    if matches!(killed, GroupSignal::Refused | GroupSignal::Interrupted) {
        tracing::debug!(
            group,
            force,
            ?killed,
            "process group signal was not a verdict; wait_scope decides"
        );
    }
    Ok(signal_verdict(killed))
}
#[cfg(unix)]
fn group_exists(group: u32) -> Result<bool, AgentError> {
    match kill_group(group, 0, libc_group_kill)? {
        GroupSignal::Reached => Ok(true),
        GroupSignal::Empty => Ok(false),
        // Refused or still interrupted: not `ESRCH`. `wait_scope` keeps polling
        // until the budget. A real refusal never becomes `ESRCH`.
        GroupSignal::Refused | GroupSignal::Interrupted => Err(AgentError::CleanupUncertain),
    }
}
#[cfg(windows)]
fn signal_group((group, started): GroupKey, _: bool) -> Result<SignalDelivery, AgentError> {
    if !groups::still_runs(group, started) {
        return Ok(SignalDelivery::NotDelivered);
    }
    if groups::end(group, started) {
        Ok(SignalDelivery::Delivered)
    } else {
        Err(AgentError::CleanupUncertain)
    }
}
#[cfg(windows)]
fn group_exists((group, started): GroupKey) -> Result<bool, AgentError> {
    Ok(groups::still_runs(group, started))
}

#[cfg(all(test, unix))]
#[path = "../tests/acp/process.rs"]
mod tests;

#[cfg(all(test, windows))]
#[path = "../tests/acp/process_windows.rs"]
mod tests;

struct FailedStartOutput(AgentError);
impl AsyncRead for FailedStartOutput {
    fn poll_read(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        _buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Ready(Err(io::Error::other(self.0.to_string())))
    }
}
struct NoStartedChild;
impl HarnessControl for NoStartedChild {
    fn cleanup(
        &mut self,
        _grace: Duration,
        _kill_timeout: Duration,
    ) -> nessa_agent_ports::agent_execution::providers::HarnessCleanupFuture<'_> {
        Box::pin(async { Ok(CloseOutcome { forced: false }) })
    }
}

pub(crate) fn probe_process(
    program: &Path,
    args: &[String],
    environment: &BTreeMap<OsString, OsString>,
    directory: &Path,
    lease: Box<dyn OpeningLease>,
) -> Result<ProcessScope, AgentError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .envs(environment)
        .current_dir(directory);
    ProcessScope::spawn_admitted(command, lease)
}
