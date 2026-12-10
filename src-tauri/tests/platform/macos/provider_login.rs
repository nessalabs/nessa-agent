use super::*;
#[test]
fn spec_hostrt_010_the_shell_line_is_escaped_for_the_applescript_string() {
    let sign_in = crate::provider_authentication::checked(
        crate::provider_authentication::Provider(nessa_types::agents::AgentId::CLAUDE),
        &crate::provider_authentication::SignInCommand {
            program: r#"/Users/me/a "b" \c/claude"#.to_owned(),
            args: vec!["auth".to_owned(), "login".to_owned()],
            environment: Vec::new(),
        },
    )
    .unwrap();
    assert!(MacosProviderLogin.available());
    assert_eq!(
        script(&sign_in),
        "tell application \"Terminal\"\nactivate\ndo script \"'/Users/me/a \\\"b\\\" \\\\c/claude' 'auth' 'login'\"\nend tell"
    );
}

#[test]
fn login_allows_a_delayed_consent_response() {
    let mut child = std::process::Command::new("/usr/bin/python3")
        .args(["-c", "import time; time.sleep(11)"])
        .spawn()
        .unwrap();
    assert_eq!(wait_for_login(&mut child, LOGIN_TIMEOUT), Ok(()));
}

#[test]
fn login_deadline_kills_and_reaps_a_stalled_launcher() {
    let mut child = std::process::Command::new("/usr/bin/python3")
        .args(["-c", "import time; time.sleep(60)"])
        .spawn()
        .unwrap();
    assert_eq!(
        wait_for_login(&mut child, Duration::from_millis(20)),
        Err(LoginFailure::LaunchFailed)
    );
    assert!(child.try_wait().unwrap().is_some());
}
