#![allow(clippy::disallowed_types)]

use crate::agents::application::{
    Capture, Inspection, RuntimeProbe, RuntimeUpdate, RuntimeUpdater, UpdaterEnd, UpdaterRun,
    VersionAnswer,
};
use crate::agents::domain::runtime_resolution::FileIdentity;
use nessa_types::agents::runtimes::InvalidReason;
use nessa_types::agents::AgentId;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;

const VERSION_DEADLINE: Duration = Duration::from_secs(3);
const UPDATE_DEADLINE: Duration = Duration::from_secs(600);
const LEFT_BEHIND: Duration = Duration::from_secs(10);
const LEFT_BEHIND_LOOK: Duration = Duration::from_millis(50);
const MAX_VERSION_OUTPUT: u64 = 64 * 1024;
const SHIM_PROGRAMS: [&str; 1] = ["volta-shim"];
const MAX_LINK_HOPS: usize = 40;

pub struct LocalRuntimeProbe {
    home: Option<PathBuf>,
    temporary: Vec<PathBuf>,
    user: u32,
}

impl LocalRuntimeProbe {
    pub fn of_this_process(home: Option<PathBuf>) -> Self {
        let temporary = [
            PathBuf::from("/tmp"),
            PathBuf::from("/var/tmp"),
            std::env::temp_dir(),
        ]
        .into_iter()
        .flat_map(|folder| {
            let canonical = std::fs::canonicalize(&folder).ok();
            [Some(folder), canonical]
        })
        .flatten()
        .collect();
        Self {
            home,
            temporary,
            user: current_user(),
        }
    }

    pub fn new(home: Option<PathBuf>, temporary: Vec<PathBuf>, user: u32) -> Self {
        Self {
            home,
            temporary,
            user,
        }
    }

    fn safe_folder(&self, folder: &Path) -> bool {
        folder.ancestors().all(|ancestor| {
            std::fs::metadata(ancestor).is_ok_and(|metadata| self.safe_owner(&metadata))
        })
    }

    fn safe_owner(&self, metadata: &std::fs::Metadata) -> bool {
        let mode = metadata.mode();
        let owner = metadata.uid();
        (owner == self.user || owner == 0)
            && mode & 0o002 == 0
            && (mode & 0o020 == 0 || owner == self.user)
    }

    fn temporary(&self, path: &Path) -> bool {
        self.temporary.iter().any(|folder| path.starts_with(folder))
    }

    fn file(&self, hop: &Path) -> Inspection {
        let executable = match std::fs::canonicalize(hop) {
            Ok(executable) => executable,
            Err(error) if error.kind() == ErrorKind::NotFound => return Inspection::Absent,
            Err(_) => return Inspection::Invalid(InvalidReason::NotRegularFile),
        };
        if shim(&executable) {
            return Inspection::Invalid(InvalidReason::UnsupportedShim);
        }
        let Ok(metadata) = std::fs::metadata(&executable) else {
            return Inspection::Invalid(InvalidReason::NotRegularFile);
        };
        if !metadata.is_file() {
            return Inspection::Invalid(InvalidReason::NotRegularFile);
        }
        if !executable_by_user(&executable, &metadata) {
            return Inspection::Invalid(InvalidReason::NotExecutable);
        }
        if !self.safe_owner(&metadata) {
            return Inspection::Invalid(InvalidReason::UnsafeFolder);
        }
        Inspection::File {
            identity: identity_of(&metadata),
            executable,
        }
    }
}

fn current_user() -> u32 {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() }
}

fn shim(path: &Path) -> bool {
    path.components()
        .any(|component| component == Component::Normal(OsStr::new("shims")))
        || path
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(|name| SHIM_PROGRAMS.contains(&name))
}

fn executable_by_user(path: &Path, metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::ffi::OsStrExt;
    if metadata.mode() & 0o111 == 0 {
        return false;
    }
    let Ok(text) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `text` is a valid NUL-terminated path that outlives the call.
    unsafe { libc::access(text.as_ptr(), libc::X_OK) == 0 }
}

fn identity_of(metadata: &std::fs::Metadata) -> FileIdentity {
    FileIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
        length: metadata.len(),
        modified_nanoseconds: i128::from(metadata.mtime()) * 1_000_000_000
            + i128::from(metadata.mtime_nsec()),
    }
}

impl RuntimeProbe for LocalRuntimeProbe {
    fn inspect(&self, path: &Path) -> Inspection {
        match std::fs::symlink_metadata(path) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Inspection::Absent,
            Err(_) => return Inspection::Invalid(InvalidReason::NotRegularFile),
        }
        let mut hop = path.to_path_buf();
        for _ in 0..MAX_LINK_HOPS {
            if shim(&hop) {
                return Inspection::Invalid(InvalidReason::UnsupportedShim);
            }
            let Some(folder) = hop.parent() else {
                return Inspection::Invalid(InvalidReason::NotRegularFile);
            };
            let real_folder = match std::fs::canonicalize(folder) {
                Ok(real) => real,
                Err(error) if error.kind() == ErrorKind::NotFound => return Inspection::Absent,
                Err(_) => return Inspection::Invalid(InvalidReason::NotRegularFile),
            };
            if self.temporary(folder) || self.temporary(&real_folder) {
                return Inspection::Invalid(InvalidReason::TemporaryFolder);
            }
            if !self.safe_folder(folder) || !self.safe_folder(&real_folder) {
                return Inspection::Invalid(InvalidReason::UnsafeFolder);
            }
            match std::fs::symlink_metadata(&hop) {
                Ok(metadata) if metadata.file_type().is_symlink() => {}
                Ok(_) => return self.file(&hop),
                Err(error) if error.kind() == ErrorKind::NotFound => return Inspection::Absent,
                Err(_) => return Inspection::Invalid(InvalidReason::NotRegularFile),
            }
            let Ok(target) = std::fs::read_link(&hop) else {
                return Inspection::Invalid(InvalidReason::NotRegularFile);
            };
            hop = folder.join(target);
        }
        Inspection::Invalid(InvalidReason::NotRegularFile)
    }

    fn version(
        &self,
        program: &Path,
        arguments: &[String],
        search_path: &[PathBuf],
    ) -> VersionAnswer {
        let mut command = own_group(program, arguments);
        command.stdout(Stdio::piped());
        place(&mut command, self.home.as_deref(), search_path);
        Box::pin(async move {
            nessa_timer::clock::timeout(VERSION_DEADLINE, async move {
                let mut child = ProcessGroup::of(command.spawn().ok()?);
                let mut output = Vec::new();
                child
                    .leader
                    .stdout
                    .take()?
                    .take(MAX_VERSION_OUTPUT)
                    .read_to_end(&mut output)
                    .await
                    .ok()?;
                let status = child.wait().await.ok()?;
                status
                    .success()
                    .then(|| String::from_utf8_lossy(&output).into_owned())
            })
            .await
            .ok()
            .flatten()
        })
    }
}

fn own_group(program: &Path, arguments: &[String]) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(program);
    command
        .args(arguments)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .process_group(0);
    command
}

fn place(command: &mut tokio::process::Command, home: Option<&Path>, search_path: &[PathBuf]) {
    if let Ok(path) = std::env::join_paths(search_path) {
        command.env("PATH", path);
    }
    match home {
        Some(home) => {
            command.env("HOME", home).current_dir(home);
        }
        None => {
            command.current_dir("/");
        }
    }
}

pub type LaunchEnvironment =
    Arc<dyn Fn(AgentId, &Capture) -> BTreeMap<OsString, OsString> + Send + Sync>;

pub struct LocalRuntimeUpdater {
    home: Option<PathBuf>,
    environment: LaunchEnvironment,
    deadline: Duration,
}

impl LocalRuntimeUpdater {
    pub fn new(home: Option<PathBuf>, environment: LaunchEnvironment) -> Self {
        Self {
            home,
            environment,
            deadline: UPDATE_DEADLINE,
        }
    }
}

impl RuntimeUpdater for LocalRuntimeUpdater {
    fn run(&self, update: &RuntimeUpdate) -> UpdaterRun {
        let mut command = own_group(&update.program, &update.arguments);
        command.envs((self.environment)(update.agent, &update.capture));
        place(&mut command, self.home.as_deref(), &update.search_path);
        let (agent, deadline) = (update.agent, self.deadline);
        Box::pin(async move {
            let ended = nessa_timer::clock::timeout(deadline, async move {
                let mut child = ProcessGroup::of(command.spawn()?);
                let status = child.wait().await?;
                child.finish().await;
                std::io::Result::Ok(status)
            })
            .await;
            match ended {
                Ok(Ok(status)) if status.success() => UpdaterEnd::Finished,
                Ok(Ok(status)) => {
                    tracing::warn!(agent = agent.name(), code = status.code(), "updater failed");
                    UpdaterEnd::Failed
                }
                Ok(Err(error)) => {
                    tracing::warn!(agent = agent.name(), kind = ?error.kind(), "updater did not run");
                    UpdaterEnd::Failed
                }
                Err(_) => UpdaterEnd::TimedOut,
            }
        })
    }
}

struct ProcessGroup {
    leader: tokio::process::Child,
    group: Option<libc::pid_t>,
}

impl ProcessGroup {
    fn of(leader: tokio::process::Child) -> Self {
        let group = leader.id().and_then(|id| libc::pid_t::try_from(id).ok());
        Self { leader, group }
    }

    async fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let status = self.leader.wait().await;
        self.group = self.group.filter(|group| group_exists(*group));
        status
    }

    async fn finish(&mut self) {
        let _ = nessa_timer::clock::timeout(LEFT_BEHIND, async {
            while let Some(group) = self.group {
                self.group = Some(group).filter(|group| group_exists(*group));
                nessa_timer::clock::sleep(LEFT_BEHIND_LOOK).await;
            }
        })
        .await;
    }
}

fn group_exists(group: libc::pid_t) -> bool {
    // SAFETY: signal 0 sends nothing and only asks whether the group has members.
    unsafe { libc::killpg(group, 0) == 0 }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        let Some(group) = self.group else {
            return;
        };
        // SAFETY: killpg only sends a signal; the group was created for this child by process_group(0).
        unsafe {
            libc::killpg(group, libc::SIGKILL);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/runtime_probe.rs"]
mod tests;
