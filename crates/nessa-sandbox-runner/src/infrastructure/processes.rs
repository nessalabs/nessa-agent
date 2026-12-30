use std::{
    collections::{BTreeMap, HashMap},
    ffi::CString,
    fs, io,
    os::unix::fs::{chown, PermissionsExt},
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};

use nessa_protocol::{
    lease::CommandEnd,
    sandbox_runner::{Cleanup, Launch, LaunchRefusal, StartTask},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender},
    task::JoinSet,
};

use crate::{
    application::ports::{Inbox, Processes},
    domain::{
        environment::{task_environment, turn_arguments, turn_environment, Places},
        paths::RunnerPaths,
        runner::{Event, ACP_CHANNEL},
    },
    infrastructure::{
        archive::workspace_stamp,
        native_store::{self, Ownership},
    },
};

pub const WORKSPACE_GROUP: u32 = 1500;
const READ_CHUNK: usize = 32 * 1024;
const SWEEP_STEP: Duration = Duration::from_millis(20);
const MAX_KILL_WAIT: Duration = Duration::from_secs(10);
const OUTPUT_TAIL: usize = 64 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Isolation {
    Users { cgroups: Option<PathBuf> },
    Shared,
}

impl Isolation {
    pub fn detect() -> Self {
        if unsafe { libc::geteuid() } == 0 {
            Self::Users {
                cgroups: cgroup_base(),
            }
        } else {
            Self::Shared
        }
    }
}

pub fn cgroup_base() -> Option<PathBuf> {
    let mounts = fs::read_to_string("/proc/self/mountinfo").ok()?;
    let mount = mounts.lines().find_map(|line| {
        let (left, right) = line.split_once(" - ")?;
        right
            .starts_with("cgroup2 ")
            .then(|| left.split(' ').nth(4).map(PathBuf::from))?
    })?;
    let base = mount.join("nessa-runner");
    fs::create_dir_all(&base).ok()?;
    base.join("cgroup.kill").exists().then_some(base)
}

pub type Channels = Arc<Mutex<HashMap<(String, String), UnboundedSender<Option<Vec<u8>>>>>>;

enum Control {
    Stop { grace: Duration, kill: Duration },
    Kill,
}

struct Group {
    isolation: Isolation,
    uid: u32,
    session: Option<i32>,
    cgroup: Option<PathBuf>,
}

impl Group {
    fn pids(&self) -> Vec<i32> {
        let mut found = match (&self.isolation, self.session) {
            (Isolation::Users { .. }, _) => pids_where(|status| status.uid == self.uid),
            (Isolation::Shared, Some(session)) => pids_where(|status| status.session == session),
            (Isolation::Shared, None) => Vec::new(),
        };
        if let Some(cgroup) = &self.cgroup {
            if let Ok(procs) = fs::read_to_string(cgroup.join("cgroup.procs")) {
                let own = std::process::id() as i32;
                for pid in procs
                    .lines()
                    .filter_map(|line| line.trim().parse::<i32>().ok())
                {
                    if pid != own && !found.contains(&pid) {
                        found.push(pid);
                    }
                }
            }
        }
        found
    }

    async fn kill_all(&self) -> Cleanup {
        let mut forced = false;
        let started = nessa_timer::clock::now();
        loop {
            let pids = self.pids();
            if pids.is_empty() {
                if let Some(cgroup) = &self.cgroup {
                    let _ = fs::remove_dir(cgroup);
                }
                return Cleanup {
                    confirmed: true,
                    forced,
                };
            }
            if let Some(cgroup) = &self.cgroup {
                let _ = fs::write(cgroup.join("cgroup.kill"), "1");
            }
            forced = true;
            for pid in pids {
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
            if nessa_timer::clock::now().duration_since(started) > MAX_KILL_WAIT {
                return Cleanup {
                    confirmed: false,
                    forced,
                };
            }
            nessa_timer::clock::sleep(SWEEP_STEP).await;
        }
    }
}

struct ProcStatus {
    uid: u32,
    session: i32,
    dead: bool,
}

fn pids_where(keep: impl Fn(&ProcStatus) -> bool) -> Vec<i32> {
    let own = std::process::id() as i32;
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<i32>().ok())
        .filter(|pid| *pid != own)
        .filter(|pid| proc_status(*pid).is_some_and(|status| !status.dead && keep(&status)))
        .collect()
}

fn proc_status(pid: i32) -> Option<ProcStatus> {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let uid = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_name = stat.rsplit_once(')')?.1;
    let mut fields = after_name.split_whitespace();
    let dead = matches!(fields.next()?, "Z" | "X" | "x");
    let session = fields.nth(2)?.parse().ok()?;
    Some(ProcStatus { uid, session, dead })
}

pub struct LocalProcesses {
    paths: RunnerPaths,
    places: Places,
    isolation: Isolation,
    channels: Channels,
    controls: Arc<Mutex<HashMap<String, UnboundedSender<Control>>>>,
    tasks: Mutex<JoinSet<()>>,
}

struct ControlGuard {
    controls: Arc<Mutex<HashMap<String, UnboundedSender<Control>>>>,
    run: String,
}

impl Drop for ControlGuard {
    fn drop(&mut self) {
        if let Ok(mut controls) = self.controls.lock() {
            controls.remove(&self.run);
        }
    }
}

impl LocalProcesses {
    pub fn new(
        paths: RunnerPaths,
        places: Places,
        isolation: Isolation,
        channels: Channels,
    ) -> Self {
        Self {
            paths,
            places,
            isolation,
            channels,
            controls: Arc::new(Mutex::new(HashMap::new())),
            tasks: Mutex::new(JoinSet::new()),
        }
    }

    fn spawn_task(&self, future: impl std::future::Future<Output = ()> + Send + 'static) {
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while tasks.try_join_next().is_some() {}
        tasks.spawn(future);
    }

    fn control(&self, run: &str) -> (UnboundedReceiver<Control>, ControlGuard) {
        let (sender, receiver) = unbounded_channel();
        if let Ok(mut controls) = self.controls.lock() {
            controls.insert(run.to_owned(), sender);
        }
        let guard = ControlGuard {
            controls: self.controls.clone(),
            run: run.to_owned(),
        };
        (receiver, guard)
    }

    fn send_control(&self, run: &str, control: Control) {
        if let Ok(controls) = self.controls.lock() {
            if let Some(sender) = controls.get(run) {
                let _ = sender.send(control);
            }
        }
    }

    fn ownership(&self, uid: u32) -> Ownership {
        match self.isolation {
            Isolation::Users { .. } => Ownership::Turn { uid },
            Isolation::Shared => Ownership::Unchanged,
        }
    }

    fn cgroup_for(&self, run: &str) -> Option<PathBuf> {
        let base = match &self.isolation {
            Isolation::Users { cgroups } => cgroups.clone()?,
            Isolation::Shared => cgroup_base()?,
        };
        let directory = base.join(format!("run-{}", sanitized(run)));
        fs::create_dir_all(&directory).ok()?;
        Some(directory)
    }

    fn prepare_home(&self, run: &str, uid: u32) -> io::Result<PathBuf> {
        let safe = sanitized(run);
        let directory = self.paths.turn_directory(&safe);
        let home = self.paths.turn_home(&safe);
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(home.join("tmp"))?;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o755))?;
        if let Ownership::Turn { uid } = self.ownership(uid) {
            chown(&home, Some(uid), Some(uid))?;
            chown(home.join("tmp"), Some(uid), Some(uid))?;
        }
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?;
        Ok(home)
    }
}

fn sanitized(run: &str) -> String {
    if run.is_empty() {
        return "_".to_owned();
    }
    run.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

struct Spawn {
    program: String,
    arguments: Vec<String>,
    environment: BTreeMap<String, String>,
    directory: PathBuf,
    uid: u32,
    isolation: Isolation,
    cgroup: Option<PathBuf>,
    stdin: bool,
}

#[allow(clippy::disallowed_types, reason = "the runner's process adapter")]
fn spawn(spec: Spawn) -> io::Result<tokio::process::Child> {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new(&spec.program);
    command
        .args(&spec.arguments)
        .env_clear()
        .envs(&spec.environment)
        .current_dir(&spec.directory)
        .stdin(if spec.stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let procs = spec.cgroup.as_ref().and_then(|cgroup| {
        CString::new(cgroup.join("cgroup.procs").as_os_str().as_encoded_bytes()).ok()
    });
    let switch = matches!(spec.isolation, Isolation::Users { .. }).then_some(spec.uid);
    unsafe {
        command.pre_exec(move || {
            if libc::setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            if let Some(procs) = &procs {
                let file = libc::open(procs.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC);
                if file < 0 {
                    return Err(io::Error::last_os_error());
                }
                let wrote = libc::write(file, b"0".as_ptr().cast(), 1);
                let write_error = if wrote != 1 {
                    Some(io::Error::last_os_error())
                } else {
                    None
                };
                libc::close(file);
                if let Some(error) = write_error {
                    return Err(error);
                }
            }
            if let Some(uid) = switch {
                let groups = [WORKSPACE_GROUP as libc::gid_t];
                if libc::setgroups(1, groups.as_ptr()) != 0
                    || libc::setgid(uid) != 0
                    || libc::setuid(uid) != 0
                {
                    return Err(io::Error::last_os_error());
                }
            }
            libc::umask(0o002);
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    tokio::process::Command::from(command)
        .kill_on_drop(false)
        .spawn()
}

async fn pump(
    mut reader: impl tokio::io::AsyncRead + Unpin,
    run: String,
    channel: String,
    inbox: Inbox,
) {
    let mut buffer = vec![0; READ_CHUNK];
    loop {
        match reader.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let _ = inbox.send(Event::ProcessOutput {
                    run: run.clone(),
                    channel: channel.clone(),
                    data: buffer[..read].to_vec(),
                });
            }
        }
    }
    let _ = inbox.send(Event::ChannelClosed { run, channel });
}

async fn wait_out(
    exit: impl std::future::Future,
    controls: &mut UnboundedReceiver<Control>,
    grace: Duration,
) {
    let deadline = nessa_timer::clock::sleep(grace);
    tokio::pin!(deadline, exit);
    let mut listening = true;
    loop {
        tokio::select! {
            _ = &mut exit => return,
            _ = &mut deadline => return,
            control = controls.recv(), if listening => match control {
                Some(Control::Kill) => return,
                Some(Control::Stop { .. }) => {}
                None => listening = false,
            },
        }
    }
}

async fn reaped(exit: impl std::future::Future, within: Duration) {
    tokio::select! {
        _ = exit => {}
        _ = nessa_timer::clock::sleep(within) => {}
    }
}

async fn drained<T>(mut task: tokio::task::JoinHandle<T>, within: Duration) -> Option<T> {
    tokio::select! {
        done = &mut task => done.ok(),
        _ = nessa_timer::clock::sleep(within) => {
            task.abort();
            None
        }
    }
}

async fn collect(mut reader: impl tokio::io::AsyncRead + Unpin) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buffer = vec![0; READ_CHUNK];
    while let Ok(read) = reader.read(&mut buffer).await {
        if read == 0 {
            break;
        }
        kept.extend_from_slice(&buffer[..read]);
        if kept.len() > OUTPUT_TAIL * 2 {
            kept.drain(..kept.len() - OUTPUT_TAIL);
        }
    }
    kept
}

async fn log_lines(mut reader: impl tokio::io::AsyncRead + Unpin, run: String) {
    let mut buffer = vec![0; READ_CHUNK];
    while let Ok(read) = reader.read(&mut buffer).await {
        if read == 0 {
            break;
        }
        for line in String::from_utf8_lossy(&buffer[..read]).lines() {
            eprintln!("[{run}] {line}");
        }
    }
}

async fn stamped(paths: &RunnerPaths) -> Option<[u8; 32]> {
    let paths = paths.clone();
    tokio::task::spawn_blocking(move || workspace_stamp(&paths).ok())
        .await
        .ok()
        .flatten()
}

impl Processes for LocalProcesses {
    fn launch(&self, run: String, uid: u32, launch: Launch, inbox: Inbox) {
        let paths = self.paths.clone();
        let places = self.places.clone();
        let isolation = self.isolation.clone();
        let ownership = self.ownership(uid);
        let (mut controls, _control_guard) = self.control(&run);
        let channels = self.channels.clone();
        let home = self.prepare_home(&run, uid);
        let cgroup = self.cgroup_for(&run);
        self.spawn_task(async move {
            let _control_guard = _control_guard;
            let refuse = |reason| {
                let _ = inbox.send(Event::RunNotStarted {
                    run: run.clone(),
                    reason,
                });
            };
            let Ok(home) = home else {
                return refuse(LaunchRefusal::NativeStateCorrupt);
            };
            let spec = &launch.agent;
            let executable = paths.at(&spec.executable);
            if !executable.is_file() {
                return refuse(LaunchRefusal::AgentUnavailable);
            }
            let home_text = home.display().to_string();
            let native = native_store::native_home(&paths, spec);
            if native_store::copy_in(&paths, spec, ownership, &places.at(&home_text)).is_err() {
                return refuse(LaunchRefusal::NativeStateCorrupt);
            }
            let before = stamped(&paths).await;
            let environment = turn_environment(
                spec,
                &launch.binding,
                &native.display().to_string(),
                &home_text,
                &places,
            );
            let child = spawn(Spawn {
                program: executable.display().to_string(),
                arguments: turn_arguments(spec, &places, &home_text),
                environment,
                directory: paths.workspace(),
                uid,
                isolation: isolation.clone(),
                cgroup: cgroup.clone(),
                stdin: true,
            });
            let mut child = match child {
                Ok(child) => child,
                Err(_) => return refuse(LaunchRefusal::AgentUnavailable),
            };
            let group = Group {
                isolation,
                uid,
                session: child.id().map(|pid| pid as i32),
                cgroup,
            };
            let (writer, mut queue) = unbounded_channel::<Option<Vec<u8>>>();
            if let Ok(mut channels) = channels.lock() {
                channels.insert((run.clone(), ACP_CHANNEL.to_owned()), writer);
            }
            let mut stdin = child.stdin.take();
            let mut stdin_tasks = JoinSet::new();
            stdin_tasks.spawn(async move {
                while let Some(Some(bytes)) = queue.recv().await {
                    let Some(pipe) = stdin.as_mut() else { break };
                    if pipe.write_all(&bytes).await.is_err() {
                        break;
                    }
                }
                drop(stdin);
            });
            let _ = inbox.send(Event::RunStarted { run: run.clone() });
            let mut output = JoinSet::new();
            if let Some(stdout) = child.stdout.take() {
                output.spawn(pump(
                    stdout,
                    run.clone(),
                    ACP_CHANNEL.to_owned(),
                    inbox.clone(),
                ));
            }
            let mut stderr_tasks = JoinSet::new();
            if let Some(stderr) = child.stderr.take() {
                stderr_tasks.spawn(log_lines(stderr, run.clone()));
            }
            let mut drain = MAX_KILL_WAIT;
            tokio::select! {
                _ = child.wait() => {}
                control = controls.recv() => {
                    match control {
                        Some(Control::Stop { grace, kill }) => {
                            drain = kill;
                            close_channel(&channels, &run, ACP_CHANNEL);
                            wait_out(child.wait(), &mut controls, grace).await;
                        }
                        Some(Control::Kill) | None => {}
                    }
                }
            }
            let cleanup = group.kill_all().await;
            reaped(child.wait(), drain).await;
            let drain_output = async {
                if !output.is_empty() {
                    let finished = tokio::select! {
                        done = output.join_next() => matches!(done, Some(Ok(()))),
                        _ = nessa_timer::clock::sleep(drain) => {
                            output.abort_all();
                            false
                        }
                    };
                    if !finished {
                        let _ = inbox.send(Event::ChannelClosed {
                            run: run.clone(),
                            channel: ACP_CHANNEL.to_owned(),
                        });
                    }
                }
            };
            let drain_stderr = async {
                if !stderr_tasks.is_empty() {
                    tokio::select! {
                        _ = stderr_tasks.join_next() => {}
                        _ = nessa_timer::clock::sleep(drain) => {
                            stderr_tasks.abort_all();
                        }
                    }
                }
            };
            tokio::join!(drain_output, drain_stderr);
            stdin_tasks.abort_all();
            drop_channels(&channels, &run);
            let _ = native_store::copy_out(&paths, spec);
            let _ = fs::remove_dir_all(paths.turn_directory(&sanitized(&run)));
            let after = stamped(&paths).await;
            let _ = inbox.send(Event::RunGone {
                run,
                cleanup,
                workspace_changed: before.is_none() || before != after,
            });
        });
    }

    fn start_task(&self, run: String, uid: u32, task: StartTask, inbox: Inbox) {
        let paths = self.paths.clone();
        let places = self.places.clone();
        let isolation = self.isolation.clone();
        let (mut controls, _control_guard) = self.control(&run);
        let home = self.prepare_home(&run, uid);
        let cgroup = self.cgroup_for(&run);
        self.spawn_task(async move {
            let _control_guard = _control_guard;
            let not_started = |cleanup| Event::TaskGone {
                run: run.clone(),
                end: CommandEnd::NotStarted,
                stdout: Vec::new(),
                stderr: Vec::new(),
                cleanup,
            };
            let confirmed = Cleanup {
                confirmed: true,
                forced: false,
            };
            let (Ok(home), Some((program, arguments)), Some(directory)) =
                (home, task.argv.split_first(), paths.in_workspace(&task.cwd))
            else {
                let _ = inbox.send(not_started(confirmed));
                return;
            };
            let home_text = home.display().to_string();
            let child = spawn(Spawn {
                program: program.clone(),
                arguments: arguments.to_vec(),
                environment: task_environment(&home_text, &places),
                directory,
                uid,
                isolation: isolation.clone(),
                cgroup: cgroup.clone(),
                stdin: false,
            });
            let mut child = match child {
                Ok(child) => child,
                Err(_) => {
                    let _ = inbox.send(not_started(confirmed));
                    return;
                }
            };
            let _ = inbox.send(Event::RunStarted { run: run.clone() });
            let group = Group {
                isolation,
                uid,
                session: child.id().map(|pid| pid as i32),
                cgroup,
            };
            let stdout = child.stdout.take().map(|out| tokio::spawn(collect(out)));
            let stderr = child.stderr.take().map(|err| tokio::spawn(collect(err)));
            let timeout = Duration::from_millis(task.timeout_ms.max(1));
            let mut drain = MAX_KILL_WAIT;
            let end = tokio::select! {
                status = child.wait() => match status {
                    Ok(status) => match (status.code(), std::os::unix::process::ExitStatusExt::signal(&status)) {
                        (Some(code), _) => CommandEnd::Exited { code },
                        (None, Some(signal)) => CommandEnd::Signalled { signal },
                        _ => CommandEnd::Unknown,
                    },
                    Err(_) => CommandEnd::Unknown,
                },
                _ = nessa_timer::clock::sleep(timeout) => CommandEnd::TimedOut,
                control = controls.recv() => {
                    if let Some(Control::Stop { grace, kill }) = control {
                        drain = kill;
                        wait_out(child.wait(), &mut controls, grace).await;
                    }
                    CommandEnd::Stopped
                }
            };
            let cleanup = group.kill_all().await;
            reaped(child.wait(), drain).await;
            let output = |task: Option<tokio::task::JoinHandle<Vec<u8>>>| async move {
                match task {
                    Some(task) => drained(task, drain).await.unwrap_or_default(),
                    None => Vec::new(),
                }
            };
            let (stdout, stderr) = tokio::join!(output(stdout), output(stderr));
            let _ = fs::remove_dir_all(paths.turn_directory(&sanitized(&run)));
            let _ = inbox.send(Event::TaskGone {
                run,
                end,
                stdout,
                stderr,
                cleanup,
            });
        });
    }

    fn write_input(&self, run: &str, channel: &str, data: Vec<u8>) {
        if let Ok(channels) = self.channels.lock() {
            if let Some(writer) = channels.get(&(run.to_owned(), channel.to_owned())) {
                let _ = writer.send(Some(data));
            }
        }
    }

    fn close_input(&self, run: &str, channel: &str) {
        close_channel(&self.channels, run, channel);
    }

    fn stop(&self, run: &str, grace_ms: u64, kill_ms: u64) {
        let step = |ms| Duration::from_millis(ms).min(nessa_protocol::lease::MAX_STOP_WAIT);
        self.send_control(
            run,
            Control::Stop {
                grace: step(grace_ms),
                kill: step(kill_ms),
            },
        );
    }

    fn kill(&self, run: &str) {
        self.send_control(run, Control::Kill);
    }

    fn sweep(&self, uid: u32, inbox: Inbox) {
        let isolation = self.isolation.clone();
        self.spawn_task(async move {
            let confirmed = match isolation {
                Isolation::Users { .. } => {
                    let group = Group {
                        isolation,
                        uid,
                        session: None,
                        cgroup: None,
                    };
                    group.kill_all().await.confirmed
                }
                Isolation::Shared => true,
            };
            let _ = inbox.send(Event::Swept { uid, confirmed });
        });
    }
}

fn close_channel(channels: &Channels, run: &str, channel: &str) {
    if let Ok(mut channels) = channels.lock() {
        if let Some(writer) = channels.remove(&(run.to_owned(), channel.to_owned())) {
            let _ = writer.send(None);
        }
    }
}

fn drop_channels(channels: &Channels, run: &str) {
    if let Ok(mut channels) = channels.lock() {
        let keys: Vec<_> = channels
            .keys()
            .filter(|(owner, _)| owner == run)
            .cloned()
            .collect();
        for key in keys {
            if let Some(writer) = channels.remove(&key) {
                let _ = writer.send(None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_places() -> Places {
        Places {
            model_base_url: "http://127.0.0.1:9".to_owned(),
            token_helper: "/bin/true".to_owned(),
            git_credential_helper: "/bin/true".to_owned(),
            egress_proxy: "http://127.0.0.1:9".to_owned(),
            workspace: "/workspace".to_owned(),
            runner_root: None,
            git_system_config: None,
        }
    }

    #[test]
    fn prepare_home_sanitizes_traversal_run_names() {
        let root = tempfile::tempdir().unwrap();
        let paths = RunnerPaths::under(root.path());
        let victim = paths.at("/run/nessa/victim");
        fs::create_dir_all(&victim).unwrap();
        fs::write(victim.join("keep.txt"), "keep").unwrap();

        let processes = LocalProcesses::new(
            paths.clone(),
            test_places(),
            Isolation::Shared,
            Default::default(),
        );
        let home = processes.prepare_home("../victim", 1000).unwrap();
        assert!(home.starts_with(paths.at("/run/nessa/turns")));
        assert!(victim.join("keep.txt").exists());
    }

    #[tokio::test]
    async fn control_entry_is_removed_when_task_exits() {
        let root = tempfile::tempdir().unwrap();
        let paths = RunnerPaths::under(root.path());
        fs::create_dir_all(paths.workspace()).unwrap();
        let processes = LocalProcesses::new(
            paths,
            test_places(),
            Isolation::Shared,
            Default::default(),
        );
        let (tx, mut rx) = unbounded_channel();
        processes.start_task(
            "run-clean".to_owned(),
            1000,
            StartTask {
                run: "run-clean".to_owned(),
                cmd_epoch: 1,
                argv: vec!["/bin/true".to_owned()],
                cwd: "/workspace".to_owned(),
                timeout_ms: 5_000,
            },
            tx,
        );
        while let Some(event) = rx.recv().await {
            if matches!(event, Event::TaskGone { .. }) {
                break;
            }
        }
        tokio::task::yield_now().await;
        for _ in 0..50 {
            if processes.controls.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!processes.controls.lock().unwrap().contains_key("run-clean"));
    }

    #[tokio::test]
    async fn spawn_fails_when_cgroup_procs_cannot_be_opened() {
        let root = tempfile::tempdir().unwrap();
        let missing_cgroup = root.path().join("does-not-exist");
        let result = spawn(Spawn {
            program: "/bin/true".to_owned(),
            arguments: Vec::new(),
            environment: BTreeMap::new(),
            directory: root.path().to_path_buf(),
            uid: 1000,
            isolation: Isolation::Shared,
            cgroup: Some(missing_cgroup),
            stdin: false,
        });
        assert!(result.is_err());
    }
}
