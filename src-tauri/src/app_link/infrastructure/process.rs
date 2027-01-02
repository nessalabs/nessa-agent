#![allow(clippy::disallowed_types)]

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

#[cfg(target_os = "macos")]
use crate::app_link::Lineage;
use crate::app_link::{
    bundle_macos_opens, other_executables, AppLauncher, How, LaunchedApp, Role, LAUNCHED_BY_NESSA,
    OPENED_BY_MACOS,
};

const OPEN: &str = "/usr/bin/open";
#[cfg(target_os = "macos")]
const WAITS: &str = "/bin/cat";

pub struct SpawnedApp {
    own: Option<PathBuf>,
    role: Role,
}

impl SpawnedApp {
    pub fn new(own: Option<PathBuf>, role: Role) -> Self {
        Self { own, role }
    }
}

fn open_through_macos(bundle: &Path) -> io::Result<LaunchedApp> {
    let output = Command::new(OPEN)
        .arg("-n")
        .arg(bundle)
        .env(OPENED_BY_MACOS, "yes")
        .stdin(Stdio::null())
        .output()?;
    if output.status.success() {
        Ok(LaunchedApp::not_followed())
    } else {
        let said = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::other(format!(
            "macOS did not open it ({}): {}",
            output.status,
            said.trim()
        )))
    }
}

#[cfg(target_os = "macos")]
pub fn lineage() -> Lineage {
    let own = std::process::id();
    Lineage {
        own,
        parent: std::os::unix::process::parent_id(),
        responsible: responsible_for(own),
    }
}

#[cfg(target_os = "macos")]
pub fn macos_counts_children_as_own() -> io::Result<bool> {
    let mut child = Command::new(WAITS)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let responsible = responsible_for(child.id());
    drop(child.stdin.take());
    child.wait()?;
    Ok(responsible.is_none_or(|responsible| responsible == std::process::id()))
}

#[cfg(target_os = "macos")]
fn responsible_for(process: u32) -> Option<u32> {
    type ResponsibleFor = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
    let found = unsafe {
        libc::dlsym(
            libc::RTLD_DEFAULT,
            c"responsibility_get_pid_responsible_for_pid".as_ptr(),
        )
    };
    if found.is_null() {
        tracing::warn!(target: "nessa.launch", "macOS does not say which app answers for a process");
        return None;
    }
    let responsible_for =
        unsafe { std::mem::transmute::<*mut libc::c_void, ResponsibleFor>(found) };
    let process = libc::pid_t::try_from(process).ok()?;
    u32::try_from(unsafe { responsible_for(process) })
        .ok()
        .filter(|responsible| *responsible > 0)
}

fn how_it_ended(status: ExitStatus) -> How {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return How::Signal(signal);
    }
    status.code().map_or(How::Unknown, How::Code)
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

    fn launch(&self, to: Role) -> io::Result<LaunchedApp> {
        let executable = self
            .executable(to)
            .filter(|candidate| candidate.is_file())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "the other Nessa app is not installed",
                )
            })?;
        if let Some(bundle) = bundle_macos_opens(&executable, to) {
            return open_through_macos(&bundle);
        }
        let mut command = Command::new(executable);
        if to == Role::Panel {
            command.arg(LAUNCHED_BY_NESSA);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let (teller, launched) = LaunchedApp::followed();
        std::thread::spawn(move || {
            let how = child.wait().map_or(How::Unknown, how_it_ended);
            teller.ended(how);
        });
        Ok(launched)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    use super::*;
    use crate::app_link::Ending;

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
    #[tokio::test]
    async fn spec_panelapp_015_a_launched_app_says_how_it_ended() {
        for (script, how) in [
            ("exit 0", How::Code(0)),
            ("exit 101", How::Code(101)),
            ("kill -ABRT $$", How::Signal(libc::SIGABRT)),
        ] {
            let root = tempfile::tempdir().unwrap();
            let launcher = SpawnedApp::new(Some(root.path().join("nessa-app")), Role::Nessa);
            let panel = launcher.executable(Role::Panel).unwrap();
            std::fs::create_dir_all(panel.parent().unwrap()).unwrap();
            std::fs::write(&panel, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&panel, std::fs::Permissions::from_mode(0o700)).unwrap();

            let launched = launcher.launch(Role::Panel).unwrap();
            let ending =
                nessa_timer::clock::timeout(Duration::from_secs(10), launched.ending()).await;

            assert_eq!(ending.expect("it ends").map(Ending::how), Some(how));
        }
    }
}
