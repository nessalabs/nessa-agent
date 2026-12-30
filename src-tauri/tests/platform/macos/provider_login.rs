use super::*;
#[test]
fn spec_hostrt_010_the_shell_line_is_escaped_for_the_applescript_string() {
    let sign_in = crate::provider_authentication::checked(
        crate::provider_authentication::Provider(nessa_types::agents::AgentId::CODEX),
        &crate::provider_authentication::SignInCommand {
            program: "/opt/bin/codex".to_owned(),
            args: vec!["login".to_owned()],
            environment: vec![crate::provider_authentication::sign_in::SignInVariable {
                name: "CODEX_HOME".to_owned(),
                value: r#"/Users/me/a "b" it's/codex"#.to_owned(),
            }],
        },
    )
    .unwrap();
    assert!(MacosProviderLogin.available());
    assert_eq!(
        script(&sign_in),
        r#"tell application "Terminal"
activate
do script "env CODEX_HOME='/Users/me/a \"b\" it'\\''s/codex' 'codex' 'login'"
end tell"#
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
