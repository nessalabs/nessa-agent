// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::caller_wake::contain_caller_wake;
use crate::application::agent_execution::providers::{
    CloseOutcome, HarnessControl, HarnessProcess,
};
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

use super::clock::{within, Clock, ClockInstant};
use super::start_stderr::StartStderr;
use nessa_types::agents::launch::OpeningLease;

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
    /// The admission this process runs under, dropped with it.
    _lease: Option<Box<dyn OpeningLease>>,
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
    /// process runs that its lease does not name. If the gateway dies while
    /// the child is held, the child sees its hold close and exits unrun
    /// ([`spawn_held`]).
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
        let (mut child, lease) = match lease {
            None => (
                command
                    .spawn()
                    .map_err(|error| AgentError::Transport(error.to_string()))?,
                None,
            ),
            #[cfg(unix)]
            Some(lease) => {
                let (child, lease) = spawn_held(command, lease)?;
                (child, Some(lease))
            }
            #[cfg(not(unix))]
            Some(lease) => (
                command
                    .spawn()
                    .map_err(|error| AgentError::Transport(error.to_string()))?,
                Some(lease),
            ),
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
        let group = local.group;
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
        let LocalProcess { child, group, .. } = &mut **local;
        let group = *group;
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
/// Start `command` held: after fork and before exec the child tells the
/// parent its pid on one pipe and waits on another. The parent has the lease
/// record that pid as the process group, then lets the child run. The spawn
/// itself waits for the child's exec, so it runs on a thread of its own while
/// this one records and releases. If the parent dies, or the lease refuses,
/// the release pipe closes unwritten and the child fails its start unrun.
/// Held spawns run one at a time, from fork until the child has exec'd or
/// failed: a held child never execs while another holds, so it never keeps
/// that other's release pipe open.
#[cfg(unix)]
static HELD_SPAWNS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The longest a child waits to be let run. A child that inherited no release
/// in this time (its gateway died, or an unrelated fork kept the pipe open)
/// fails its start unrun.
#[cfg(unix)]
const HOLD_LIMIT_MS: libc::c_int = 30_000;

#[cfg(unix)]
fn spawn_held(
    mut command: Command,
    mut lease: Box<dyn OpeningLease>,
) -> Result<(Child, Box<dyn OpeningLease>), AgentError> {
    let hold = Hold::new()?;
    // SAFETY: the hook calls only async-signal-safe getpid, close, poll, read and write.
    unsafe {
        command.pre_exec(hold.hook());
    }
    let runtime = tokio::runtime::Handle::try_current().ok();
    let child = hold.spawn(
        move || {
            let _entered = runtime.as_ref().map(tokio::runtime::Handle::enter);
            command.spawn()
        },
        lease.as_mut(),
    )?;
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
    let hold = Hold::new()?;
    // SAFETY: the hook calls only async-signal-safe getpid, close, poll, read and write.
    unsafe {
        command.pre_exec(hold.hook());
    }
    hold.spawn(move || command.spawn(), lease)
}

/// The two pipes of one held spawn: the child reports its pid on one and
/// waits on the other until the parent has the lease record it.
#[cfg(unix)]
struct Hold {
    report_read: std::os::fd::OwnedFd,
    report_write: std::os::fd::OwnedFd,
    release_read: std::os::fd::OwnedFd,
    release_write: std::os::fd::OwnedFd,
}

#[cfg(unix)]
impl Hold {
    fn new() -> Result<Self, AgentError> {
        let transport = |error: io::Error| AgentError::Transport(error.to_string());
        let (report_read, report_write) = cloexec_pipe().map_err(transport)?;
        let (release_read, release_write) = cloexec_pipe().map_err(transport)?;
        Ok(Self {
            report_read,
            report_write,
            release_read,
            release_write,
        })
    }

    /// The child's side, run after fork and before exec.
    fn hook(&self) -> impl FnMut() -> io::Result<()> + Send + Sync + 'static {
        use std::os::fd::AsRawFd;
        let (report_read, report_write, release_read, release_write) = (
            self.report_read.as_raw_fd(),
            self.report_write.as_raw_fd(),
            self.release_read.as_raw_fd(),
            self.release_write.as_raw_fd(),
        );
        move || {
            // SAFETY: async-signal-safe calls on descriptors this fork inherited.
            unsafe {
                libc::close(report_read);
                libc::close(release_write);
                let pid = libc::getpid().to_ne_bytes();
                if !write_all(report_write, &pid) {
                    return Err(io::Error::from(io::ErrorKind::BrokenPipe));
                }
                libc::close(report_write);
                let mut waiting = libc::pollfd {
                    fd: release_read,
                    events: libc::POLLIN,
                    revents: 0,
                };
                loop {
                    let ready = libc::poll(&mut waiting, 1, HOLD_LIMIT_MS);
                    if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
                    {
                        continue;
                    }
                    if ready != 1 {
                        return Err(io::Error::from(io::ErrorKind::TimedOut));
                    }
                    let mut byte = 0u8;
                    let read = libc::read(release_read, (&mut byte as *mut u8).cast(), 1);
                    if read == 1 {
                        return Ok(());
                    }
                    if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(io::Error::from(io::ErrorKind::BrokenPipe));
                }
            }
        }
    }

    /// The parent's side: `spawn` runs on a thread of its own while this one
    /// reads the pid, has `lease` record it, and releases the child only if
    /// the lease took it.
    fn spawn<T: Send>(
        self,
        spawn: impl FnOnce() -> io::Result<T> + Send,
        lease: &mut dyn OpeningLease,
    ) -> Result<T, AgentError> {
        use std::os::fd::AsRawFd;
        let transport = |error: io::Error| AgentError::Transport(error.to_string());
        let Self {
            report_read,
            report_write,
            release_read,
            release_write,
        } = self;
        let _one_at_a_time = HELD_SPAWNS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::thread::scope(|scope| {
            let spawner = scope.spawn(move || {
                let spawned = spawn();
                drop((report_write, release_read));
                spawned
            });
            let mut pid = [0u8; 4];
            let reported = readable_within(report_read.as_raw_fd(), HOLD_LIMIT_MS)
                && read_exact(report_read.as_raw_fd(), &mut pid);
            drop(report_read);
            let recorded = reported.then(|| lease.spawned(u32::from_ne_bytes(pid)));
            if matches!(recorded, Some(Ok(()))) {
                write_all(release_write.as_raw_fd(), &[1]);
            }
            drop(release_write);
            let spawned = spawner
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            match (recorded, spawned) {
                (Some(Ok(())), Ok(child)) => Ok(child),
                (Some(Err(refusal)), _) => Err(AgentError::Configuration(format!(
                    "opening refused: {}",
                    refusal.code
                ))),
                (_, Err(error)) => Err(transport(error)),
                (None, Ok(_)) => Err(AgentError::Transport(
                    "the held child did not report its process".to_owned(),
                )),
            }
        })
    }
}

#[cfg(unix)]
fn write_all(fd: libc::c_int, mut bytes: &[u8]) -> bool {
    while !bytes.is_empty() {
        // SAFETY: writes from a live slice to a descriptor the caller owns.
        let wrote = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if wrote > 0 {
            bytes = &bytes[wrote as usize..];
        } else if wrote < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        } else {
            return false;
        }
    }
    true
}

/// Whether `fd` has something to read, or has closed, within `limit_ms`.
#[cfg(unix)]
fn readable_within(fd: libc::c_int, limit_ms: libc::c_int) -> bool {
    let mut waiting = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        // SAFETY: polls one live descriptor the caller owns.
        let ready = unsafe { libc::poll(&mut waiting, 1, limit_ms) };
        if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return ready == 1;
    }
}

#[cfg(unix)]
fn read_exact(fd: libc::c_int, mut buffer: &mut [u8]) -> bool {
    while !buffer.is_empty() {
        // SAFETY: reads into a live slice from a descriptor the caller owns.
        let read = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
        if read > 0 {
            buffer = &mut buffer[read as usize..];
        } else if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        } else {
            return false;
        }
    }
    true
}

#[cfg(unix)]
fn cloexec_pipe() -> io::Result<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::FromRawFd;
    let mut ends = [0 as libc::c_int; 2];
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
    // SAFETY: pipe2 writes two descriptors into the array it is given.
    let made = unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) };
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "freebsd")))]
    // SAFETY: pipe writes two descriptors into the array it is given.
    let made = unsafe {
        let made = libc::pipe(ends.as_mut_ptr());
        if made == 0 {
            libc::fcntl(ends[0], libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(ends[1], libc::F_SETFD, libc::FD_CLOEXEC);
        }
        made
    };
    if made != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both descriptors were just made and nothing else owns them.
    let (read, write) = unsafe {
        (
            std::os::fd::OwnedFd::from_raw_fd(ends[0]),
            std::os::fd::OwnedFd::from_raw_fd(ends[1]),
        )
    };
    Ok((above_stdio(read)?, above_stdio(write)?))
}

/// `fd`, moved to a number above 2 if it is one of them: the child's standard
/// streams are put on 0 to 2 before its hold runs, and would replace it.
#[cfg(unix)]
fn above_stdio(fd: std::os::fd::OwnedFd) -> io::Result<std::os::fd::OwnedFd> {
    use std::os::fd::{AsRawFd, FromRawFd};
    if fd.as_raw_fd() > 2 {
        return Ok(fd);
    }
    // SAFETY: F_DUPFD_CLOEXEC makes a new descriptor at 3 or above for a live one.
    let moved = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 3) };
    if moved < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the descriptor was just made and nothing else owns it.
    Ok(unsafe { std::os::fd::OwnedFd::from_raw_fd(moved) })
}

impl Drop for ProcessScope {
    fn drop(&mut self) {
        // A remote scope's control asks its host for a forced stop when it is
        // dropped unconfirmed (`HarnessControl`).
        if let Process::Local(local) = &self.process {
            if self.outcome.is_none() {
                let _ = signal_group(local.group, true);
            }
        }
    }
}
/// Whether a group signal reached the group. Neither answer says the scope is
/// gone; `wait_scope` alone decides that, and only on `ESRCH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignalDelivery {
    Delivered,
    /// Only unix can be refused without failing: the non-unix `signal_group`
    /// has no group signal and returns `Err(CleanupUncertain)` at once, the
    /// same verdict `wait_scope` would reach after its budget.
    #[cfg(unix)]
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
#[cfg(not(unix))]
fn signal_group(_: u32, _: bool) -> Result<SignalDelivery, AgentError> {
    Err(AgentError::CleanupUncertain)
}
#[cfg(not(unix))]
fn group_exists(_: u32) -> Result<bool, AgentError> {
    Err(AgentError::CleanupUncertain)
}

#[cfg(all(test, unix))]
#[path = "../../tests/infrastructure/process.rs"]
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
    ) -> crate::application::agent_execution::providers::HarnessCleanupFuture<'_> {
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
