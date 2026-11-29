//! The process adapter behind [`ServerProcesses`]: a dynamic app's server
//! started with [`Command`]. The only place this crate names a process type.
#![allow(clippy::disallowed_types)]

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

use super::server::{ServerLaunch, ServerProcess, ServerProcesses};

/// Programs started with [`Command`]: what the app host composes.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemServerProcesses;

impl ServerProcesses for SystemServerProcesses {
    fn launch(&self, launch: ServerLaunch) -> Result<Box<dyn ServerProcess>, String> {
        let log = private_log(&launch.log)
            .map_err(|error| format!("{}: {error}", launch.log.display()))?;
        let errors = log.try_clone().map_err(|error| error.to_string())?;
        let mut command = Command::new(&launch.program);
        // Nothing of Nessa's own environment reaches it but what is set here.
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("NESSA_") {
                command.env_remove(name);
            }
        }
        command
            .arg(&launch.script)
            .current_dir(&launch.dir)
            .envs(launch.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(errors));
        let mut child = command
            .spawn()
            .map_err(|error| format!("{}: {error}", launch.program.display()))?;
        let stdin = child.stdin.take();
        Ok(Box::new(SystemServerProcess { child, stdin }))
    }
}

struct SystemServerProcess {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl ServerProcess for SystemServerProcess {
    fn running(&mut self) -> Result<bool, String> {
        self.child
            .try_wait()
            .map(|status| status.is_none())
            .map_err(|error| error.to_string())
    }

    fn close_input(&mut self) {
        drop(self.stdin.take());
    }

    fn kill(&mut self) -> Result<(), String> {
        let killed = self.child.kill().map_err(|error| error.to_string());
        let waited = self
            .child
            .wait()
            .map(|_| ())
            .map_err(|error| error.to_string());
        killed.and(waited)
    }
}

/// The server's log, readable by its owner only.
fn private_log(path: &Path) -> io::Result<File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        let file = options.open(path)?;
        // A log left by an older build keeps its mode on open.
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        Ok(file)
    }
    // On Windows the launcher folder is in the user's own profile, whose
    // ACL already keeps other users out.
    #[cfg(not(unix))]
    options.open(path)
}
