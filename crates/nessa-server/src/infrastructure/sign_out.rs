//! Runs an account's sign-out: the agent's own program, in a process group
//! of its own, pointed at the account's folder with every login variable
//! removed (docs/design/agent-accounts.md, "Remove").
//!
//! ```text
//! spawn (own group, no stdin/stdout/stderr) ──▶ lease names its group
//!   ──▶ exited 0 within the wait? done : failed (ended if still running)
//! ```
//!
//! A process adapter: it starts and holds subprocesses for a port its caller
//! owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]

use nessa_gateway_machines::agents::application::{AccountSignOut, SignOutCommand, SignOutFailed};
use nessa_types::agents::launch::OpeningLease;
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::Duration;

/// How often a running sign-out is looked at.
#[cfg(unix)]
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// How many looks a sign-out gets before it is ended: one minute.
#[cfg(unix)]
const LOOKS: u32 = 600;

/// The sign-out runner on this machine. Only where an account lease names
/// a process group the gateway can watch (unix): elsewhere a sign-out
/// helper could outlive its leader unseen and still use the folder the
/// removal then deletes, so it is not run and the removal records it failed.
pub(crate) struct ProcessAccountSignOut;

impl AccountSignOut for ProcessAccountSignOut {
    fn sign_out(
        &self,
        command: &SignOutCommand,
        lease: &mut dyn OpeningLease,
    ) -> Result<(), SignOutFailed> {
        #[cfg(not(unix))]
        {
            let _ = (command, lease);
            tracing::warn!(
                "an account's sign-out is not run on this platform: the gateway cannot \
                 keep the folder until every process the sign-out starts has ended"
            );
            Err(SignOutFailed)
        }
        #[cfg(unix)]
        {
            run(command, lease)
        }
    }
}

#[cfg(unix)]
fn run(command: &SignOutCommand, lease: &mut dyn OpeningLease) -> Result<(), SignOutFailed> {
    {
        let mut process = Command::new(&command.program);
        process
            .args(&command.args)
            .env(&command.home.0, &command.home.1)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for name in &command.removed {
            process.env_remove(name);
        }
        let mut child = nessa_sdk::infrastructure::harness_process::spawn_held_std(process, lease)
            .map_err(|_| SignOutFailed)?;
        for _ in 0..LOOKS {
            match child.try_wait() {
                Ok(Some(status)) => {
                    return if status.success() {
                        Ok(())
                    } else {
                        Err(SignOutFailed)
                    }
                }
                Ok(None) => nessa_timer::clock::os::sleep(LOOK_EVERY),
                Err(_) => break,
            }
        }
        let _ended = child.kill();
        let _reaped = child.wait();
        Err(SignOutFailed)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use nessa_types::agents::launch::OpeningRefusal;
    use std::path::PathBuf;

    #[derive(Default)]
    struct Lease(Option<u32>, Option<PathBuf>);

    impl OpeningLease for Lease {
        fn spawned(&mut self, group: u32) -> Result<(), OpeningRefusal> {
            if let Some(marker) = &self.1 {
                nessa_timer::clock::os::sleep(Duration::from_millis(200));
                assert!(
                    !marker.exists(),
                    "the child waits until its group is recorded"
                );
            }
            self.0 = Some(group);
            Ok(())
        }
    }

    fn shell(script: &str, home: &std::path::Path) -> SignOutCommand {
        SignOutCommand {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".to_owned(), script.to_owned()],
            home: ("ACCOUNT_HOME".to_owned(), home.to_path_buf()),
            removed: vec!["ACCOUNT_TOKEN".to_owned()],
        }
    }

    #[test]
    fn a_sign_out_runs_on_the_accounts_folder_and_names_its_group() {
        let folder = tempfile::tempdir().unwrap();
        let mut lease = Lease(None, Some(folder.path().join("signed-out")));
        let script = "[ -z \"$ACCOUNT_TOKEN\" ] && echo out > \"$ACCOUNT_HOME/signed-out\"";
        let ran = ProcessAccountSignOut.sign_out(&shell(script, folder.path()), &mut lease);
        assert_eq!(ran, Ok(()));
        assert!(lease.0.is_some(), "the lease names the sign-out's group");
        assert!(folder.path().join("signed-out").exists());
    }

    #[test]
    fn a_sign_out_that_fails_or_cannot_start_is_a_failure() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(
            ProcessAccountSignOut.sign_out(&shell("exit 3", folder.path()), &mut Lease::default()),
            Err(SignOutFailed)
        );
        let mut missing = shell("", folder.path());
        missing.program = folder.path().join("no-such-program");
        assert_eq!(
            ProcessAccountSignOut.sign_out(&missing, &mut Lease::default()),
            Err(SignOutFailed)
        );
    }
}
