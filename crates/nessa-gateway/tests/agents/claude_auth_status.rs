use super::*;
use std::collections::BTreeMap;
#[cfg(unix)]
use std::ffi::OsString;
use std::path::PathBuf;

#[test]
fn spec_hostrt_006_answers_measured_on_the_minimum_cli() {
    let bedrock = br#"{"loggedIn":true,"authMethod":"third_party","apiProvider":"bedrock"}"#;
    let vertex = br#"{"loggedIn":true,"authMethod":"third_party","apiProvider":"vertex"}"#;
    let key = br#"{"loggedIn":true,"authMethod":"api_key","apiProvider":"firstParty","apiKeySource":"ANTHROPIC_API_KEY"}"#;
    let none = br#"{"loggedIn":false,"authMethod":"none","apiProvider":"firstParty"}"#;
    assert_eq!(answer(Some(0), bedrock), Ok(true));
    assert_eq!(answer(Some(0), vertex), Ok(true));
    assert_eq!(answer(Some(0), key), Ok(true));
    assert_eq!(answer(Some(1), none), Ok(false));
}

#[test]
fn an_answer_that_disagrees_with_its_exit_or_does_not_parse_is_unanswered() {
    for (code, output) in [
        (Some(0), &br#"{"loggedIn":false}"#[..]),
        (Some(1), br#"{"loggedIn":true}"#),
        (Some(2), br#"{"loggedIn":false}"#),
        (None, br#"{"loggedIn":true}"#),
        (Some(0), b"Logged in"),
        (Some(0), b"{}"),
    ] {
        assert_eq!(
            answer(code, output),
            Err(ProbeFailure::Unanswered),
            "{code:?}"
        );
    }
}

#[test]
fn a_launch_naming_no_program_has_nothing_to_ask() {
    let files = AgentLaunchFiles {
        command: PathBuf::from("/usr/bin/node"),
        paths: Vec::new(),
        environment: BTreeMap::new(),
    };
    assert_eq!(signed_in(&files), Err(ProbeFailure::NothingToAsk));
}

#[cfg(unix)]
fn status_program(body: &str) -> (tempfile::TempDir, AgentLaunchFiles) {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let program = root.path().join("claude");
    std::fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let files = AgentLaunchFiles {
        command: PathBuf::from("/usr/bin/node"),
        paths: Vec::new(),
        environment: BTreeMap::from([
            (
                OsString::from("CLAUDE_CODE_EXECUTABLE"),
                program.into_os_string(),
            ),
            (
                OsString::from("CLAUDE_CODE_USE_BEDROCK"),
                OsString::from("1"),
            ),
        ]),
    };
    (root, files)
}

#[cfg(unix)]
#[test]
fn spec_hostrt_006_the_resolved_program_is_asked_under_the_launch_environment() {
    let (_root, files) = status_program(
        r#"[ "$1 $2 $3" = "auth status --json" ] && [ "$CLAUDE_CODE_USE_BEDROCK" = 1 ] && [ -z "$HOME" ] || exit 9
printf '{"loggedIn":true,"authMethod":"third_party","apiProvider":"bedrock"}'"#,
    );
    assert_eq!(signed_in(&files), Ok(true));
}

#[cfg(unix)]
#[test]
fn a_signed_out_program_is_a_no() {
    let (_root, files) =
        status_program(r#"printf '{"loggedIn":false,"authMethod":"none"}'; exit 1"#);
    assert_eq!(signed_in(&files), Ok(false));
}

#[test]
fn spec_hostrt_010_the_agent_names_a_third_party_provider_itself() {
    let bedrock = br#"{"loggedIn":true,"authMethod":"third_party","apiProvider":"bedrock"}"#;
    let vertex = br#"{"loggedIn":true,"authMethod":"third_party","apiProvider":"vertex"}"#;
    let key = br#"{"loggedIn":true,"authMethod":"api_key","apiProvider":"firstParty"}"#;
    let none = br#"{"loggedIn":false,"authMethod":"none","apiProvider":"firstParty"}"#;
    assert_eq!(provider_answer(Some(0), bedrock), Ok(true));
    assert_eq!(provider_answer(Some(0), vertex), Ok(true));
    assert_eq!(provider_answer(Some(0), key), Ok(false));
    assert_eq!(provider_answer(Some(1), none), Ok(false));
    for (code, output) in [
        (Some(0), &br#"{"loggedIn":true}"#[..]),
        (None, bedrock),
        (Some(2), bedrock),
        (Some(0), b"third_party"),
    ] {
        assert_eq!(
            provider_answer(code, output),
            Err(ProbeFailure::Unanswered),
            "{code:?}"
        );
    }
}
