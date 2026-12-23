use super::*;
use std::collections::BTreeMap;
#[cfg(unix)]
use std::ffi::OsString;
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

#[test]
fn spec_kirosi_001_signed_in() {
    assert_eq!(answer(Some(0), br#"{"account":{"email":"a@b"}}"#), Ok(true));
}

#[test]
fn spec_kirosi_001_signed_in_on_3_x() {
    let reply = b"{\"accountType\":\"IamIdentityCenter\",\"email\":\"a@b\"}\nProfile:\n  Name: work\n  Region: us-east-1\n";
    assert_eq!(answer(Some(0), reply), Ok(true));
    assert_eq!(
        answer(Some(0), br#"{"accountType":"BuilderId","email":"a@b"}"#),
        Ok(true)
    );
}

#[test]
fn spec_kirosi_001_signed_out() {
    assert_eq!(answer(Some(1), br#"{"account":null}"#), Ok(false));
}

#[test]
fn spec_kirosi_001_failed() {
    for (code, output) in [
        (Some(1), &b""[..]),
        (Some(1), br#"{"account":{"email":"a@b"}}"#),
        (Some(0), br#"{"account":null}"#),
        (Some(2), br#"{"account":null}"#),
        (None, br#"{"account":null}"#),
        (Some(1), br#"{"accountType":"BuilderId"}"#),
        (Some(0), br#"{"accountType":""}"#),
        (Some(0), br#"{"accountType":null}"#),
        (Some(0), br#"{"accountType":"  "}"#),
        (Some(0), br#"{"account":null,"accountType":"BuilderId"}"#),
        (Some(1), br#"{"account":null,"accountType":"BuilderId"}"#),
    ] {
        assert_eq!(
            answer(code, output),
            Err(ProbeFailure::Unanswered),
            "{code:?}"
        );
    }
}

#[test]
fn spec_kirosi_001_malformed() {
    for output in [
        &b"Not logged in"[..],
        b"null",
        b"[]",
        br#"{"user":null}"#,
        br#"{"account":null"#,
        b"Profile:\n  Name: work\n",
        b"\n[1,2]\n{\"account\":{}}\n",
    ] {
        assert_eq!(answer(Some(1), output), Err(ProbeFailure::Unanswered));
        assert_eq!(answer(Some(0), output), Err(ProbeFailure::Unanswered));
    }
}

#[test]
fn spec_kirosi_001_missing_program() {
    let files = AgentLaunchFiles {
        command: PathBuf::from("/nonexistent/kiro-cli"),
        paths: Vec::new(),
        environment: BTreeMap::new(),
    };
    assert_eq!(sign_in(&files), Err(ProbeFailure::NothingToAsk));
}

#[cfg(unix)]
fn status_script(body: &str) -> (tempfile::TempDir, AgentLaunchFiles) {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("kiro-cli");
    std::fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let own_login =
        nessa_sdk::infrastructure::acp::vendors::own_login(nessa_protocol::agents::AgentId::KIRO)
            .expect("Kiro runs on its own login");
    let files = AgentLaunchFiles {
        command: script,
        paths: Vec::new(),
        environment: (own_login.environment)(&BTreeMap::from([(
            OsString::from("KIRO_PROBE"),
            OsString::from("asked"),
        )])),
    };
    (root, files)
}

#[cfg(unix)]
#[test]
fn spec_kirosi_001_signed_in_through_the_launch() {
    let (_root, files) = status_script(
        r#"[ "$1 $2 $3" = "whoami --format json" ] && [ "$KIRO_PROBE" = asked ] && [ -z "$HOME" ] && [ "$KIRO_NO_AUTO_UPDATE" = 1 ] || exit 9
printf '{"account":{"email":"a@b"}}'"#,
    );
    assert_eq!(sign_in(&files), Ok(true));
}

#[cfg(unix)]
#[test]
fn spec_kirosi_001_signed_out_through_the_launch() {
    let (_root, files) = status_script(r#"printf '{"account":null}'; exit 1"#);
    assert_eq!(sign_in(&files), Ok(false));
}

/// A helper Kiro leaves running in a session of its own keeps its output
/// open: once the grace runs out the probe's cleanup is unconfirmed, and it is
/// not waited on.
#[cfg(unix)]
#[test]
fn spec_kirosi_001_held_output() {
    if !std::path::Path::new("/usr/bin/perl").exists() {
        return;
    }
    let (_root, files) = status_script(
        r#"printf '{"account":{"email":"a@b"}}'
/usr/bin/perl -MPOSIX -e 'POSIX::setsid(); sleep 4' &
/bin/sleep 1"#,
    );
    let started = nessa_timer::clock::os::now();
    let answer = sign_in(&files);
    let took = nessa_timer::clock::os::now() - started;
    assert!(took < Duration::from_secs(4), "{took:?}");
    assert_eq!(answer, Err(ProbeFailure::CleanupUnconfirmed));
}

#[cfg(unix)]
#[test]
fn spec_kirosi_001_failed_through_the_launch() {
    let (_root, files) = status_script("echo 'error: Read-only file system' >&2; exit 1");
    assert_eq!(sign_in(&files), Err(ProbeFailure::Unanswered));
}

#[test]
fn an_own_login_is_registered_for_exactly_the_agents_whose_descriptor_runs_on_one() {
    for agent in nessa_types::agents::vendors::ids() {
        let runs_on_one = nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .launch
            .api_key
            .as_ref()
            .is_some_and(|launch| launch.own_sign_in)
            && cfg!(unix);
        assert_eq!(
            super::super::own_sign_in(agent).is_some(),
            runs_on_one,
            "{}",
            agent.name()
        );
    }
}
