//! What Codex's own sign-in conventions are.
//!
//! Nothing here reads the developer's own home directory or credentials. What
//! makes a file a sign-in is shared and tested in `credentials.rs`; what is
//! tested here is the part that is Codex's own, and that is a set of names
//! Nessa does not get to choose.

use super::*;

#[test]
fn the_file_asked_about_is_the_one_codex_writes_a_chatgpt_login_into() {
    // Codex has no keychain item: an API key and the tokens from a ChatGPT
    // login both land in this one file, which is why asking about it is the
    // whole of the question this machine can answer about Codex on disk.
    assert_eq!(CREDENTIALS_FILE, "auth.json");
}

#[test]
fn the_path_is_taken_from_codexs_own_variable_before_its_default() {
    // Resolved from this process's environment, which the test does not change.
    // What is asserted is the shape of the answer: a path under whichever of
    // the two locations applies, ending in the file Codex writes.
    if let Some(path) = credentials_path() {
        assert!(path.ends_with(CREDENTIALS_FILE), "{}", path.display());
        let directory = path.parent().unwrap();
        match std::env::var("CODEX_HOME") {
            Ok(home) => assert_eq!(directory, std::path::Path::new(&home)),
            Err(_) => assert!(directory.ends_with(".codex"), "{}", directory.display()),
        }
    }
}

#[cfg(unix)]
#[test]
fn status_answers_are_returned_after_the_restricted_process_group_is_gone() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("status.sh");
    for (code, expected) in [
        (0, Ok(true)),
        (1, Ok(false)),
        (2, Err(ProbeFailure::Unanswered)),
    ] {
        std::fs::write(&script, format!("exit {code}\n")).unwrap();
        assert_eq!(
            sign_in_status(Path::new("/bin/sh"), &script, &BTreeMap::new()),
            expected
        );
    }
}

#[test]
fn spec_hostrt_013_a_selected_custom_provider_answers_without_asking_codex() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("config.toml"),
        "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"CORP_KEY\"\n",
    )
    .unwrap();
    let launch = |key: Option<&str>| AgentLaunchFiles {
        command: root.path().join("no-such-node"),
        paths: vec![root.path().join("no-such-adapter.js")],
        environment: [("CODEX_HOME", root.path().to_str().unwrap())]
            .into_iter()
            .chain(key.map(|key| ("CORP_KEY", key)))
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
    };
    assert_eq!(sign_in(Some(&launch(Some("secret")))), Ok(true));
    assert_eq!(sign_in(Some(&launch(None))), Ok(false));
}
