#![allow(clippy::disallowed_types)]

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

use nessa_browser_policy::{RunFault, MAX_HELPER_OUTPUT_BYTES};
use nessa_timer::clock;
use zeroize::Zeroizing;

use super::super::cookie_helper::HelperRunner;

const POLL: Duration = Duration::from_millis(10);
const OUTPUT_CAP: usize = MAX_HELPER_OUTPUT_BYTES;

pub(in crate::preview_pane) struct ProcessHelpers {
    pub(in crate::preview_pane) timeout: Duration,
}

impl HelperRunner for ProcessHelpers {
    fn run(&self, command: &str, args: &[String]) -> Result<Zeroizing<Vec<u8>>, RunFault> {
        if !self.present(command) {
            return Err(RunFault::Missing);
        }
        let mut command = Command::new(command);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| RunFault::Spawn)?;
        let Some(stdout) = child.stdout.take() else {
            stop(&mut child);
            return Err(RunFault::Spawn);
        };
        let (sender, received) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Zeroizing::new(Vec::new());
            let read = stdout
                .take(OUTPUT_CAP as u64 + 1)
                .read_to_end(&mut bytes)
                .is_ok();
            let _ = sender.send((read, bytes));
        });
        let deadline = clock::os::now() + self.timeout;
        let output = loop {
            match received.try_recv() {
                Ok(output) => break Some(output),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            if clock::os::now() >= deadline {
                stop(&mut child);
                return Err(RunFault::Timeout);
            }
            clock::os::sleep(POLL);
        };
        let Some((true, bytes)) = output else {
            stop(&mut child);
            return Err(RunFault::Output);
        };
        if bytes.len() > OUTPUT_CAP {
            stop(&mut child);
            return Err(RunFault::Output);
        }
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if clock::os::now() < deadline => clock::os::sleep(POLL),
                _ => {
                    stop(&mut child);
                    return Err(RunFault::Timeout);
                }
            }
        };
        stop(&mut child);
        if !status.success() {
            return Err(RunFault::Exit);
        }
        Ok(bytes)
    }

    fn present(&self, command: &str) -> bool {
        std::fs::metadata(command).is_ok_and(|meta| meta.is_file())
    }
}

fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    if let Ok(group) = i32::try_from(child.id()) {
        unsafe {
            libc::kill(-group, libc::SIGKILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn script(dir: &std::path::Path, name: &str, body: &str) -> String {
        let path = dir.join(name);
        crate::test_executable::install(&path, &format!("#!/bin/sh\n{body}\n"));
        path.to_string_lossy().into_owned()
    }

    fn runner(millis: u64) -> ProcessHelpers {
        ProcessHelpers {
            timeout: Duration::from_millis(millis),
        }
    }

    #[test]
    fn spec_bcookie_003_helper_prints_a_token() {
        let dir = tempfile::tempdir().expect("dir");
        let ok = script(
            dir.path(),
            "ok",
            "read -t 1 line && exit 3; echo \"session=tok-$1\"; echo \"__Host-session=h-$1\"",
        );
        let bytes = runner(5_000).run(&ok, &["abc".to_owned()]).expect("token");
        assert_eq!(bytes.as_slice(), b"session=tok-abc\n__Host-session=h-abc\n");
    }

    #[test]
    fn spec_bcookie_003_helper_timeout() {
        let dir = tempfile::tempdir().expect("dir");
        let slow = script(dir.path(), "slow", "exec sleep 30");
        let started = clock::os::now();
        assert_eq!(runner(300).run(&slow, &[]).err(), Some(RunFault::Timeout));
        assert!(clock::os::now() - started < Duration::from_secs(5));
        let lingering = script(dir.path(), "lingering", "echo tok; exec >&-; exec sleep 30");
        assert_eq!(
            runner(300).run(&lingering, &[]).err(),
            Some(RunFault::Timeout)
        );
    }

    #[test]
    fn spec_bcookie_003_helper_timeout_stops_its_children() {
        let dir = tempfile::tempdir().expect("dir");
        let marker = dir.path().join("child");
        let body = format!("sleep 30 & echo $! > {}; wait", marker.display());
        let parent = script(dir.path(), "parent", &body);
        assert_eq!(runner(500).run(&parent, &[]).err(), Some(RunFault::Timeout));
        let pid: i32 = std::fs::read_to_string(&marker)
            .expect("child pid")
            .trim()
            .parse()
            .expect("pid");
        let deadline = clock::os::now() + Duration::from_secs(5);
        while unsafe { libc::kill(pid, 0) } == 0 && clock::os::now() < deadline {
            clock::os::sleep(Duration::from_millis(20));
        }
        assert_ne!(unsafe { libc::kill(pid, 0) }, 0);
    }

    #[test]
    fn spec_bcookie_003_helper_bad_output() {
        let dir = tempfile::tempdir().expect("dir");
        let failing = script(dir.path(), "failing", "echo tok; exit 2");
        assert_eq!(runner(5_000).run(&failing, &[]).err(), Some(RunFault::Exit));
        let flood = script(
            dir.path(),
            "flood",
            &format!(
                "head -c {} /dev/zero | tr '\\0' a",
                MAX_HELPER_OUTPUT_BYTES + 1
            ),
        );
        assert_eq!(runner(5_000).run(&flood, &[]).err(), Some(RunFault::Output));
        let missing = dir.path().join("absent").to_string_lossy().into_owned();
        assert_eq!(
            runner(5_000).run(&missing, &[]).err(),
            Some(RunFault::Missing)
        );
        let folder = dir.path().to_string_lossy().into_owned();
        assert_eq!(
            runner(5_000).run(&folder, &[]).err(),
            Some(RunFault::Missing)
        );
    }
}
