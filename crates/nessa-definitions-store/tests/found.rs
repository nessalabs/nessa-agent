use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_data::local::rusqlite::Connection;
use nessa_definitions::application::{
    AddFound, By, ChangeProblem, Definitions, Done, Elsewhere, Found, FoundPage, Lying, NotRead,
    Places, Standing,
};
use nessa_definitions::domain::{
    DefinitionId, Kind, Name, Owner, Place, Refusal, Source, Why, AGENT_FILE, SKILL_FILE,
};
use nessa_definitions_store::{CedarDefinitionPolicy, SqlDefinitions};
use tempfile::TempDir;

#[derive(Default)]
struct Elsewheres {
    lying: Mutex<BTreeMap<Place, Result<Lying, NotRead>>>,
    unread: Vec<Source>,
}

#[async_trait]
impl Elsewhere for Elsewheres {
    async fn places(&self) -> Places {
        Places {
            found: self.lying.lock().unwrap().keys().rev().cloned().collect(),
            unread: self.unread.clone(),
            ..Places::default()
        }
    }

    async fn read(&self, place: &Place) -> Result<Lying, NotRead> {
        let lying = self.lying.lock().unwrap();
        lying.get(place).cloned().unwrap_or(Err(NotRead::Gone))
    }
}

struct Desk {
    folder: TempDir,
    definitions: Arc<Definitions>,
    elsewhere: Elsewheres,
}

fn file(folder: &TempDir) -> PathBuf {
    folder.path().join("private/definitions.sqlite3")
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&folder.path().join("private")).unwrap();
    let store = SqlDefinitions::open(&file(&folder)).unwrap();
    let policy = CedarDefinitionPolicy::new().unwrap();
    Desk {
        definitions: Definitions::new(Arc::new(store.clone()), Arc::new(store), Arc::new(policy)),
        folder,
        elsewhere: Elsewheres::default(),
    }
}

fn dana() -> Owner {
    Owner {
        organization: "acme".into(),
        person: "dana".into(),
    }
}

fn at(id: &str) -> Place {
    Place::read(id).unwrap()
}

fn named(place: &Place, name: &str) -> DefinitionId {
    DefinitionId {
        kind: place.kind,
        name: Name::new(name).unwrap(),
    }
}

impl Desk {
    fn lay(&self, id: &str, text: &str) {
        let place = at(id);
        let file = match place.kind {
            Kind::Agent => AGENT_FILE,
            Kind::Skill => SKILL_FILE,
        };
        let lying = Lying {
            files: vec![(file.into(), text.into())],
            left_out: 1,
        };
        self.elsewhere
            .lying
            .lock()
            .unwrap()
            .insert(place, Ok(lying));
    }

    fn skill(&self, id: &str, name: &str, body: &str) {
        self.lay(
            id,
            &format!("---\nname: {name}\ndescription: d\n---\n{body}\n"),
        );
    }

    async fn page(&self, after: Option<&str>, most: usize) -> FoundPage {
        let (owner, after) = (dana(), after.map(at));
        let page = self
            .definitions
            .found(&owner, &self.elsewhere, after.as_ref(), most);
        page.await.unwrap()
    }

    async fn add(
        &self,
        request: &str,
        id: &str,
        name: &str,
        seen_latest: u32,
    ) -> Result<Done, ChangeProblem> {
        let place = at(id);
        let by = By {
            who: "dana".into(),
            request: request.into(),
        };
        let asked = AddFound {
            place: place.clone(),
            note: "From Claude".into(),
            seen_latest,
        };
        let id = named(&place, name);
        self.definitions
            .add_found(&dana(), &self.elsewhere, &id, &by, asked)
            .await
    }

    async fn standing(&self, id: &str) -> (Standing, u32) {
        let page = self.page(None, 100).await.page;
        let one = page.rows.into_iter().find(|one| one.place == at(id));
        let usable = one.unwrap().read.unwrap();
        (usable.standing, usable.latest)
    }
}

fn ids(rows: &[Found]) -> Vec<String> {
    rows.iter().map(|one| one.place.written()).collect()
}

const AGENT: &str = "---\nname: Lead\ndescription: Leads\nskills: review\n---\nGo.\n";

#[tokio::test]
async fn spec_defs_021_what_lies_there_is_listed_in_pages_with_how_it_stands() {
    let mut desk = desk();
    desk.elsewhere.unread = vec![Source::named("codex").unwrap()];
    desk.skill("claude/skill/review", "review", "one");
    desk.skill("shared/skill/review", "review", "two");
    desk.lay("claude/agent/lead.md", AGENT);
    desk.lay("claude/skill/broken", "no header");
    let gone = at("claude/skill/gone");
    let odd = at("codex/skill/odd");
    {
        let mut lying = desk.elsewhere.lying.lock().unwrap();
        lying.insert(gone, Err(NotRead::Gone));
        lying.insert(odd.clone(), Err(NotRead::Unreadable));
    }
    let first = desk.page(None, 2).await;
    assert_eq!(
        ids(&first.page.rows),
        ["claude/agent/lead.md", "claude/skill/broken"]
    );
    assert_eq!(
        (first.page.more, &first.unread[..]),
        (true, &[Source::named("codex").unwrap()][..])
    );
    let lead = first.page.rows[0].read.as_ref().unwrap();
    assert_eq!(lead.needs[0].name.as_str(), "review");
    assert_eq!((lead.standing, lead.left_out), (Standing::New, 1));
    let why = first.page.rows[1].read.as_ref().unwrap_err();
    assert_eq!(why.why, Why::Unreadable);
    let rest = desk.page(Some("claude/skill/broken"), 9).await.page;
    assert_eq!(
        ids(&rest.rows),
        [
            "claude/skill/review",
            "codex/skill/odd",
            "shared/skill/review"
        ]
    );
    assert!(!rest.more);
    assert!(rest.rows[1].read.is_err());

    desk.add("1", "claude/skill/review", "review", 0)
        .await
        .unwrap();
    assert_eq!(
        desk.standing("claude/skill/review").await,
        (Standing::Same, 1)
    );
    assert_eq!(
        desk.standing("shared/skill/review").await,
        (Standing::Changed, 1)
    );
    let lead = desk.page(None, 1).await.page.rows.remove(0).read.unwrap();
    assert!(lead.needs.is_empty());
}

#[tokio::test]
async fn spec_defs_022_what_was_changed_there_becomes_the_next_version() {
    let desk = desk();
    let review = "claude/skill/review";
    desk.skill(review, "review", "one");
    let first = desk.add("1", review, "review", 0).await.unwrap();
    assert_eq!((first.version, first.versions.in_use()), (1, 1));
    desk.skill(review, "review", "two");
    assert_eq!(desk.standing(review).await, (Standing::Changed, 1));
    let stale = desk.add("2", review, "review", 0).await;
    assert!(matches!(stale, Err(ChangeProblem::Refused(_))));
    let second = desk.add("3", review, "review", 1).await.unwrap();
    assert_eq!((second.version, second.versions.in_use()), (2, 1));
    desk.skill(review, "review", "one");
    assert_eq!(desk.standing(review).await, (Standing::Same, 2));
}

#[tokio::test]
async fn spec_defs_022_a_repeat_is_answered_also_when_the_file_is_gone() {
    let desk = desk();
    let review = "codex/skill/review";
    desk.skill(review, "review", "one");
    let first = desk.add("1", review, "review", 0).await.unwrap();
    desk.elsewhere.lying.lock().unwrap().clear();
    assert_eq!(desk.add("1", review, "review", 0).await.unwrap(), first);
    let other = desk.add("1", review, "review", 1).await;
    assert_eq!(other, Err(ChangeProblem::RequestReused));
    let gone = desk.add("2", review, "review", 1).await;
    assert_eq!(gone, Err(ChangeProblem::NotFound));
    let raw = Connection::open(file(&desk.folder)).unwrap();
    let noted: Vec<(String, String)> = raw
        .prepare("SELECT asked, came_from FROM changes")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(noted, [("add_found".to_owned(), review.to_owned())]);
}

#[tokio::test]
async fn spec_defs_022_what_cannot_be_used_is_not_added() {
    let desk = desk();
    let lead = "claude/agent/lead.md";
    desk.lay(lead, AGENT);
    let refused = desk.add("1", lead, "lead", 0).await;
    assert_eq!(refused, Err(ChangeProblem::SkillNotFound));
    let why = |refused: Result<Done, ChangeProblem>| match refused {
        Err(ChangeProblem::Invalid(why)) => why.why,
        other => panic!("{other:?}"),
    };
    assert_eq!(why(desk.add("2", lead, "other", 0).await), Why::OtherName);
    desk.lay("claude/skill/broken", "no header");
    let refused = desk.add("3", "claude/skill/broken", "broken", 0).await;
    assert_eq!(why(refused), Why::Unreadable);
    desk.skill("shared/skill/review", "review", "one");
    desk.add("5", "shared/skill/review", "review", 0)
        .await
        .unwrap();
    let (owner, review) = (dana(), named(&at("shared/skill/review"), "review"));
    let by = By {
        who: "dana".into(),
        request: "6".into(),
    };
    let away = desk.definitions.put_away(&owner, &review, &by, true);
    away.await.unwrap();
    let rows = desk.page(None, 9).await.page.rows;
    assert!(rows[2].read.as_ref().unwrap().archived);
    desk.skill("shared/skill/review", "review", "two");
    let refused = desk.add("7", "shared/skill/review", "review", 1).await;
    assert_eq!(refused, Err(ChangeProblem::Refused(Refusal::Archived)));
    let odd = at("codex/skill/odd");
    let unreadable = Err(NotRead::Unreadable);
    desk.elsewhere.lying.lock().unwrap().insert(odd, unreadable);
    let refused = desk.add("4", "codex/skill/odd", "odd", 0).await;
    assert_eq!(why(refused), Why::Unreadable);
    let owner = dana();
    let page = desk.definitions.list(&owner, Kind::Agent, None, 9);
    assert!(page.await.unwrap().rows.is_empty());
}
