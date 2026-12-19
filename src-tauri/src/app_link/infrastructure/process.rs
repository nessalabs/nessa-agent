#![allow(clippy::disallowed_types)]

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::app_link::{other_executables, AppLauncher, Role, LAUNCHED_BY_NESSA};

pub struct SpawnedApp {
    own: Option<PathBuf>,
}

impl SpawnedApp {
    pub fn new(own: Option<PathBuf>) -> Self {
        Self { own }
    }
}

impl AppLauncher for SpawnedApp {
    fn executable(&self, to: Role) -> Option<PathBuf> {
        let candidates = other_executables(self.own.as_deref()?, to);
        candidates
            .iter()
            .find(|candidate| candidate.is_file())
            .or(candidates.first())
            .cloned()
    }

    fn launch(&self, to: Role) -> io::Result<()> {
        let executable = self
            .executable(to)
            .filter(|candidate| candidate.is_file())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "the other Nessa app is not installed",
                )
            })?;
        let mut command = Command::new(executable);
        if to == Role::Panel {
            command.arg(LAUNCHED_BY_NESSA);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}
