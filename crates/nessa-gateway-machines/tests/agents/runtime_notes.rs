use super::*;
use std::fs;

fn process(home: &std::path::Path) -> BTreeMap<OsString, OsString> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    BTreeMap::from([(OsString::from(variable), home.as_os_str().to_owned())])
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
fn spec_hostrt_030_an_agent_is_told_only_about_its_own_credentials() {
    let home = tempfile::tempdir().unwrap();
    let shell = ["AWS_ACCESS_KEY_ID".to_owned(), "OPENAI_API_KEY".to_owned()];
    assert_eq!(
        runtime_notes(AgentId::CLAUDE, &process(home.path()), &shell),
        [RuntimeNote {
            kind: RuntimeNoteKind::CredentialsInShell,
            names: vec!["AWS_ACCESS_KEY_ID".to_owned()],
        }]
    );
    assert!(runtime_notes(AgentId::KIRO, &process(home.path()), &shell).is_empty());
}

#[test]
fn spec_hostrt_030_a_credential_the_launch_passes_on_is_not_a_note() {
    let home = tempfile::tempdir().unwrap();
    let shell = ["AWS_ACCESS_KEY_ID".to_owned()];
    let mut launch = process(home.path());
    launch.insert("AWS_ACCESS_KEY_ID".into(), "from-the-gateway".into());
    assert!(runtime_notes(AgentId::CLAUDE, &launch, &shell).is_empty());
}

#[test]
fn spec_hostrt_030_every_credential_an_agent_reads_from_the_shell_fits_one_note() {
    let home = tempfile::tempdir().unwrap();
    for agent in nessa_types::agents::vendors::ids() {
        let request = CaptureRequest::for_agents([agent]);
        let shell: Vec<String> = nessa_types::agents::vendors::descriptors()
            .flat_map(|descriptor| {
                let declared = descriptor
                    .launch
                    .shell_environment
                    .iter()
                    .map(|each| each.name);
                declared.chain(descriptor.launch.login_variables.iter().copied())
            })
            .filter(|name| request.role(name) == Some(ShellVariableRole::Credential))
            .map(str::to_owned)
            .collect();
        for note in runtime_notes(agent, &process(home.path()), &shell) {
            assert!(note.names.iter().all(|name| name.len() <= 64));
            assert!(
                note.names.len() <= nessa_protocol::agents::MAX_RUNTIME_NOTE_NAMES,
                "{} names {} credentials",
                agent.name(),
                note.names.len()
            );
        }
    }
}
