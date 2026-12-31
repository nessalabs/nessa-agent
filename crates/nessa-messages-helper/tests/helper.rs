use std::{
    env,
    path::{Path, PathBuf},
    time::Duration,
};

use nessa_messages::{Library, Refused, Which};
use nessa_messages_apple::OnThisMac;
use nessa_messages_helper::{helper_beside, ByHelper, LONGEST};
use nessa_product_values::TimeLimit;

const AS_NESSA: &str = "NESSA_MESSAGES_TEST_RUNS_AS_NESSA";

#[cfg(unix)]
fn copied_by_another_program(from: &Path, to: &Path) {
    let copied = std::process::Command::new("cp").args([from, to]).status();
    assert!(copied.unwrap().success());
}

#[cfg(unix)]
fn runs_as_nessa(test: &str) {
    let folder = tempfile::tempdir().unwrap();
    let server = folder.path().join("nessa");
    let beside = helper_beside(&server);
    std::fs::create_dir_all(beside.parent().unwrap()).unwrap();
    copied_by_another_program(env!("CARGO_BIN_EXE_nessa-messages").as_ref(), &beside);
    copied_by_another_program(&env::current_exe().unwrap(), &server);
    let ran = std::process::Command::new(&server)
        .args(["--exact", test, "--nocapture"])
        .env(AS_NESSA, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let why = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{said}{why}");
    assert!(said.contains("1 passed"), "{said}{why}");
}

#[cfg(unix)]
#[test]
fn spec_messages_015_the_helper_answers_as_reading_in_the_server_does() {
    if env::var_os(AS_NESSA).is_none() {
        return runs_as_nessa("spec_messages_015_the_helper_answers_as_reading_in_the_server_does");
    }
    let home = tempfile::tempdir().unwrap();
    let program = helper_beside(&env::current_exe().unwrap());
    let helper = ByHelper::new(program, home.path().into(), LONGEST);
    let itself = OnThisMac::new(home.path().into());
    assert!(matches!(helper.missing(), Ok(Some(_))));
    assert_eq!(helper.missing(), itself.missing());
    assert_eq!(helper.people("mia", 5), itself.people("mia", 5));
    assert_eq!(helper.chats(true, 5), itself.chats(true, 5));
    let which = Which {
        most: 5,
        ..Which::default()
    };
    assert_eq!(helper.messages(&which), itself.messages(&which));
}

#[test]
fn spec_messages_015_a_helper_that_never_answers_is_told_before_the_call_is_given_up() {
    assert!(LONGEST < TimeLimit::Ordinary.of(&serde_json::Value::Null));
}

#[cfg(unix)]
#[test]
fn spec_messages_017_the_helper_says_whether_it_may_read() {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};

    let home = tempfile::tempdir().unwrap();
    let may_read = || {
        Command::new(env!("CARGO_BIN_EXE_nessa-messages"))
            .arg("--may-read")
            .env_clear()
            .env("HOME", home.path())
            .status()
            .unwrap()
            .success()
    };
    let access = || OnThisMac::new(home.path().into()).missing();
    let refused = |access| access == Ok(Some(nessa_messages::Missing::FullDiskAccess));
    assert_eq!(may_read(), !refused(access()));
    let folder = home.path().join("Library/Messages");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("chat.db"), "").unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(may_read(), !refused(access()));
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn spec_messages_019_the_helper_refuses_a_program_that_is_not_nessa() {
    let why = failure(Path::new(env!("CARGO_BIN_EXE_nessa-messages")), LONGEST);
    assert!(why.contains("only Nessa may ask"), "{why}");
}

fn failure(program: &Path, longest: Duration) -> String {
    let helper = ByHelper::new(program.into(), PathBuf::from("/"), longest);
    match helper.missing() {
        Err(Refused::Failed(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn spec_messages_015_a_helper_that_is_gone_is_a_failure_and_not_a_missing_right() {
    let why = failure(Path::new("/nowhere/helper"), LONGEST);
    assert!(why.contains("/nowhere/helper"), "{why}");
}

#[cfg(unix)]
#[test]
fn spec_messages_015_a_helper_that_breaks_or_never_answers_is_a_failure_that_says_why() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let folder = tempfile::tempdir().unwrap();
    let written = |name: &str, script: &str| {
        let path = folder.path().join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    };
    let broken = written("broken", "echo no room >&2; exit 3");
    let why = failure(&broken, LONGEST);
    assert!(why.contains("no room"), "{why}");
    for script in [
        "exec /bin/sleep 600",
        "cat >/dev/null; exec >&- 2>&-; exec /bin/sleep 600",
    ] {
        let stuck = written("stuck", script);
        let why = failure(&stuck, Duration::from_millis(200));
        assert!(why.contains("took too long"), "{why}");
    }
}
