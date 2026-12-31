#![allow(clippy::disallowed_types)]

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::app_link::{
    other_executables, through_launch_services, AppLauncher, LaunchedApp, Role, LAUNCHED_BY_NESSA,
};

const OPEN: &str = "/usr/bin/open";

pub struct SpawnedApp {
    own: Option<PathBuf>,
    role: Role,
}

impl SpawnedApp {
    pub fn new(own: Option<PathBuf>, role: Role) -> Self {
        Self { own, role }
    }
}

struct SpawnedProcess {
    ended: Arc<AtomicBool>,
}

impl LaunchedApp for SpawnedProcess {
    fn running(&self) -> bool {
        !self.ended.load(Ordering::SeqCst)
    }
}

impl AppLauncher for SpawnedApp {
    fn executable(&self, to: Role) -> Option<PathBuf> {
        let own = self.own.as_deref()?;
        let candidates = match (to, self.role) {
            (Role::Nessa, Role::Nessa) => return Some(own.to_path_buf()),
            _ => other_executables(own, to),
        };
        candidates
            .iter()
            .find(|candidate| candidate.is_file())
            .or(candidates.first())
            .cloned()
    }

    fn launch(&self, to: Role) -> io::Result<Box<dyn LaunchedApp>> {
        let executable = self
            .executable(to)
            .filter(|candidate| candidate.is_file())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "the other Nessa app is not installed",
                )
            })?;
        let opened = through_launch_services(&executable, to, std::env::vars_os());
        let mut command = match opened {
            Some(arguments) => {
                let mut open = Command::new(OPEN);
                open.args(arguments);
                open
            }
            None => Command::new(executable),
        };
        if to == Role::Panel {
            command.arg(LAUNCHED_BY_NESSA);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let ended = Arc::new(AtomicBool::new(false));
        let reaped = ended.clone();
        std::thread::spawn(move || {
            let _ = child.wait();
            reaped.store(true, Ordering::SeqCst);
        });
        Ok(Box::new(SpawnedProcess { ended }))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn a_launched_app_is_running_until_its_process_ends() {
        let root = tempfile::tempdir().unwrap();
        let own = root.path().join("nessa-app");
        let launcher = SpawnedApp::new(Some(own), Role::Nessa);
        let panel = launcher.executable(Role::Panel).unwrap();
        std::fs::create_dir_all(panel.parent().unwrap()).unwrap();
        let script = "#!/bin/sh\nwhile [ ! -e \"$0.end\" ]; do sleep 0.05; done\n";
        std::fs::write(&panel, script).unwrap();
        std::fs::set_permissions(&panel, std::fs::Permissions::from_mode(0o700)).unwrap();

        let launched = launcher.launch(Role::Panel).unwrap();

        nessa_timer::clock::sleep(Duration::from_millis(200)).await;
        assert!(launched.running());

        let mut end = panel.into_os_string();
        end.push(".end");
        std::fs::write(end, b"").unwrap();
        nessa_timer::clock::timeout(Duration::from_secs(10), async {
            while launched.running() {
                nessa_timer::clock::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the ended process is noticed");
    }
}
