use std::path::PathBuf;

use super::*;
use nessa_conversation::application::{ExactVersion, SavedStart};
use nessa_definitions::domain::Source;

fn started(skills: &[&str]) -> ToldStart {
    let skills = skills.iter().map(|name| ExactVersion {
        name: (*name).into(),
        version: 1,
    });
    ToldStart {
        start: SavedStart {
            organization: "org".into(),
            person: "person".into(),
            agent: None,
            skills: skills.collect(),
        },
        text: String::new(),
    }
}

#[tokio::test]
async fn spec_defs_014_only_a_chat_with_skills_has_the_tool() {
    let server = |name: &str| StdioMcpServer {
        name: name.into(),
        command: PathBuf::from("/nessa"),
        args: Vec::new(),
    };
    let all = McpServerList::fixed(vec![server(SERVER_NAME), server("nessa-bookmarks")]);
    let session = SessionId::new("00000000-0000-4000-8000-000000000001").unwrap();
    for (saved, there) in [
        (None, false),
        (Some(started(&[])), false),
        (Some(started(&["review"])), true),
    ] {
        let given = servers(all.clone(), saved.as_ref());
        for list in [given.clone(), given.opened_for(Some(&session)).await] {
            let names: Vec<_> = list.current().iter().map(|one| one.name.clone()).collect();
            assert_eq!(names.contains(&SERVER_NAME.to_owned()), there, "{saved:?}");
            assert!(names.contains(&"nessa-bookmarks".to_owned()));
        }
    }
}

fn folder(folders: &AgentFolders, source: &str) -> Option<PathBuf> {
    folders.folder(Source::named(source)?).cloned()
}

#[test]
fn spec_defs_021_the_folders_are_the_ones_the_agent_programs_use() {
    let set = |pairs: &[(&str, &str)]| {
        let pairs = pairs.iter();
        let process = pairs.map(|(key, value)| (key.into(), value.into()));
        AgentFolders::of(
            Some("/home/dana".into()),
            &process.collect(),
            account_folder,
        )
    };
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let plain = set(&[(home, "/home/dana")]);
    assert_eq!(
        folder(&plain, "claude"),
        Some(PathBuf::from("/home/dana/.claude"))
    );
    assert_eq!(
        folder(&plain, "codex"),
        Some(PathBuf::from("/home/dana/.codex"))
    );
    assert_eq!(
        folder(&plain, "shared"),
        Some(PathBuf::from("/home/dana/.agents"))
    );
    let moved = set(&[
        (home, "/home/dana"),
        ("CLAUDE_CONFIG_DIR", "/a"),
        ("CODEX_HOME", "/b"),
    ]);
    assert_eq!(folder(&moved, "claude"), Some(PathBuf::from("/a")));
    assert_eq!(folder(&moved, "codex"), Some(PathBuf::from("/b")));
}

#[test]
fn spec_defs_025_the_record_is_the_one_the_installer_writes() {
    let home = Some(PathBuf::from("/home/dana"));
    let record = |state: Option<&str>| {
        let state = state.map(|state| ("XDG_STATE_HOME".into(), state.into()));
        let process = state.into_iter().collect();
        let folders = AgentFolders::of(home.clone(), &process, account_folder);
        folders.record().cloned()
    };
    let plain = Some(PathBuf::from("/home/dana/.agents/.skill-lock.json"));
    assert_eq!(record(None), plain);
    assert_eq!(record(Some("")), plain);
    assert_eq!(
        record(Some("/state")),
        Some(PathBuf::from("/state/skills/.skill-lock.json"))
    );
}
