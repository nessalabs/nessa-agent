#![allow(clippy::disallowed_types)]
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    process::Stdio,
};

use async_trait::async_trait;
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

use super::{RunnerProcesses, PID_FILE};
use crate::application::SandboxError;

pub struct ChildRunners {
    runner: PathBuf,
    children: Mutex<HashMap<String, (Child, PathBuf)>>,
}

impl ChildRunners {
    pub fn new(runner: impl Into<PathBuf>) -> Self {
        Self {
            runner: runner.into(),
            children: Mutex::new(HashMap::new()),
        }
    }

    fn command(&self, folder: &Path) -> Command {
        let mut command = Command::new(&self.runner);
        command.env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            command.env("PATH", path);
        }
        command
            .arg("--root")
            .arg(folder.join("fs"))
            .stdin(Stdio::null());
        command
    }
}

async fn forget(folder: &Path) {
    let _ = tokio::fs::remove_file(folder.join(PID_FILE)).await;
}

async fn started_at(pid: u32) -> Option<String> {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-o", "lstart=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (state, started) = text.trim().split_once(char::is_whitespace)?;
    (output.status.success() && !state.starts_with('Z')).then(|| started.trim().to_owned())
}

pub fn pid_of(pid_file: &str) -> Option<u32> {
    pid_file.split(' ').next()?.trim().parse().ok()
}

async fn recorded(folder: &Path) -> Option<u32> {
    let text = tokio::fs::read_to_string(folder.join(PID_FILE))
        .await
        .ok()?;
    let (_, started) = text.split_once(' ')?;
    let pid = pid_of(&text)?;
    (started_at(pid).await.as_deref() == Some(started)).then_some(pid)
}

async fn signal(pid: u32, name: &str) {
    let _ = Command::new("kill")
        .args([format!("-{name}"), pid.to_string()])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .status()
        .await;
}

#[async_trait]
impl RunnerProcesses for ChildRunners {
    async fn spawn(
        &self,
        name: &str,
        folder: &Path,
        environment: &BTreeMap<String, String>,
    ) -> Result<(), SandboxError> {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join("runner.log"))
            .map_err(|error| SandboxError::Unavailable(format!("runner log: {error}")))?;
        let errors = log
            .try_clone()
            .map_err(|error| SandboxError::Unavailable(format!("runner log: {error}")))?;
        let mut command = self.command(folder);
        command
            .envs(environment)
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(errors))
            .kill_on_drop(true);
        let child = command.spawn().map_err(|error| {
            SandboxError::Unavailable(format!(
                "could not start {}: {error}",
                self.runner.display()
            ))
        })?;
        let pid = child.id().unwrap_or(0);
        let started = started_at(pid).await.unwrap_or_default();
        self.children
            .lock()
            .await
            .insert(name.to_owned(), (child, folder.to_owned()));
        tokio::fs::write(folder.join(PID_FILE), format!("{pid} {started}"))
            .await
            .map_err(|error| SandboxError::Unavailable(format!("pid file: {error}")))?;
        Ok(())
    }

    async fn alive(&self, name: &str, folder: &Path) -> bool {
        let mut children = self.children.lock().await;
        if let Some((child, _)) = children.get_mut(name) {
            if matches!(child.try_wait(), Ok(None)) {
                return true;
            }
            children.remove(name);
            forget(folder).await;
            return false;
        }
        if recorded(folder).await.is_some() {
            return true;
        }
        forget(folder).await;
        false
    }

    async fn stop(&self, name: &str, folder: &Path) {
        if let Some((child, _)) = self.children.lock().await.get_mut(name) {
            let _ = child.start_kill();
            return;
        }
        if let Some(pid) = recorded(folder).await {
            signal(pid, "KILL").await;
        }
    }

    async fn kill(&self, name: &str, folder: &Path) -> Result<(), SandboxError> {
        let removed = self.children.lock().await.remove(name);
        if let Some((mut child, _)) = removed {
            let _ = child.start_kill();
            let _ = child.wait().await;
        } else if let Some(pid) = recorded(folder).await {
            signal(pid, "KILL").await;
            let mut gone = false;
            for _ in 0..100 {
                if started_at(pid).await.is_none() {
                    gone = true;
                    break;
                }
                nessa_timer::clock::sleep(std::time::Duration::from_millis(50)).await;
            }
            if !gone {
                return Err(SandboxError::Uncertain(format!(
                    "the runner {pid} of {name} outlived its kill"
                )));
            }
        }
        forget(folder).await;
        Ok(())
    }

    async fn run(
        &self,
        folder: &Path,
        arguments: &[String],
    ) -> Result<(i32, String), SandboxError> {
        let mut command = Command::new(&self.runner);
        command.env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            command.env("PATH", path);
        }
        let output = command
            .args(arguments)
            .arg("--root")
            .arg(folder.join("fs"))
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|error| {
                SandboxError::Unavailable(format!(
                    "could not run {}: {error}",
                    self.runner.display()
                ))
            })?;
        Ok((
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
        ))
    }
}
