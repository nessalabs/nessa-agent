use super::*;
use std::fs;

fn process(home: &std::path::Path) -> BTreeMap<OsString, OsString> {
    BTreeMap::from([(OsString::from("HOME"), home.as_os_str().to_owned())])
}

fn settings(home: &std::path::Path, text: &str) {
    let folder = home.join(".claude");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("settings.json"), text).unwrap();
}

#[test]
fn spec_hostrt_027_a_model_variable_in_settings_env_is_a_note_never_a_refusal() {
    let home = tempfile::tempdir().unwrap();
    settings(
        home.path(),
        r#"{"env":{"ANTHROPIC_MODEL":"some-model","OTHER":"x"}}"#,
    );
    assert_eq!(
        runtime_notes(AgentId::CLAUDE, &process(home.path()), &[]),
        [RuntimeNote {
            kind: RuntimeNoteKind::ModelInSettings,
            names: vec!["ANTHROPIC_MODEL".to_owned()],
        }]
    );
    settings(home.path(), r#"{"env":{"OTHER":"x"}}"#);
    assert!(runtime_notes(AgentId::CLAUDE, &process(home.path()), &[]).is_empty());
}

#[test]
fn spec_hostrt_030_shell_only_credentials_are_named_unless_settings_env_sets_them() {
    let home = tempfile::tempdir().unwrap();
    let shell = [
        "AWS_ACCESS_KEY_ID".to_owned(),
        "AWS_SECRET_ACCESS_KEY".to_owned(),
    ];
    assert_eq!(
        runtime_notes(AgentId::CLAUDE, &process(home.path()), &shell),
        [RuntimeNote {
            kind: RuntimeNoteKind::CredentialsInShell,
            names: shell.to_vec(),
        }]
    );
    settings(
        home.path(),
        r#"{"env":{"AWS_ACCESS_KEY_ID":"a","AWS_SECRET_ACCESS_KEY":"b"}}"#,
    );
    assert!(runtime_notes(AgentId::CLAUDE, &process(home.path()), &shell).is_empty());
    settings(home.path(), r#"{"env":{"AWS_ACCESS_KEY_ID":"a"}}"#);
    assert_eq!(
        runtime_notes(AgentId::CLAUDE, &process(home.path()), &shell),
        [RuntimeNote {
            kind: RuntimeNoteKind::CredentialsInShell,
            names: vec!["AWS_SECRET_ACCESS_KEY".to_owned()],
        }]
    );
}

#[test]
fn spec_hostrt_030_a_note_carries_names_and_never_values() {
    let home = tempfile::tempdir().unwrap();
    settings(
        home.path(),
        r#"{"env":{"ANTHROPIC_MODEL":"secret-model-value"}}"#,
    );
    let notes = runtime_notes(
        AgentId::CLAUDE,
        &process(home.path()),
        &["AWS_SESSION_TOKEN".to_owned()],
    );
    assert!(!format!("{notes:?}").contains("secret-model-value"));
    assert_eq!(notes.len(), 2);
}
