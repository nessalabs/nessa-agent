use super::*;
use std::collections::BTreeMap;
use std::ffi::OsString;

#[test]
fn spec_kirosi_001_signed_in() {
    assert_eq!(answer(Some(0), br#"{"account":{"email":"a@b"}}"#), Ok(true));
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
    let files = AgentLaunchFiles {
        command: script,
        paths: Vec::new(),
        environment: BTreeMap::from([(OsString::from("KIRO_PROBE"), OsString::from("asked"))]),
    };
    (root, files)
}

#[cfg(unix)]
#[test]
fn spec_kirosi_001_signed_in_through_the_launch() {
    let (_root, files) = status_script(
        r#"[ "$1 $2 $3" = "whoami --format json" ] && [ "$KIRO_PROBE" = asked ] && [ -z "$HOME" ] || exit 9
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

#[cfg(unix)]
#[test]
fn spec_kirosi_001_failed_through_the_launch() {
    let (_root, files) = status_script("echo 'error: Read-only file system' >&2; exit 1");
    assert_eq!(sign_in(&files), Err(ProbeFailure::Unanswered));
}

#[test]
fn login_folder_is_kiros_data_folder_under_the_launch_home() {
    let environment = BTreeMap::from([
        (OsString::from("HOME"), OsString::from("/home/person")),
        (
            OsString::from("XDG_DATA_HOME"),
            OsString::from("/data/person"),
        ),
    ]);
    let folder = login_folder(&environment).unwrap();
    if cfg!(target_os = "macos") {
        assert_eq!(
            folder,
            PathBuf::from("/home/person/Library/Application Support/kiro-cli")
        );
    } else {
        assert_eq!(folder, PathBuf::from("/data/person/kiro-cli"));
    }
}

#[test]
fn login_folder_needs_an_absolute_home() {
    assert_eq!(login_folder(&BTreeMap::new()), None);
    let relative = BTreeMap::from([(OsString::from("HOME"), OsString::from("person"))]);
    assert_eq!(login_folder(&relative), None);
}

#[test]
fn an_own_login_is_registered_for_exactly_the_agents_whose_descriptor_runs_on_one() {
    for agent in nessa_protocol::agents::AgentId::ALL {
        let runs_on_one = agent
            .descriptor()
            .launch
            .api_key
            .as_ref()
            .is_some_and(|launch| launch.own_sign_in);
        assert_eq!(
            super::super::own_sign_in(*agent).is_some(),
            runs_on_one,
            "{}",
            agent.name()
        );
    }
}
