use super::*;
use nessa_conversation::application::{ExactVersion, SavedStart};
use std::path::PathBuf;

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
