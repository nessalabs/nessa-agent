use std::path::PathBuf;
use std::sync::Arc;

use nessa_data::local::rusqlite::{params, Connection};
use nessa_definitions::application::{
    By, ChangeProblem, Definitions, Done, FileProblem, KeptTurn, Loaded, Numbers, Outcome, Save,
    StartProblem, Turn, TurnsAsked, Used, MAX_DEFINITIONS,
};
use nessa_definitions::domain::{
    DefinitionId, Exact, Files, Kind, Look, Name, Owner, Piece, Refusal, Runs, Says, SkillRef,
    AGENT_FILE, MAX_VERSIONS, SKILL_FILE,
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
        definitions: Definitions::new(Arc::new(store.clone()), Arc::new(store), Arc::new(policy)),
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

fn pieces(files: &Files) -> Vec<Piece> {
    let files = files.iter();
    files
        .map(|(path, text)| Piece {
            path: path.into(),
            text: Some(text.into()),
            start: 0,
            end: 0,
        })
        .collect()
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
            pieces: pieces(&files),
            base: None,
            says: Says::default(),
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
    let lead = agent("lead");
    let one = text(&lead, "model: before\n", "x");
    kept.save_with(&lead, "2", 0, one).await.unwrap();
    raw.execute_batch("UPDATE versions SET files = replace(files, 'before', 'after')")
        .unwrap();
    let dana = owner("dana");
    let list = kept.definitions.list(&dana, Kind::Agent, None, 5);
    assert_eq!(list.await.unwrap().rows[0].runs, None);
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
            "INSERT INTO definitions VALUES ('acme', 'dana', 'agent', ?1, 1, 1, 1, 0, NULL)",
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

fn asked(text: &str) -> SkillRef {
    SkillRef::read(text).unwrap()
}

fn exact(name: &str, version: u32) -> Exact {
    Exact {
        name: Name::new(name).unwrap(),
        version,
    }
}

async fn with_a_reviewer() -> Kept {
    let kept = kept();
    for name in ["review", "write"] {
        kept.save(&skill(name), &format!("{name} 1"), 0, "one")
            .await
            .unwrap();
        kept.save(&skill(name), &format!("{name} 2"), 1, "two")
            .await
            .unwrap();
    }
    let files = text(
        &agent("reviewer"),
        "skills:\n  - review@2\n  - write\n",
        "Look twice",
    );
    let saved = kept.save_with(&agent("reviewer"), "agent", 0, files).await;
    saved.unwrap();
    kept
}

#[tokio::test]
async fn spec_defs_012_no_version_means_the_one_in_use_then() {
    let kept = with_a_reviewer().await;
    let dana = owner("dana");
    let start = || async {
        let wanted = asked("reviewer");
        let chosen = kept.definitions.choose(&dana, Some(&wanted), &[]).await;
        chosen.unwrap()
    };
    let before = start().await;
    assert_eq!(before.agent.as_ref().unwrap().0, exact("reviewer", 1));
    assert_eq!(before.skills, [exact("review", 2), exact("write", 1)]);
    let (write, use_two) = (skill("write"), by("use 2"));
    let moved = kept.definitions.use_version(&dana, &write, &use_two, 2, 1);
    moved.await.unwrap();
    assert_eq!(
        start().await.skills,
        [exact("review", 2), exact("write", 2)]
    );
    let told = kept.definitions.told(&dana, None, &before.skills).await;
    assert!(told.unwrap().contains("- write: About one"));
}

#[tokio::test]
async fn spec_defs_012_a_skill_asked_for_wins_over_the_agents_own() {
    let kept = with_a_reviewer().await;
    let (dana, reviewer) = (owner("dana"), asked("reviewer"));
    let skills = [asked("review@1")];
    let chosen = kept.definitions.choose(&dana, Some(&reviewer), &skills);
    let chosen = chosen.await.unwrap();
    assert_eq!(chosen.skills, [exact("write", 1), exact("review", 1)]);
    let agent = chosen.agent.map(|(agent, _)| agent);
    let told = kept.definitions.told(&dana, agent.as_ref(), &chosen.skills);
    let told = told.await.unwrap();
    assert_eq!(
        told,
        "Look twice\n\n\
         Skills are written instructions for one kind of task. When a task matches one of these, \
         read it with the Nessa load_skill tool before you start, and work the way it says:\n\
         - write: About one\n\
         - review: About one\n",
        "other words here start every such chat's program anew, without what it knew"
    );
}

#[tokio::test]
async fn spec_defs_013_what_is_put_away_or_missing_starts_nothing() {
    let kept = with_a_reviewer().await;
    let dana = owner("dana");
    let refused = |person: Owner, name: &'static str| {
        let definitions = kept.definitions.clone();
        async move {
            let skills = [asked(name)];
            definitions
                .choose(&person, None, &skills)
                .await
                .unwrap_err()
        }
    };
    assert_eq!(
        refused(dana.clone(), "review@3").await,
        StartProblem::NotFound
    );
    assert_eq!(
        refused(dana.clone(), "nothing").await,
        StartProblem::NotFound
    );
    assert_eq!(
        refused(owner("eve"), "review").await,
        StartProblem::NotFound
    );
    let (away, review) = (by("away"), skill("review"));
    let away = kept.definitions.put_away(&dana, &review, &away, true);
    away.await.unwrap();
    assert_eq!(
        refused(dana.clone(), "review").await,
        StartProblem::NotFound
    );
    let told = kept
        .definitions
        .told(&dana, None, &[exact("review", 1)])
        .await;
    assert!(told.is_ok(), "a chat already started keeps it");
}

#[tokio::test]
async fn spec_defs_014_a_skill_is_read_in_its_version_with_its_other_files_named() {
    let kept = kept();
    let dana = owner("dana");
    let files = |body: &str| {
        let main = text(&skill("review"), "", body);
        let main = main.get(SKILL_FILE).unwrap().to_owned();
        Files::new([
            (SKILL_FILE.to_owned(), main),
            ("notes/more.md".into(), format!("More {body}")),
        ])
        .unwrap()
    };
    kept.save_with(&skill("review"), "1", 0, files("one"))
        .await
        .unwrap();
    kept.save_with(&skill("review"), "2", 1, files("two"))
        .await
        .unwrap();
    let load = |version, path| {
        let definitions = kept.definitions.clone();
        let dana = dana.clone();
        async move {
            definitions
                .load(&dana, &exact("review", version), path, 0)
                .await
                .unwrap()
        }
    };
    let Loaded::File { part, others } = load(1, SKILL_FILE).await else {
        panic!("no instructions")
    };
    assert!(part.text.ends_with("one\n"));
    assert_eq!(others, ["notes/more.md"]);
    let Loaded::File { part, .. } = load(2, "notes/more.md").await else {
        panic!("no second file")
    };
    assert_eq!(part.text, "More two");
    let missing = load(1, "../secret").await;
    assert_eq!(
        missing,
        Loaded::NoSuchFile(vec![SKILL_FILE.into(), "notes/more.md".into()])
    );
}

fn turn(chat: &str, turn: &str, outcome: Outcome) -> Turn {
    Turn {
        chat: chat.into(),
        turn: turn.into(),
        ended_at_ms: 1_000,
        duration_ms: 20,
        outcome,
        error: (outcome == Outcome::Failed).then(|| "output_limit".into()),
        model: Some("claude-sonnet-5-6".into()),
        input_tokens: (outcome != Outcome::Stopped).then_some(100),
        output_tokens: (outcome != Outcome::Stopped).then_some(10),
        tool_calls: 3,
        tool_failures: 1,
        tool_denials: 1,
    }
}

async fn with_turns() -> Kept {
    let kept = with_a_reviewer().await;
    let dana = owner("dana");
    let used = |version| Used {
        agent: Some(exact("reviewer", 1)),
        skills: vec![exact("review", version)],
    };
    let turns = [
        ("a", "1", Outcome::Finished, 1),
        ("a", "2", Outcome::Failed, 1),
        ("b", "1", Outcome::Stopped, 2),
        ("a", "1", Outcome::Failed, 1),
    ];
    let review = exact("review", 1);
    for _ in 0..2 {
        kept.definitions.loaded("a", "1", &review).await.unwrap();
    }
    for (chat, id, outcome, version) in turns {
        let ended = kept
            .definitions
            .ended(&dana, used(version), turn(chat, id, outcome));
        ended.await.unwrap();
    }
    kept
}

#[tokio::test]
async fn spec_defs_017_each_version_has_its_own_sums_and_a_turn_counts_once() {
    let kept = opened(with_turns().await.folder);
    let dana = owner("dana");
    let (review, write, reviewer) = (skill("review"), skill("write"), agent("reviewer"));
    let page = kept.definitions.numbers(&dana, &review, None, 10);
    let page = page.await.unwrap().unwrap();
    let first = Numbers {
        version: 1,
        turns: 2,
        finished: 1,
        stopped: 0,
        failed: 1,
        turns_loaded: 1,
        duration_ms: 40,
        turns_with_tokens: 2,
        input_tokens: 200,
        output_tokens: 20,
        tool_calls: 6,
        tool_failures: 2,
        tool_denials: 2,
        last_at_ms: 1_000,
    };
    let second = Numbers {
        version: 2,
        turns: 1,
        stopped: 1,
        duration_ms: 20,
        tool_calls: 3,
        tool_failures: 1,
        tool_denials: 1,
        last_at_ms: 1_000,
        ..Numbers::default()
    };
    assert_eq!(page.rows, [second, first.clone()]);
    let older = kept.definitions.numbers(&dana, &review, Some(2), 10);
    assert_eq!(older.await.unwrap().unwrap().rows, [first]);
    let agents = kept.definitions.numbers(&dana, &reviewer, None, 10);
    let agents = agents.await.unwrap().unwrap().rows;
    assert_eq!((agents[0].turns, agents[0].turns_loaded), (3, 0));
    let unused = kept.definitions.numbers(&dana, &write, None, 10);
    assert!(unused.await.unwrap().unwrap().rows.is_empty());
    let eve = owner("eve");
    let eves = kept.definitions.numbers(&eve, &review, None, 10);
    assert!(eves.await.unwrap().is_none());
}

#[tokio::test]
async fn spec_defs_017_turns_come_newest_first_in_pages_and_by_version() {
    let kept = with_turns().await;
    let dana = owner("dana");
    let list = |version, before, most| {
        let asked = TurnsAsked {
            version,
            before,
            most,
        };
        let (definitions, dana) = (kept.definitions.clone(), dana.clone());
        async move {
            definitions
                .turns(&dana, &skill("review"), asked)
                .await
                .unwrap()
                .unwrap()
        }
    };
    let said = |rows: &[KeptTurn]| {
        let said = rows
            .iter()
            .map(|kept| (kept.turn.chat.clone(), kept.turn.turn.clone(), kept.loads));
        said.collect::<Vec<_>>()
    };
    let page = list(None, None, 2).await;
    assert!(page.more);
    assert_eq!(
        said(&page.rows),
        [("b".into(), "1".into(), 0), ("a".into(), "2".into(), 0)]
    );
    assert_eq!(page.rows[1].turn, turn("a", "2", Outcome::Failed));
    let page = list(None, Some(page.rows[1].number), 2).await;
    assert!(!page.more);
    assert_eq!(said(&page.rows), [("a".into(), "1".into(), 2)]);
    let page = list(Some(2), None, 10).await;
    assert_eq!(said(&page.rows), [("b".into(), "1".into(), 0)]);
}

#[tokio::test]
async fn spec_defs_017_a_store_from_before_the_numbers_opens_and_keeps_what_it_had() {
    let kept = with_a_reviewer().await;
    let raw = Connection::open(file(&kept.folder)).unwrap();
    raw.execute_batch(
        "DROP TABLE turn_uses; DROP TABLE turns; DROP TABLE skill_loads;
         ALTER TABLE definitions DROP COLUMN look;
         ALTER TABLE changes DROP COLUMN was_look; ALTER TABLE changes DROP COLUMN look;
         ALTER TABLE changes DROP COLUMN came_from;
         PRAGMA user_version = 1;",
    )
    .unwrap();
    drop(raw);
    let folder = kept.folder;
    drop(kept.definitions);
    let kept = opened(folder);
    assert_eq!(kept.body(&skill("review"), Some(2)).await, "two");
    let dana = owner("dana");
    let ended = kept.definitions.ended(
        &dana,
        Used {
            agent: None,
            skills: vec![exact("review", 2)],
        },
        turn("a", "1", Outcome::Finished),
    );
    ended.await.unwrap();
}

#[tokio::test]
async fn spec_defs_013_a_text_over_the_limit_is_not_told() {
    let kept = kept();
    let dana = owner("dana");
    let about = "語".repeat(1_024);
    let mut skills = Vec::new();
    for n in 0..32 {
        let name = format!("long-{n}");
        let header = format!("---\nname: {name}\ndescription: {about}\n---\nb\n");
        let files = Files::new([(SKILL_FILE.to_owned(), header)]).unwrap();
        let saved = kept.save_with(&skill(&name), &name, 0, files).await;
        saved.unwrap();
        skills.push(exact(&name, 1));
    }
    let told = kept.definitions.told(&dana, None, &skills).await;
    assert_eq!(told, Err(StartProblem::TooMuch));
    let told = kept.definitions.told(&dana, None, &skills[..31]).await;
    assert!(told.is_ok());
}

#[tokio::test]
async fn spec_defs_020_a_store_from_before_the_looks_opens_and_keeps_what_it_had() {
    let kept = with_a_reviewer().await;
    let raw = Connection::open(file(&kept.folder)).unwrap();
    raw.execute_batch(
        "ALTER TABLE definitions DROP COLUMN look;
         ALTER TABLE changes DROP COLUMN was_look; ALTER TABLE changes DROP COLUMN look;
         ALTER TABLE changes DROP COLUMN came_from;
         PRAGMA user_version = 2;",
    )
    .unwrap();
    drop(raw);
    let folder = kept.folder;
    drop(kept.definitions);
    let kept = opened(folder);
    assert_eq!(kept.body(&skill("review"), Some(2)).await, "two");
    let look = Look::new("coral", "book").unwrap();
    let (dana, review, by) = (owner("dana"), skill("review"), by("look"));
    let set = kept.definitions.set_look(&dana, &review, &by, look);
    set.await.unwrap();
}

#[tokio::test]
async fn spec_defs_020_a_look_makes_no_version_and_leaves_a_record() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    let set = |request: &'static str, color: &'static str| {
        let (kept, dana, review) = (&kept, &dana, &review);
        async move {
            let look = Look::new(color, "book").unwrap();
            let by = by(request);
            kept.definitions.set_look(dana, review, &by, look).await
        }
    };
    assert_eq!(set("0", "coral").await, Err(ChangeProblem::NotFound));
    kept.save(&review, "1", 0, "one").await.unwrap();
    let first = set("2", "coral").await.unwrap();
    assert_eq!((first.version, first.versions.latest()), (1, 1));
    set("3", "teal").await.unwrap();
    assert_eq!(set("2", "coral").await.unwrap(), first);
    assert_eq!(set("2", "teal").await, Err(ChangeProblem::RequestReused));
    kept.save(&review, "4", 1, "two").await.unwrap();
    let fifth = by("5");
    let used = kept.definitions.use_version(&dana, &review, &fifth, 2, 1);
    used.await.unwrap();
    let sixth = by("6");
    let away = kept.definitions.put_away(&dana, &review, &sixth, true);
    away.await.unwrap();
    let refused = set("7", "sky").await;
    assert_eq!(refused, Err(ChangeProblem::Refused(Refusal::Archived)));
    let list = kept.definitions.list(&dana, Kind::Skill, None, 5);
    let look = list.await.unwrap().rows[0].look.clone();
    assert_eq!(look, Look::new("teal", "book"));

    let raw = Connection::open(file(&kept.folder)).unwrap();
    let mut statement = raw
        .prepare("SELECT was_look, look FROM changes WHERE asked = 'look' ORDER BY number")
        .unwrap();
    let noted = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    let noted: Vec<(Option<String>, String)> = noted.unwrap().map(Result::unwrap).collect();
    let coral = || "coral book".to_owned();
    assert_eq!(
        noted,
        [(None, coral()), (Some(coral()), "teal book".to_owned())]
    );
}

#[tokio::test]
async fn spec_defs_018_a_long_file_is_changed_from_the_version_it_was_read_in() {
    let kept = kept();
    let (dana, review) = (owner("dana"), skill("review"));
    let long = "x".repeat(200_000);
    let text = format!("---\nname: review\ndescription: d\n---\n{long}one\n");
    let whole = Files::new([(SKILL_FILE.to_owned(), text)]).unwrap();
    kept.save_with(&review, "1", 0, whole).await.unwrap();
    kept.save(&review, "2", 1, "two").await.unwrap();
    let read = kept.definitions.read(&dana, &review, Some(1)).await;
    let before = read.unwrap().saved.files.get(SKILL_FILE).unwrap().len();
    let save = |base| Save {
        pieces: vec![Piece {
            path: SKILL_FILE.into(),
            text: Some("three".into()),
            start: before - 4,
            end: 1,
        }],
        base,
        says: Says {
            description: Some("Long".into()),
            runs: None,
        },
        note: String::new(),
        seen_latest: 2,
    };
    let third = by("3");
    let refused = kept.definitions.save(&dana, &review, &third, save(Some(9)));
    let missing = Err(ChangeProblem::Refused(Refusal::NoSuchVersion));
    assert_eq!(refused.await, missing);
    let fourth = by("4");
    let refused = kept.definitions.save(&dana, &review, &fourth, save(None));
    assert!(matches!(refused.await, Err(ChangeProblem::Invalid(_))));
    let fifth = by("5");
    let saved = kept.definitions.save(&dana, &review, &fifth, save(Some(1)));
    assert_eq!(saved.await.unwrap().version, 3);
    assert_eq!(kept.body(&review, Some(3)).await, format!("{long}three"));
    let read = kept.definitions.read(&dana, &review, Some(3)).await;
    assert_eq!(read.unwrap().description, "Long");

    let part = |from| {
        let read = kept
            .definitions
            .read_file(&dana, &review, 3, SKILL_FILE, from, 50_000);
        async move { read.await.unwrap() }
    };
    let (mut text, mut from) = (String::new(), Some(0));
    while let Some(at) = from {
        let read = part(at).await;
        text.push_str(&read.part.text);
        from = read.part.next;
    }
    assert_eq!(text.lines().last(), Some(format!("{long}three").as_str()));
    let missing = kept.definitions.read_file(&dana, &review, 3, "no.md", 0, 9);
    assert_eq!(missing.await, Err(FileProblem::NoSuchFile));
    let missing = kept.definitions.read_file(&dana, &review, 4, "no.md", 0, 9);
    let version = ChangeProblem::Refused(Refusal::NoSuchVersion);
    assert_eq!(missing.await, Err(FileProblem::Version(version)));
    let other = skill("other");
    let missing = kept.definitions.read_file(&dana, &other, 1, "no.md", 0, 9);
    let version = ChangeProblem::NotFound;
    assert_eq!(missing.await, Err(FileProblem::Version(version)));
}

#[tokio::test]
async fn spec_defs_019_the_list_says_what_runs_and_how_often() {
    let kept = with_a_reviewer().await;
    let dana = owner("dana");
    for name in ["1", "2"] {
        let used = Used {
            agent: Some(exact("reviewer", 1)),
            skills: vec![exact("review", 2)],
        };
        let ended = kept
            .definitions
            .ended(&dana, used, turn("a", name, Outcome::Finished));
        ended.await.unwrap();
    }
    let listed = |kind| kept.definitions.list(&dana, kind, None, 9);
    let agent = listed(Kind::Agent).await.unwrap().rows.remove(0);
    let read = kept.definitions.read(&dana, &agent.id, None).await.unwrap();
    assert_eq!((agent.turns, &agent.runs), (2, &read.runs));
    assert!(!agent.runs.unwrap().skills.is_empty());
    let skills = listed(Kind::Skill).await.unwrap().rows;
    let review = skills.iter().find(|one| one.id == skill("review")).unwrap();
    assert_eq!((review.turns, &review.runs), (2, &None::<Runs>));
}
