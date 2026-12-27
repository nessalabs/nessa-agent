#![allow(clippy::disallowed_types)]

use crate::cell::child::{Launch, Process, Spawner};
use async_trait::async_trait;
use std::process::Stdio;
use tokio::process::{Child, Command};

pub struct ProcessSpawner;

struct Running(Child);

#[async_trait]
impl Process for Running {
    async fn exited(&mut self) {
        let _ = self.0.wait().await;
    }

    fn terminate(&mut self) {
        #[cfg(unix)]
        if let Some(id) = self.0.id().and_then(|id| libc::pid_t::try_from(id).ok()) {
            unsafe {
                libc::kill(id, libc::SIGTERM);
            }
            return;
        }
        let _ = self.0.start_kill();
    }

    fn kill(&mut self) {
        let _ = self.0.start_kill();
    }
}

#[async_trait]
impl Spawner for ProcessSpawner {
    async fn spawn(&self, launch: &Launch) -> Result<Box<dyn Process>, String> {
        let child = Command::new(&launch.program)
            .args(&launch.arguments)
            .env_clear()
            .envs(launch.environment.iter().cloned())
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("{}: {error}", launch.program.display()))?;
        Ok(Box::new(Running(child)))
    }
}
