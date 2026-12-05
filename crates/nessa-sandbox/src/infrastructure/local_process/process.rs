// A process adapter: it starts and holds the local provider's runner
// children for `RunnerProcesses` (scripts/workspace-lints.test.mjs lists it).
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

/// The runner binary as child processes, one per instance name. A child is
/// killed when this is dropped, so a host that exits leaves no runner behind.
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
            .current_dir(folder)
            .stdin(Stdio::null());
        command
    }
}

async fn forget(folder: &Path) {
    let _ = tokio::fs::remove_file(folder.join(PID_FILE)).await;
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
        tokio::fs::write(folder.join(PID_FILE), pid.to_string())
            .await
            .map_err(|error| SandboxError::Unavailable(format!("pid file: {error}")))?;
        self.children
            .lock()
            .await
            .insert(name.to_owned(), (child, folder.to_owned()));
        Ok(())
    }

    async fn alive(&self, name: &str) -> bool {
        let mut children = self.children.lock().await;
        let Some((child, folder)) = children.get_mut(name) else {
            return false;
        };
        if matches!(child.try_wait(), Ok(None)) {
            return true;
        }
        let folder = folder.clone();
        children.remove(name);
        forget(&folder).await;
        false
    }

    async fn stop(&self, name: &str) {
        if let Some((child, _)) = self.children.lock().await.get_mut(name) {
            let _ = child.start_kill();
        }
    }

    async fn kill(&self, name: &str) {
        let removed = self.children.lock().await.remove(name);
        if let Some((mut child, folder)) = removed {
            let _ = child.start_kill();
            let _ = child.wait().await;
            forget(&folder).await;
        }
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
