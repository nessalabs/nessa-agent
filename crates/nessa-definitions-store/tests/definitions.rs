use std::path::PathBuf;
use std::sync::Arc;

use nessa_data::local::rusqlite::{params, Connection};
use nessa_definitions::application::{By, ChangeProblem, Definitions, Done, Save, MAX_DEFINITIONS};
use nessa_definitions::domain::{
    DefinitionId, Files, Kind, Name, Owner, Refusal, AGENT_FILE, MAX_VERSIONS, SKILL_FILE,
};
use nessa_definitions_store::{CedarDefinitionPolicy, SqlDefinitions};
use tempfile::TempDir;

struct Kept {
    folder: TempDir,
    definitions: Arc<Definitions>,
}

fn file(folder: &TempDir) -> PathBuf {
    folder.path().join("private/definitions.sqlite3")
}

fn opened(folder: TempDir) -> Kept {
    let store = SqlDefinitions::open(&file(&folder)).unwrap();
    let policy = CedarDefinitionPolicy::new().unwrap();
    Kept {
        definitions: Definitions::new(Arc::new(store), Arc::new(policy)),
        folder,
    }
}

fn kept() -> Kept {
    let folder = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&folder.path().join("private")).unwrap();
    opened(folder)
}

fn owner(person: &str) -> Owner {
    Owner {
        organization: "acme".into(),
        person: person.into(),
    }
}

fn by(request: &str) -> By {
    By {
        who: "dana".into(),
        request: request.into(),
    }
}

fn skill(name: &str) -> DefinitionId {
    DefinitionId {
        kind: Kind::Skill,
        name: Name::new(name).unwrap(),
    }
}

fn agent(name: &str) -> DefinitionId {
    DefinitionId {
        kind: Kind::Agent,
        ..skill(name)
    }
}

fn text(id: &DefinitionId, header: &str, body: &str) -> Files {
    let path = match id.kind {
        Kind::Agent => AGENT_FILE,
        Kind::Skill => SKILL_FILE,
    };
    let name = id.name.as_str();
    let text = format!("---\nname: {name}\ndescription: About {body}\n{header}---\n{body}\n");
    Files::new([(path.to_owned(), text)]).unwrap()
}

impl Kept {
    async fn save(
        &self,
        id: &DefinitionId,
        request: &str,
        seen_latest: u32,
        body: &str,
    ) -> Result<Done, ChangeProblem> {
        self.save_with(id, request, seen_latest, text(id, "", body))
            .await
    }

    async fn save_with(
        &self,
        id: &DefinitionId,
        request: &str,
        seen_latest: u32,
        files: Files,
    ) -> Result<Done, ChangeProblem> {
        let save = Save {
            files,
            note: format!("by {request}"),
            seen_latest,
        };
        let owner = owner("dana");
        self.definitions.save(&owner, id, &by(request), save).await
    }

    async fn body(&self, id: &DefinitionId, version: Option<u32>) -> String {
        let read = self.definitions.read(&owner("dana"), id, version).await;
        let files = read.unwrap().saved.files;
        let text = files.get(id.kind.file()).unwrap();
        text.lines().last().unwrap().to_owned()
    }
}

#[tokio::test]
async fn spec_defs_001_a_version_stays_as_it_was_saved_and_outlives_a_restart() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    let done = kept.save(&review, "1", 0, "one").await.unwrap();
    assert_eq!((done.version, done.versions.in_use()), (1, 1));
    let done = kept.save(&review, "2", 1, "two").await.unwrap();
    assert_eq!((done.version, done.versions.in_use()), (2, 1));
    let kept = opened(kept.folder);
    assert_eq!(kept.body(&review, None).await, "one");
    assert_eq!(kept.body(&review, Some(2)).await, "two");
    let page = kept.definitions.versions(&dana, &review, None, 1);
    let page = page.await.unwrap();
    assert!(page.more);
    assert_eq!(
        (page.rows[0].version, page.rows[0].note.as_str()),
        (2, "by 2")
    );
    let page = kept.definitions.versions(&dana, &review, Some(2), 5);
    let page = page.await.unwrap();
    assert!(!page.more);
    assert_eq!(page.rows[0].version, 1);

    let raw = Connection::open(file(&kept.folder)).unwrap();
    assert!(raw.execute("UPDATE versions SET note = 'x'", []).is_err());
    assert!(raw.execute("DELETE FROM versions", []).is_err());
}

#[tokio::test]
async fn spec_defs_001_a_version_changed_on_disk_is_not_served() {
    let kept = kept();
    let review = skill("review");
    kept.save(&review, "1", 0, "one").await.unwrap();
    let raw = Connection::open(file(&kept.folder)).unwrap();
    raw.execute_batch("DROP TRIGGER versions_are_fixed")
        .unwrap();
    raw.execute(
        "UPDATE versions SET files = replace(files, 'one', 'two')",
        [],
    )
    .unwrap();
    let read = kept.definitions.read(&owner("dana"), &review, None).await;
    assert!(matches!(read, Err(ChangeProblem::Unavailable(_))));
}

#[tokio::test]
async fn spec_defs_002_a_save_over_an_older_version_is_refused() {
    let kept = kept();
    let review = skill("review");
    let missing = kept.save(&review, "0", 3, "one").await;
    assert_eq!(missing, Err(ChangeProblem::NotFound));
    kept.save(&review, "1", 0, "one").await.unwrap();
    kept.save(&review, "2", 1, "two").await.unwrap();
    for (request, seen) in [("3", 0), ("4", 1), ("5", 3)] {
        let refused = kept.save(&review, request, seen, "three").await;
        let moved = Refusal::Moved {
            latest: 2,
            in_use: 1,
        };
        assert_eq!(refused, Err(ChangeProblem::Refused(moved)));
    }
}

#[tokio::test]
async fn spec_defs_002_the_same_files_make_no_second_version() {
    let kept = kept();
    let review = skill("review");
    kept.save(&review, "1", 0, "one").await.unwrap();
    let done = kept.save(&review, "2", 1, "one").await.unwrap();
    assert_eq!((done.version, done.versions.latest()), (1, 1));
}

#[tokio::test]
async fn spec_defs_003_the_version_in_use_is_moved_forward_and_back() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    kept.save(&review, "1", 0, "one").await.unwrap();
    kept.save(&review, "2", 1, "two").await.unwrap();
    let to = |request: &'static str, version, seen| {
        let (definitions, dana, review) = (kept.definitions.clone(), dana.clone(), review.clone());
        async move {
            definitions
                .use_version(&dana, &review, &by(request), version, seen)
                .await
        }
    };
    assert_eq!(to("3", 2, 1).await.unwrap().versions.in_use(), 2);
    assert_eq!(kept.body(&review, None).await, "two");
    assert!(to("4", 1, 1).await.is_err());
    assert_eq!(to("5", 1, 2).await.unwrap().versions.in_use(), 1);
    assert_eq!(kept.body(&review, None).await, "one");
    let refused = to("6", 3, 1).await;
    assert_eq!(refused, Err(ChangeProblem::Refused(Refusal::NoSuchVersion)));
}

#[tokio::test]
async fn spec_defs_004_an_archived_one_is_kept_and_takes_no_change() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    kept.save(&review, "1", 0, "one").await.unwrap();
    let put = |request: &'static str, archived| {
        let (definitions, dana, review) = (kept.definitions.clone(), dana.clone(), review.clone());
        async move {
            definitions
                .put_away(&dana, &review, &by(request), archived)
                .await
        }
    };
    assert!(put("2", true).await.unwrap().versions.archived());
    assert_eq!(kept.body(&review, Some(1)).await, "one");
    let refused = kept.save(&review, "3", 1, "two").await;
    assert_eq!(refused, Err(ChangeProblem::Refused(Refusal::Archived)));
    assert!(!put("4", false).await.unwrap().versions.archived());
    assert!(kept.save(&review, "5", 1, "two").await.is_ok());
}

#[tokio::test]
async fn spec_defs_008_a_repeat_is_answered_and_not_made_again() {
    let kept = kept();
    let review = skill("review");
    let first = kept.save(&review, "1", 0, "one").await.unwrap();
    kept.save(&review, "2", 1, "two").await.unwrap();
    assert_eq!(kept.save(&review, "1", 0, "one").await.unwrap(), first);
    let other = kept.save(&review, "1", 0, "three").await;
    assert_eq!(other, Err(ChangeProblem::RequestReused));
    let other = kept.save(&skill("other"), "1", 0, "one").await;
    assert_eq!(other, Err(ChangeProblem::RequestReused));
    let raw = Connection::open(file(&kept.folder)).unwrap();
    let count: i64 = raw
        .query_row("SELECT COUNT(*) FROM versions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2);
}

#[tokio::test]
async fn spec_defs_008_a_repeated_switch_is_answered_and_not_made_again() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    kept.save(&review, "1", 0, "one").await.unwrap();
    kept.save(&review, "2", 1, "two").await.unwrap();
    let (forward, back) = (by("forward"), by("back"));
    let moved = |by, version, seen| {
        let definitions = &kept.definitions;
        definitions.use_version(&dana, &review, by, version, seen)
    };
    let first = moved(&forward, 2, 1).await.unwrap();
    moved(&back, 1, 2).await.unwrap();
    assert_eq!(moved(&forward, 2, 1).await.unwrap(), first);
    assert_eq!(kept.body(&review, None).await, "one");
    let other = moved(&forward, 1, 1).await;
    assert_eq!(other, Err(ChangeProblem::RequestReused));

    let (away, again) = (by("away"), by("again"));
    let put = |by, archived| kept.definitions.put_away(&dana, &review, by, archived);
    let first = put(&away, true).await.unwrap();
    put(&again, false).await.unwrap();
    assert_eq!(put(&away, true).await.unwrap(), first);
    assert!(kept.save(&review, "3", 2, "three").await.is_ok());
}

#[tokio::test]
async fn spec_defs_008_a_change_without_its_record_is_not_made() {
    let kept = kept();
    let review = skill("review");
    kept.save(&review, "1", 0, "one").await.unwrap();
    let raw = Connection::open(file(&kept.folder)).unwrap();
    raw.execute_batch(
        "CREATE TRIGGER no_record BEFORE INSERT ON changes
         BEGIN SELECT RAISE(ABORT, 'full'); END;",
    )
    .unwrap();
    let refused = kept.save(&review, "2", 1, "two").await;
    assert!(matches!(refused, Err(ChangeProblem::Unavailable(_))));
    raw.execute_batch("DROP TRIGGER no_record").unwrap();
    let saved = kept.save(&review, "2", 1, "two").await.unwrap();
    assert_eq!(saved.version, 2);
}

#[tokio::test]
async fn spec_defs_008_the_record_says_who_and_what_was_there() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    kept.save(&review, "1", 0, "one").await.unwrap();
    kept.save(&review, "2", 1, "two").await.unwrap();
    let third = by("3");
    let used = kept.definitions.use_version(&dana, &review, &third, 2, 1);
    used.await.unwrap();
    let raw = Connection::open(file(&kept.folder)).unwrap();
    type Noted = (String, String, i64, Option<i64>, Option<i64>, i64, i64);
    let mut statement = raw
        .prepare(
            "SELECT who, asked, version, was_latest, was_in_use, latest, in_use
             FROM changes ORDER BY number",
        )
        .unwrap();
    let noted: Vec<Noted> = statement
        .query_map(params![], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let who = || "dana".to_owned();
    assert_eq!(
        noted,
        [
            (who(), "save".into(), 1, None, None, 1, 1),
            (who(), "save".into(), 2, Some(1), Some(1), 2, 1),
            (who(), "use".into(), 2, Some(2), Some(1), 2, 2),
        ]
    );
}

#[tokio::test]
async fn spec_defs_009_each_person_has_their_own() {
    let kept = kept();
    let (alex, review) = (owner("alex"), skill("review"));
    kept.save(&review, "1", 0, "one").await.unwrap();
    let read = kept.definitions.read(&alex, &review, None).await;
    assert_eq!(read, Err(ChangeProblem::NotFound));
    let read = kept.definitions.versions(&alex, &review, None, 5);
    assert_eq!(read.await, Err(ChangeProblem::NotFound));
    let list = kept.definitions.list(&alex, Kind::Skill, None, 5);
    assert!(list.await.unwrap().rows.is_empty());
}

#[tokio::test]
async fn spec_defs_010_an_agent_names_only_skills_that_are_there() {
    let kept = kept();
    let (review, lead) = (skill("review"), agent("lead"));
    let with = |skills: &str| text(&lead, &format!("skills: [{skills}]\n"), "Go.");
    let refused = kept.save_with(&lead, "1", 0, with("review")).await;
    assert_eq!(refused, Err(ChangeProblem::SkillNotFound));
    kept.save(&review, "2", 0, "one").await.unwrap();
    let refused = kept.save_with(&lead, "3", 0, with("review@2")).await;
    assert_eq!(refused, Err(ChangeProblem::SkillNotFound));
    kept.save_with(&lead, "4", 0, with("review@1"))
        .await
        .unwrap();
    kept.save(&agent("review"), "5", 0, "Go.").await.unwrap();
}

#[tokio::test]
async fn spec_defs_011_a_long_list_comes_in_pages_by_name() {
    let kept = kept();
    for (at, name) in ["c", "a", "b"].into_iter().enumerate() {
        kept.save(&skill(name), &at.to_string(), 0, name)
            .await
            .unwrap();
    }
    kept.save(&agent("a"), "agent", 0, "Go.").await.unwrap();
    let dana = owner("dana");
    let page = kept
        .definitions
        .list(&dana, Kind::Skill, None, 2)
        .await
        .unwrap();
    let names = page.rows.iter().map(|row| row.id.name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["a", "b"]);
    assert!(page.more);
    assert_eq!(page.rows[1].description, "About b");
    let after = &page.rows[1].id.name;
    let page = kept.definitions.list(&dana, Kind::Skill, Some(after), 2);
    let page = page.await.unwrap();
    assert_eq!((page.rows.len(), page.more), (1, false));
}

#[tokio::test]
async fn spec_defs_011_one_more_than_the_most_is_refused() {
    let kept = kept();
    kept.save(&skill("first"), "1", 0, "one").await.unwrap();
    let raw = Connection::open(file(&kept.folder)).unwrap();
    for number in 1..MAX_DEFINITIONS {
        raw.execute(
            "INSERT INTO definitions VALUES ('acme', 'dana', 'agent', ?1, 1, 1, 1, 0)",
            [format!("a{number}")],
        )
        .unwrap();
    }
    let refused = kept.save(&skill("last"), "2", 0, "one").await;
    assert_eq!(refused, Err(ChangeProblem::TooManyDefinitions));
    assert!(kept.save(&skill("first"), "3", 1, "two").await.is_ok());
}

#[tokio::test]
async fn spec_defs_011_a_thousand_versions_are_kept_and_no_more() {
    let kept = kept();
    let review = skill("review");
    kept.save(&review, "1", 0, "one").await.unwrap();
    let raw = Connection::open(file(&kept.folder)).unwrap();
    raw.execute(
        "INSERT INTO versions SELECT organization, person, kind, name, ?1, description,
         digest, note, files, who, at_ms FROM versions",
        [MAX_VERSIONS],
    )
    .unwrap();
    raw.execute("UPDATE definitions SET latest = ?1", [MAX_VERSIONS])
        .unwrap();
    let refused = kept.save(&review, "2", MAX_VERSIONS, "two").await;
    assert_eq!(refused, Err(ChangeProblem::Refused(Refusal::Full)));
    let same = kept.save(&review, "3", MAX_VERSIONS, "one").await.unwrap();
    assert_eq!(same.version, MAX_VERSIONS);
}
