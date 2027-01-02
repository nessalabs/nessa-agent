use super::*;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use tempfile::TempDir;

fn config_with(contents: &[u8]) -> (TempDir, std::path::PathBuf) {
    let config = TempDir::new().unwrap();
    let path = config.path().join("credentials.json");
    std::fs::write(&path, contents).unwrap();
    (config, path)
}

#[test]
fn a_missing_credentials_file_is_a_real_no() {
    let config = TempDir::new().unwrap();
    assert_eq!(
        credentials_file(&config.path().join("credentials.json")),
        Ok(false)
    );
}

#[test]
fn an_empty_credentials_file_is_a_real_no() {
    let (_config, path) = config_with(b"");
    assert_eq!(credentials_file(&path), Ok(false));
}

#[test]
fn an_empty_json_object_is_a_real_no() {
    let (_config, path) = config_with(b"{}");
    assert_eq!(credentials_file(&path), Ok(false));
}

#[test]
fn a_truncated_credentials_file_is_a_real_no() {
    let (_config, path) = config_with(b"{\"foo\": ");
    assert_eq!(credentials_file(&path), Ok(false));
    let (_stray, stray) = config_with(b"\0");
    assert_eq!(credentials_file(&stray), Ok(false));
}

#[test]
fn json_that_is_not_an_object_is_a_real_no() {
    for contents in [
        b"null".as_slice(),
        b"true".as_slice(),
        b"7".as_slice(),
        b"\"token\"".as_slice(),
        b"[{\"anything\": \"here\"}]".as_slice(),
    ] {
        let (_config, path) = config_with(contents);
        assert_eq!(
            credentials_file(&path),
            Ok(false),
            "{} is not a credentials object",
            String::from_utf8_lossy(contents)
        );
    }
}

#[test]
fn any_nonempty_json_object_is_a_yes_without_being_interpreted() {
    let (_config, path) = config_with(b"{\"anything\": \"here\"}");
    assert_eq!(credentials_file(&path), Ok(true));
}

#[test]
fn a_file_too_large_to_be_credentials_is_refused_unread_rather_than_called_a_no() {
    let mut oversized = vec![b' '; MAX_CREDENTIALS_BYTES as usize + 1];
    oversized[0] = b'{';
    let (_config, path) = config_with(&oversized);
    assert_eq!(credentials_file(&path), Err(ProbeFailure::Unanswered));
}

#[cfg(unix)]
mod when_a_tool_will_not_finish {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn a_long_running_process() -> std::process::Child {
        Command::new("/bin/sleep")
            .arg("300")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("/bin/sleep should be present on a Unix host")
    }

    #[test]
    fn the_wait_ends_at_the_deadline_rather_than_at_the_process() {
        let mut child = a_long_running_process();
        let began = Instant::now();
        let status = wait_or_kill(&mut child, Duration::from_millis(100));
        let waited = began.elapsed();
        assert_eq!(status, None, "a process that never answered has no status");
        assert!(
            waited < Duration::from_secs(5),
            "waited {waited:?} on a process that runs for five minutes"
        );
    }

    #[test]
    fn a_process_that_ran_out_of_time_is_killed_and_reaped() {
        let mut child = a_long_running_process();
        let id = child.id();
        assert_eq!(wait_or_kill(&mut child, Duration::from_millis(50)), None);
        let alive = Command::new("/bin/sh")
            .args(["-c", &format!("kill -0 {id}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        assert!(!alive, "process {id} outlived the deadline it was given");
    }

    #[test]
    fn a_tool_that_answers_is_not_waited_on_any_longer_than_it_takes() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "exit 44"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let began = Instant::now();
        let status = wait_or_kill(&mut child, Duration::from_secs(5));
        assert_eq!(status.and_then(|status| status.code()), Some(44));
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "an answer must not wait out the deadline"
        );
    }
}

#[test]
fn a_credentials_file_version_moves_when_the_file_is_rewritten() {
    let (_config, path) = config_with(b"{\"token\":\"a\"}");
    let before = file_version(&path).unwrap();
    std::fs::write(&path, b"{\"token\":\"ab\"}").unwrap();
    assert_ne!(file_version(&path).unwrap(), before);
}

#[test]
fn a_missing_credentials_file_has_no_version() {
    let config = TempDir::new().unwrap();
    assert_eq!(file_version(&config.path().join("credentials.json")), None);
}

#[test]
fn the_keychain_version_is_the_modified_date_attribute_only() {
    let attributes = "keychain: \"/Users/a/Library/Keychains/login.keychain-db\"\nattributes:\n    \"acct\"<blob>=\"a\"\n    \"mdat\"<timedate>=0x3230323631323032  \"20261202081500Z\\000\"\n    \"svce\"<blob>=\"Claude Code-credentials\"\n";
    assert_eq!(
        crate::agents::infrastructure::vendors::keychain::modified_attribute(attributes).as_deref(),
        Some("\"mdat\"<timedate>=0x3230323631323032  \"20261202081500Z\\000\"")
    );
    assert_eq!(
        crate::agents::infrastructure::vendors::keychain::modified_attribute("attributes:\n"),
        None
    );
}

#[cfg(unix)]
#[test]
fn a_status_timeout_kills_and_reaps_its_root_before_reporting_an_unanswered_probe() {
    let mut child = std::process::Command::new("/bin/sleep")
        .arg("20")
        .process_group(0)
        .spawn()
        .unwrap();
    let group = child.id();
    assert_eq!(
        wait_status_group(&mut child, std::time::Duration::from_millis(20)),
        Ok(None)
    );
    assert!(child.try_wait().unwrap().is_some());
    assert_eq!(unsafe { libc::kill(-(group as i32), 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

#[cfg(unix)]
#[test]
fn status_cleanup_removes_descendants_after_root_exit_and_after_timeout() {
    for wait_for_child in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let marker = root.path().join("child-ready");
        let script = if wait_for_child {
            "sleep 20 & echo $! > \"$1\"; wait"
        } else {
            "sleep 20 & echo $! > \"$1\"; exit 0"
        };
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", script, "status-fixture"])
            .arg(&marker)
            .process_group(0)
            .spawn()
            .unwrap();
        let group = child.id();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !marker.exists() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let answer = wait_status_group(&mut child, std::time::Duration::from_millis(30)).unwrap();
        assert_eq!(answer.is_some(), !wait_for_child);
        assert!(child.try_wait().unwrap().is_some());
        assert_eq!(unsafe { libc::kill(-(group as i32), 0) }, -1);
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ESRCH)
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_process_group_rejects_zero_init_and_overflow_values() {
    assert_eq!(valid_process_group(0), None);
    assert_eq!(valid_process_group(1), None);
    assert_eq!(valid_process_group(i32::MAX as u32 + 1), None);
    assert_eq!(valid_process_group(u32::MAX), None);
    assert_eq!(valid_process_group(2), Some(2));
    assert_eq!(valid_process_group(i32::MAX as u32), Some(i32::MAX));
}

#[cfg(unix)]
#[test]
fn wait_status_group_retries_on_eintr_and_returns_exit_status() {
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 7"])
        .process_group(0)
        .spawn()
        .unwrap();
    let mut calls = 0usize;
    let status = wait_status_group_with(&mut child, Duration::from_secs(2), |group| {
        calls += 1;
        if calls <= 2 {
            WaitPoll::Interrupted
        } else {
            poll_waitid(group)
        }
    })
    .unwrap()
    .unwrap();
    assert_eq!(status.code(), Some(7));
    assert!(calls >= 3, "waitid should be retried after EINTR");
}

#[cfg(unix)]
#[test]
fn wait_status_group_kills_and_reaps_process_group_when_waitid_fails() {
    let mut child = std::process::Command::new("/bin/sleep")
        .arg("20")
        .process_group(0)
        .spawn()
        .unwrap();
    let group = child.id();
    let result = wait_status_group_with(&mut child, Duration::from_secs(2), |_| WaitPoll::Failed);
    assert_eq!(result, Err(ProbeFailure::CleanupUnconfirmed));
    assert!(
        child.try_wait().unwrap().is_some(),
        "child must be reaped even when waitid fails"
    );
    assert_eq!(unsafe { libc::kill(-(group as i32), 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}
