use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use nessa_messages::{Library, Refused, Which};
use nessa_messages_apple::OnThisMac;
use nessa_messages_helper::{ByHelper, LONGEST};
use nessa_product_values::TimeLimit;

#[test]
fn spec_messages_015_the_helper_answers_as_reading_in_the_server_does() {
    let home = tempfile::tempdir().unwrap();
    let program = env!("CARGO_BIN_EXE_nessa-messages").into();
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
    let stuck = written("stuck", "exec /bin/sleep 600");
    let why = failure(&stuck, Duration::from_millis(200));
    assert!(why.contains("took too long"), "{why}");
}
