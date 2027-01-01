use std::fs;
use std::path::Path;

use nessa_definitions::application::{Elsewhere, Lying, NotRead, Places};
use nessa_definitions::domain::{
    Files, Place, Source, Why, AGENT_FILE, MAX_FILES, MAX_FILES_BYTES, MAX_FILE_BYTES, SKILL_FILE,
};
use nessa_definitions_folders::AgentFolders;
use tempfile::TempDir;

fn put(folder: &TempDir, path: &str, text: impl AsRef<[u8]>) {
    let at = folder.path().join(path);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
}

fn folders(folder: &TempDir) -> AgentFolders {
    AgentFolders::new(Source::all().map(|source| (source, folder.path().join(source.as_str()))))
}

async fn ids(folders: &AgentFolders) -> Vec<String> {
    let found = folders.places().await.found;
    found.iter().map(Place::written).collect()
}

async fn read(folders: &AgentFolders, id: &str) -> Result<Lying, NotRead> {
    folders.read(&Place::read(id).unwrap()).await
}

#[tokio::test]
async fn spec_defs_021_only_agents_and_skills_of_the_folders_are_found() {
    let folder = tempfile::tempdir().unwrap();
    for path in [
        "claude/agents/a.md",
        "claude/agents/team/b.md",
        "claude/agents/notes.txt",
        "claude/agents/.hidden.md",
        "claude/skills/one/SKILL.md",
        "claude/skills/empty/notes.md",
        "claude/skills/loose.md",
        "claude/settings.json",
        "codex/agents/c.toml",
        "codex/agents/c.md",
        "codex/skills/.system/built-in/SKILL.md",
        "shared/skills/two/SKILL.md",
        "shared/agents/d.md",
    ] {
        put(&folder, path, "x");
    }
    let folders = folders(&folder);
    assert_eq!(
        ids(&folders).await,
        [
            "claude/agent/a.md",
            "claude/agent/team/b.md",
            "claude/skill/one",
            "codex/agent/c.toml",
            "shared/skill/two",
        ]
    );
    for outside in [
        "claude/skill/../../codex/agents",
        "claude/agent/../settings.json",
        "claude/agent/notes.txt",
        "claude/skill/empty",
    ] {
        assert_eq!(
            read(&folders, outside).await,
            Err(NotRead::Gone),
            "{outside}"
        );
    }
    let nothing = AgentFolders::default().places().await;
    assert!(nothing.found.is_empty() && nothing.unread.is_empty());
}

#[tokio::test]
async fn spec_defs_021_a_skill_is_read_with_its_text_files() {
    let folder = tempfile::tempdir().unwrap();
    put(&folder, "claude/skills/one/SKILL.md", "main");
    put(&folder, "claude/skills/one/notes/more.md", "語");
    put(&folder, "claude/skills/one/picture.png", [0x89, 0x50, 0, 1]);
    put(&folder, "claude/skills/one/latin.txt", [b'a', 0xe9]);
    put(&folder, "claude/skills/one/.git/config", "x");
    put(&folder, "claude/skills/one/.env.example", "x");
    put(&folder, "claude/agents/a.md", "agent");
    let folders = folders(&folder);
    let lying = read(&folders, "claude/skill/one").await.unwrap();
    let text = |path: &str, text: &str| (path.to_owned(), text.to_owned());
    assert_eq!(
        lying,
        Lying {
            files: vec![text(SKILL_FILE, "main"), text("notes/more.md", "語")],
            left_out: 3,
        }
    );
    let lying = read(&folders, "claude/agent/a.md").await.unwrap();
    assert_eq!(lying.files, [text(AGENT_FILE, "agent")]);
}

#[tokio::test]
async fn spec_defs_021_what_is_too_much_is_read_no_further_and_refused() {
    let folder = tempfile::tempdir().unwrap();
    let most = "語".repeat(MAX_FILE_BYTES / 3);
    put(
        &folder,
        "claude/skills/long/SKILL.md",
        format!("{most}語語"),
    );
    for number in 0..MAX_FILES + 9 {
        put(&folder, &format!("claude/skills/many/{number:03}.md"), "x");
    }
    put(&folder, "claude/skills/many/SKILL.md", "x");
    for number in 0..9 {
        put(&folder, &format!("claude/skills/heavy/{number}.md"), &most);
    }
    put(&folder, "claude/skills/heavy/SKILL.md", "x");
    for number in 0..18 {
        let mut picture = vec![b'x'; MAX_FILE_BYTES];
        picture[9_000] = 0;
        put(
            &folder,
            &format!("claude/skills/pictures/{number}.png"),
            picture,
        );
    }
    put(&folder, "claude/skills/pictures/SKILL.md", "x");
    for number in 0..2_001 {
        put(&folder, &format!("claude/skills/crowd/{number}.png"), [0]);
    }
    put(&folder, "claude/skills/crowd/SKILL.md", "x");
    let folders = folders(&folder);
    for id in ["claude/skill/pictures", "claude/skill/crowd"] {
        assert_eq!(read(&folders, id).await, Err(NotRead::TooMuch), "{id}");
    }
    for (name, why) in [
        ("long", Why::TooLarge),
        ("many", Why::TooMany),
        ("heavy", Why::TooLarge),
    ] {
        let lying = read(&folders, &format!("claude/skill/{name}"))
            .await
            .unwrap();
        let bytes: usize = lying.files.iter().map(|(_, text)| text.len()).sum();
        assert!(bytes <= MAX_FILES_BYTES + MAX_FILE_BYTES);
        assert_eq!(Files::new(lying.files).unwrap_err().why, why, "{name}");
    }
}

#[cfg(unix)]
fn link(folder: &TempDir, to: &str, from: &str) {
    let from = folder.path().join(from);
    fs::create_dir_all(from.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(folder.path().join(Path::new(to)), from).unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn spec_defs_021_a_linked_skill_is_found_once_and_leads_nowhere_else() {
    let folder = tempfile::tempdir().unwrap();
    put(&folder, "shared/skills/one/SKILL.md", "main");
    put(&folder, "shared/skills/one/real.md", "real");
    put(&folder, "secret/key", "secret");
    link(
        &folder,
        "shared/skills/one/real.md",
        "shared/skills/one/same.md",
    );
    link(&folder, "secret/key", "shared/skills/one/key.md");
    link(&folder, "secret", "shared/skills/one/folder");
    link(&folder, "shared/skills/one", "claude/skills/linked");
    put(&folder, "elsewhere/SKILL.md", "main");
    link(&folder, "elsewhere/SKILL.md", "codex/skills/dots/SKILL.md");
    put(&folder, "team/b.md", "agent");
    link(&folder, "team", "claude/agents/team");
    let folders = folders(&folder);
    assert_eq!(
        ids(&folders).await,
        [
            "claude/agent/team/b.md",
            "claude/skill/linked",
            "codex/skill/dots"
        ]
    );
    let dots = read(&folders, "codex/skill/dots").await;
    assert_eq!(dots, Err(NotRead::Unreadable));
    let agent = read(&folders, "claude/agent/team/b.md").await.unwrap();
    assert_eq!(agent.files[0].1, "agent");
    let lying = read(&folders, "claude/skill/linked").await.unwrap();
    let paths: Vec<_> = lying.files.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, [SKILL_FILE, "real.md", "same.md"]);
    assert_eq!(lying.left_out, 2);
}

#[tokio::test]
async fn spec_defs_021_a_folder_that_cannot_be_read_is_told() {
    let folder = tempfile::tempdir().unwrap();
    put(&folder, "claude/agents", "a file, not a folder");
    put(&folder, "claude/skills/one/SKILL.md", "main");
    let places = folders(&folder).places().await;
    assert_eq!(places.unread, [Source::named("claude").unwrap()]);
    assert_eq!(places.found.len(), 1);
}

#[tokio::test]
async fn spec_defs_021_what_lies_too_deep_or_is_named_too_long_is_told() {
    let folder = tempfile::tempdir().unwrap();
    put(&folder, "claude/agents/1/2/3/a.md", "x");
    let long = "l".repeat(200);
    put(&folder, &format!("codex/agents/{long}.toml"), "x");
    let folders = folders(&folder);
    let places = folders.places().await;
    assert_eq!((places.found.len(), &places.unread[..]), (2, &[][..]));
    put(&folder, "claude/agents/1/2/3/4/b.md", "x");
    let places = folders.places().await;
    assert_eq!(places.unread, [Source::named("claude").unwrap()]);
    assert_eq!(places.found.len(), 2);
}

fn origins(places: &Places) -> Vec<(String, &str)> {
    let origins = places.origins.iter();
    origins
        .map(|(place, origin)| (place.written(), origin.as_str()))
        .collect()
}

const RECORD: &str = r#"{
  "version": 3,
  "skills": {
    "workers": { "source": "cloudflare/skills", "sourceType": "github", "skillPath": "skills/workers/SKILL.md" },
    "linked": { "source": "https://me:secret@git.example.com/team/skills.git", "sourceType": "git" },
    "mine": { "source": "/home/dana/skills", "sourceType": "local" },
    "copied": { "source": "acme/skills", "sourceType": "github", "installMode": "copy" },
    "Web  Design!": { "source": "acme/design", "sourceType": "github", "installMode": "symlink" },
    "half": { "sourceType": "github" },
    "gone": { "source": "clerk/skills", "sourceType": "github" }
  },
  "dismissed": {}
}"#;

#[cfg(unix)]
#[tokio::test]
async fn spec_defs_025_a_skill_is_told_with_where_its_installer_got_it() {
    let folder = tempfile::tempdir().unwrap();
    for name in [
        "workers",
        "linked",
        "mine",
        "copied",
        "web-design",
        "half",
        "unknown",
    ] {
        put(&folder, &format!("shared/skills/{name}/SKILL.md"), "x");
    }
    put(&folder, "claude/skills/gone/SKILL.md", "x");
    put(&folder, "claude/agents/workers.md", "x");
    link(&folder, "shared/skills/linked", "claude/skills/linked");
    put(&folder, "shared/.skill-lock.json", RECORD);
    let places = folders(&folder).places().await;
    assert_eq!(places.found.len(), 9);
    assert_eq!(
        origins(&places),
        [
            (
                "claude/skill/linked".to_owned(),
                "git.example.com/team/skills"
            ),
            ("shared/skill/web-design".to_owned(), "acme/design"),
            ("shared/skill/workers".to_owned(), "cloudflare/skills"),
        ]
    );
}

#[tokio::test]
async fn spec_defs_025_without_a_readable_record_every_skill_is_still_found() {
    let folder = tempfile::tempdir().unwrap();
    put(&folder, "shared/skills/workers/SKILL.md", "x");
    let record = folder.path().join("shared/.skill-lock.json");
    let too_long = format!("{RECORD}{}", " ".repeat(4 * 1024 * 1024));
    for broken in ["", "[]", "{\"skills\": 1}", too_long.as_str()] {
        fs::write(&record, broken).unwrap();
        let places = folders(&folder).places().await;
        assert_eq!((places.found.len(), origins(&places)), (1, vec![]));
        assert!(places.unread.is_empty());
    }
    fs::write(&record, RECORD).unwrap();
    let places = folders(&folder).places().await;
    assert_eq!(
        origins(&places),
        [("shared/skill/workers".to_owned(), "cloudflare/skills")]
    );
}
