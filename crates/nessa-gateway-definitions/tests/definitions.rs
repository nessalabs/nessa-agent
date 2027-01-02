use std::sync::Arc;

use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_work::methods::{
    DefinitionsAddFound, DefinitionsConvert, DefinitionsGet, DefinitionsList, DefinitionsListFound,
    DefinitionsListTurns, DefinitionsListVersions, DefinitionsReadFile, DefinitionsSave,
    DefinitionsSetArchived, DefinitionsSetInUse, DefinitionsSetLook,
};
use nessa_data::local::rusqlite::Connection;
use nessa_definitions::application::{
    Admission, Decision, DefinitionPolicyEvaluator, Definitions, Outcome, PolicyUnavailable, Turn,
    Used, MAX_NOTE_CHARACTERS,
};
use nessa_definitions::domain::{
    Exact, Name, Owner, Source, MAX_FILES, MAX_FILE_BYTES, MAX_NAME_BYTES, MAX_ORIGIN_BYTES,
};
use nessa_definitions_folders::AgentFolders;
use nessa_definitions_store::{CedarDefinitionPolicy, SqlDefinitions};
use nessa_gateway_definitions::DefinitionsArea;
use nessa_gateway_frame::testing::{admitted, ask, owner, person, Said};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle};
use nessa_product_values::{Method, SharedRefusal};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};
use tempfile::TempDir;

const FRAME_BYTES: usize = MAX_PAYLOAD_BYTES as usize;

struct Desk {
    folder: TempDir,
    area: Arc<DefinitionsArea>,
    definitions: Arc<Definitions>,
}

fn desk() -> Desk {
    desk_under(Arc::new(CedarDefinitionPolicy::new().unwrap()))
}

fn desk_under(policy: Arc<dyn DefinitionPolicyEvaluator>) -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = SqlDefinitions::open(&private.join("definitions.sqlite3")).unwrap();
    let definitions = Definitions::new(Arc::new(store.clone()), Arc::new(store), policy);
    Desk {
        area: DefinitionsArea::new(Some(definitions.clone()), Arc::new(folders(&folder))),
        definitions,
        folder,
    }
}

fn folders(folder: &TempDir) -> AgentFolders {
    AgentFolders::new(Source::all().map(|source| (source, folder.path().join(source.as_str()))))
}

struct Silent;

impl DefinitionPolicyEvaluator for Silent {
    fn may_use(&self, _: &Owner, _: &str, _: Admission) -> Result<Decision, PolicyUnavailable> {
        Err(PolicyUnavailable)
    }
}

fn dana() -> Caller {
    owner(person("dana", "acme"))
}

fn skill(name: &str, description: &str, body: &str) -> Value {
    let text = format!("---\nname: {name}\ndescription: {description}\n---\n{body}");
    json!([{ "path": "SKILL.md", "text": text }])
}

fn save(name: &str, if_latest: u32, files: &Value) -> Value {
    json!({
        "requestId": format!("{name}-{if_latest}"),
        "kind": "skill",
        "name": name,
        "files": files,
        "note": "n",
        "ifLatest": if_latest,
    })
}

type Decided = (String, String, String, bool, i64);

impl Desk {
    fn file(&self) -> Connection {
        Connection::open(self.folder.path().join("private/definitions.sqlite3")).unwrap()
    }

    fn decisions(&self) -> Vec<Decided> {
        let file = self.file();
        let mut rows = file
            .prepare("SELECT admission, through, call, allowed, times FROM decisions")
            .unwrap();
        let rows = rows.query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        });
        rows.unwrap().collect::<Result<_, _>>().unwrap()
    }

    async fn main_file(&self, name: &str, version: u32) -> String {
        let (mut text, mut from) = (String::new(), Some(json!(0)));
        while let Some(at) = from {
            let asked = json!({ "kind": "skill", "name": name, "version": version, "path": "SKILL.md", "from": at });
            let part = self.ask::<DefinitionsReadFile>(asked).await.unwrap();
            assert!(part.to_string().len() < FRAME_BYTES - 1_024);
            text.push_str(part["text"].as_str().unwrap());
            from = part.get("next").cloned();
        }
        text
    }

    async fn ask<M: Method>(&self, asked: Value) -> Result<Value, Said>
    where
        DefinitionsArea: Handle<M>,
    {
        ask::<M>(&*self.area, &dana(), asked).await
    }
}

#[tokio::test]
async fn spec_defs_003_a_new_version_is_tried_before_it_is_used() {
    let desk = desk();
    let one = skill("plainly", "Writes plainly", "one");
    let two = skill("plainly", "Writes more plainly", "two");
    let first = desk.ask::<DefinitionsSave>(save("plainly", 0, &one)).await;
    let told = json!({ "version": 1, "latest": 1, "inUse": 1, "archived": false });
    assert_eq!(first.unwrap(), told);
    let second = desk.ask::<DefinitionsSave>(save("plainly", 1, &two)).await;
    let told = json!({ "version": 2, "latest": 2, "inUse": 1, "archived": false });
    assert_eq!(second.unwrap(), told);

    let named = json!({ "kind": "skill", "name": "plainly" });
    let read = desk.ask::<DefinitionsGet>(named.clone()).await.unwrap();
    assert_eq!(read["version"]["version"], 1);
    assert_eq!(desk.main_file("plainly", 1).await, one[0]["text"]);
    let asked = json!({ "kind": "skill", "name": "plainly", "version": 2 });
    let read = desk.ask::<DefinitionsGet>(asked).await.unwrap();
    assert_eq!(read["version"]["savedBy"], "dana");
    assert_eq!(desk.main_file("plainly", 2).await, two[0]["text"]);

    let moves = |seen: u32| json!({ "requestId": format!("use-{seen}"), "kind": "skill", "name": "plainly", "version": 2, "ifInUse": seen });
    let stale = desk.ask::<DefinitionsSetInUse>(moves(2)).await;
    assert_eq!(stale.unwrap_err().1, "definition_changed");
    let used = desk.ask::<DefinitionsSetInUse>(moves(1)).await.unwrap();
    assert_eq!(used["inUse"], 2);
    let listed = desk
        .ask::<DefinitionsList>(json!({ "kind": "skill" }))
        .await;
    let listed = listed.unwrap();
    assert_eq!(listed["items"][0]["description"], "Writes more plainly");
    let versions = desk.ask::<DefinitionsListVersions>(named).await.unwrap();
    let numbers = versions["items"].as_array().unwrap().iter();
    let numbers: Vec<_> = numbers.map(|version| version["version"].clone()).collect();
    assert_eq!(
        (numbers, &versions["more"]),
        (vec![json!(2), json!(1)], &json!(false))
    );
}

#[tokio::test]
async fn spec_defs_005_a_refusal_says_which_file_and_field() {
    let desk = desk();
    let files = json!([{ "path": "SKILL.md", "text": "---\nname: plainly\n---\n" }]);
    let refused = desk
        .ask::<DefinitionsSave>(save("plainly", 0, &files))
        .await;
    let (_, code, details) = refused.unwrap_err();
    let why = json!({ "problem": "missing", "file": "SKILL.md", "field": "description" });
    assert_eq!((code, details), ("definition_invalid", Some(why)));

    let long = "é".repeat(400);
    let files = json!([{ "path": long, "text": "" }]);
    let refused = desk
        .ask::<DefinitionsSave>(save("plainly", 0, &files))
        .await;
    let details = refused.unwrap_err().2.unwrap();
    assert_eq!(details["problem"], "path");
    assert_eq!(details["file"].as_str().unwrap().chars().count(), 200);

    let mut noted = save("plainly", 0, &skill("plainly", "d", "b"));
    noted["note"] = json!("n".repeat(501));
    let refused = desk.ask::<DefinitionsSave>(noted).await;
    assert_eq!(refused.unwrap_err().1, "invalid_request");
}

#[tokio::test]
async fn spec_defs_007_a_turned_agent_is_told_field_by_field() {
    let desk = desk();
    let text = "---\nname: Code Reviewer\ndescription: Reads a change\nmodel: opus\ntools: Read, Grep\n---\nRead all of it.\n";
    let asked = |to: &str| json!({ "from": "claude", "to": to, "text": text });
    let turned = desk
        .ask::<DefinitionsConvert>(asked("nessa"))
        .await
        .unwrap();
    let fate = |told: &Value, field: &str| {
        let fields = told["fields"].as_array().unwrap().iter();
        let mut found = fields.filter(|told| told["field"] == field);
        found.next().map(|told| told["fate"].clone())
    };
    assert_eq!(fate(&turned, "name"), Some(json!("changed")));
    assert_eq!(fate(&turned, "description"), Some(json!("same")));
    assert_eq!(fate(&turned, "tools"), Some(json!("kept_aside")));
    let codex = desk
        .ask::<DefinitionsConvert>(asked("codex"))
        .await
        .unwrap();
    assert_eq!(fate(&codex, "tools"), Some(json!("dropped")));

    let agent = json!({
        "requestId": "a",
        "kind": "agent",
        "name": "code-reviewer",
        "files": [{ "path": "AGENT.md", "text": turned["text"] }],
        "ifLatest": 0,
    });
    assert_eq!(
        desk.ask::<DefinitionsSave>(agent).await.unwrap()["version"],
        1
    );

    let many: String = (0..65).map(|n| format!("f{n}: 1\n")).collect();
    let text = format!("---\nname: a\ndescription: b\n{many}---\n");
    let asked = json!({ "from": "claude", "to": "nessa", "text": text });
    let refused = desk.ask::<DefinitionsConvert>(asked).await.unwrap_err();
    assert_eq!(refused.2.unwrap()["problem"], "too_many");
}

#[tokio::test]
async fn spec_defs_009_only_the_person_themselves_is_answered() {
    let desk = desk();
    let dana = PrincipalId::new("dana").unwrap();
    let others = [
        AdmittedAs::Grant {
            receiver: "alex".into(),
            policy_revision: 1,
        },
        AdmittedAs::Share {
            person: "alex".into(),
        },
        AdmittedAs::Visitor {
            person: dana.clone(),
        },
        AdmittedAs::App {
            app: ExtensionAppId::new("notes").unwrap(),
            person: dana.clone(),
            project: None,
        },
    ];
    for other in others {
        let caller = admitted(person("dana", "acme"), other);
        let area = &*desk.area;
        let named = json!({ "kind": "skill", "name": "plainly" });
        let files = skill("plainly", "d", "b");
        let turns = json!({ "from": "claude", "to": "codex", "text": "" });
        let uses = json!({ "requestId": "u", "kind": "skill", "name": "plainly", "version": 1, "ifInUse": 1 });
        let away =
            json!({ "requestId": "z", "kind": "skill", "name": "plainly", "archived": true });
        let file = json!({ "kind": "skill", "name": "plainly", "version": 1, "path": "SKILL.md" });
        let look = json!({ "requestId": "l", "kind": "skill", "name": "plainly", "look": { "color": "coral", "picture": "book" } });
        let found = json!({ "requestId": "f", "id": "claude/skill/plainly", "name": "plainly", "ifLatest": 0 });
        let told = [
            ask::<DefinitionsList>(area, &caller, json!({ "kind": "skill" })).await,
            ask::<DefinitionsGet>(area, &caller, named.clone()).await,
            ask::<DefinitionsListVersions>(area, &caller, named).await,
            ask::<DefinitionsConvert>(area, &caller, turns).await,
            ask::<DefinitionsSave>(area, &caller, save("plainly", 0, &files)).await,
            ask::<DefinitionsSetInUse>(area, &caller, uses).await,
            ask::<DefinitionsSetArchived>(area, &caller, away).await,
            ask::<DefinitionsReadFile>(area, &caller, file).await,
            ask::<DefinitionsSetLook>(area, &caller, look).await,
            ask::<DefinitionsListFound>(area, &caller, json!({})).await,
            ask::<DefinitionsAddFound>(area, &caller, found).await,
        ];
        for told in told {
            assert_eq!(told.unwrap_err().1, "not_allowed");
        }
        let starts = area.may_use(&caller, "sessions.create").await;
        assert_eq!(starts, Err(SharedRefusal::NotAllowed));
    }
    for _ in 0..2 {
        let listed = desk
            .ask::<DefinitionsList>(json!({ "kind": "skill" }))
            .await;
        assert_eq!(listed.unwrap(), json!({ "items": [], "more": false }));
    }
    let kept = desk.decisions();
    assert_eq!(kept.len(), 4 * 12 + 1, "one row for each different answer");
    let of = |admission: &str, call: &str| {
        let mut rows = kept.iter();
        rows.find(|row| row.0 == admission && row.2 == call)
            .cloned()
    };
    let told = |admission: &str, through: &str, call: &str, allowed, times| {
        let texts = [admission, through, call].map(str::to_owned);
        let [admission, through, call] = texts;
        Some((admission, through, call, allowed, times))
    };
    let save = "definitions.save";
    assert_eq!(of("app", save), told("app", "notes", save, false, 1));
    assert_eq!(of("grant", save), told("grant", "alex", save, false, 1));
    let list = "definitions.list";
    assert_eq!(of("owner", list), told("owner", "", list, true, 2));
}

#[tokio::test]
async fn spec_defs_009_nothing_is_shown_when_the_answer_cannot_be_kept() {
    let desk = desk();
    desk.file().execute_batch("DROP TABLE decisions").unwrap();
    let listed = desk
        .ask::<DefinitionsList>(json!({ "kind": "skill" }))
        .await;
    assert_eq!(listed.unwrap_err().1, "unavailable");
}

#[tokio::test]
async fn spec_defs_009_nothing_is_shown_when_the_policy_gives_no_answer() {
    let desk = desk_under(Arc::new(Silent));
    let listed = desk
        .ask::<DefinitionsList>(json!({ "kind": "skill" }))
        .await;
    assert_eq!(listed.unwrap_err().1, "unavailable");
    let files = skill("plainly", "d", "b");
    let saved = desk
        .ask::<DefinitionsSave>(save("plainly", 0, &files))
        .await;
    assert_eq!(saved.unwrap_err().1, "unavailable");
}

#[tokio::test]
async fn spec_defs_011_an_answer_fits_one_frame() {
    let desk = desk();
    let long = "é".repeat(1_000);
    let mut names = Vec::new();
    for n in 0..40 {
        let name = format!("skill-{n:02}");
        let files = skill(&name, &long, "b");
        let saved = desk.ask::<DefinitionsSave>(save(&name, 0, &files)).await;
        saved.unwrap();
        names.push(name);
    }
    let (mut read, mut asked) = (Vec::new(), json!({ "kind": "skill" }));
    let mut pages = 0;
    loop {
        let page = desk.ask::<DefinitionsList>(asked).await.unwrap();
        assert!(page.to_string().len() < FRAME_BYTES);
        let items = page["items"].as_array().unwrap();
        read.extend(
            items
                .iter()
                .map(|item| item["name"].as_str().unwrap().to_owned()),
        );
        pages += 1;
        if page["more"] == json!(false) {
            break;
        }
        asked = json!({ "kind": "skill", "after": read.last() });
    }
    assert!(pages > 1);
    assert_eq!(read, names);

    let mut whole = save("whole", 0, &skill("whole", "d", &"\n".repeat(27_000)));
    whole["note"] = json!("\u{1}".repeat(500));
    desk.ask::<DefinitionsSave>(whole).await.unwrap();
    let fields: String = (0..60)
        .map(|n| format!("{n:02}{}: 1\n", "語".repeat(62)))
        .collect();
    let body = "b".repeat(40_000);
    let text = format!("---\nname: a\ndescription: b\n{fields}---\n{body}");
    assert!(text.len() < 55_000);
    let turns = json!({ "from": "claude", "to": "claude", "text": text });
    let refused = desk.ask::<DefinitionsConvert>(turns).await.unwrap_err();
    assert_eq!(refused.2.unwrap()["problem"], "too_large");

    let whole = desk.main_file("whole", 1).await;
    assert_eq!(
        whole.len(),
        skill("whole", "d", "")[0]["text"].as_str().unwrap().len() + 27_000
    );
    let quotes = |number: usize| format!("{number:03}{}", "\"".repeat(157));
    let mut files = skill("many", "d", "b");
    let list = files.as_array_mut().unwrap();
    list.extend((1..100).map(|number| json!({ "path": quotes(number), "text": "" })));
    let many = desk.ask::<DefinitionsSave>(save("many", 0, &files)).await;
    many.unwrap();
    let read = json!({ "kind": "skill", "name": "many" });
    let read = desk.ask::<DefinitionsGet>(read).await.unwrap();
    assert_eq!(read["files"].as_array().unwrap().len(), 100);
    assert!((35_000..FRAME_BYTES - 1_024).contains(&read.to_string().len()));
}

#[tokio::test]
async fn spec_defs_011_versions_with_long_notes_come_in_pages_that_fit() {
    let desk = desk();
    for n in 0..20 {
        let mut one = save("noted", n, &skill("noted", "d", &n.to_string()));
        one["note"] = json!("\u{1}".repeat(500));
        desk.ask::<DefinitionsSave>(one).await.unwrap();
    }
    let (mut read, mut asked) = (Vec::new(), json!({ "kind": "skill", "name": "noted" }));
    loop {
        let page = desk.ask::<DefinitionsListVersions>(asked).await.unwrap();
        assert!(page.to_string().len() < FRAME_BYTES - 1_024);
        let items = page["items"].as_array().unwrap().iter();
        read.extend(items.map(|item| item["version"].as_u64().unwrap()));
        if page["more"] == json!(false) {
            break;
        }
        asked = json!({ "kind": "skill", "name": "noted", "before": read.last() });
    }
    assert_eq!(read, (1..=20).rev().collect::<Vec<u64>>());
}

#[tokio::test]
async fn spec_defs_017_turns_with_long_words_come_in_pages_that_fit() {
    let desk = desk();
    let files = skill("review", "d", "b");
    let saved = desk.ask::<DefinitionsSave>(save("review", 0, &files)).await;
    saved.unwrap();
    let owner = Owner {
        organization: "acme".into(),
        person: "dana".into(),
    };
    let long = "\u{1}".repeat(400);
    for n in 0..60 {
        let used = Used {
            agent: None,
            skills: vec![Exact {
                name: Name::new("review").unwrap(),
                version: 1,
            }],
        };
        let turn = Turn {
            chat: "chat".into(),
            turn: format!("turn-{n}"),
            ended_at_ms: 1,
            duration_ms: 1,
            outcome: Outcome::Failed,
            error: Some(long.clone()),
            model: Some(long.clone()),
            input_tokens: None,
            output_tokens: None,
            tool_calls: 0,
            tool_failures: 0,
            tool_denials: 0,
        };
        let ended = desk.definitions.ended(&owner, used, turn).await;
        ended.unwrap();
    }
    let mut read = Vec::new();
    let mut asked = json!({ "kind": "skill", "name": "review" });
    loop {
        let page = desk.ask::<DefinitionsListTurns>(asked).await.unwrap();
        assert!(page.to_string().len() < FRAME_BYTES - 1_024);
        let items = page["items"].as_array().unwrap();
        let ids = items.iter().map(|item| item["turnId"].to_string());
        read.extend(ids);
        if page["more"] == json!(false) {
            break;
        }
        asked = json!({
            "kind": "skill",
            "name": "review",
            "before": items.last().unwrap()["number"],
        });
    }
    read.dedup();
    assert_eq!(read.len(), 60);
}

#[tokio::test]
async fn a_gateway_without_a_store_says_so() {
    let area = DefinitionsArea::new(None, Arc::new(AgentFolders::default()));
    let told = ask::<DefinitionsList>(&*area, &dana(), json!({ "kind": "agent" })).await;
    assert_eq!(told.unwrap_err().1, "not_supported");
}

fn lay(desk: &Desk, path: &str, text: &str) {
    let at = desk.folder.path().join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

#[tokio::test]
async fn spec_defs_022_a_long_skill_and_its_agent_come_in_from_the_computer() {
    let desk = desk();
    let body = "Read \"all\" of it.\n".repeat(9_000);
    let long = format!("---\nname: review\ndescription: Reads a change\n---\n\n{body}");
    lay(&desk, "codex/skills/review/SKILL.md", &long);
    let agent = "---\nname: Lead\ndescription: Leads\nmodel: opus\nskills: review\n---\nGo.\n";
    lay(&desk, "claude/agents/lead.md", agent);
    lay(&desk, "claude/agents/README.md", "Nothing here.");
    let found = desk.ask::<DefinitionsListFound>(json!({})).await.unwrap();
    let items = found["items"].as_array().unwrap();
    let ids: Vec<_> = items.iter().map(|item| item["id"].clone()).collect();
    assert_eq!(
        ids,
        [
            "claude/agent/README.md",
            "claude/agent/lead.md",
            "codex/skill/review"
        ]
    );
    assert_eq!(items[0]["problem"]["problem"], "unreadable");
    assert_eq!(items[1]["ready"]["needs"], json!([{ "name": "review" }]));
    assert_eq!(items[2]["ready"]["standing"], "new");
    assert_eq!(items[2].get("origin"), None);
    let add = |id: &str, name: &str| json!({ "requestId": id, "id": id, "name": name, "note": "From Claude", "ifLatest": 0 });
    let lead = add("claude/agent/lead.md", "lead");
    let early = desk.ask::<DefinitionsAddFound>(lead).await.unwrap_err();
    assert_eq!(early.1, "definition_skill_not_found");
    let review = add("codex/skill/review", "review");
    desk.ask::<DefinitionsAddFound>(review).await.unwrap();
    let mut lead = add("claude/agent/lead.md", "lead");
    lead["requestId"] = json!("again");
    desk.ask::<DefinitionsAddFound>(lead).await.unwrap();
    assert_eq!(desk.main_file("review", 1).await, long);
    let named = json!({ "kind": "agent", "name": "lead" });
    let read = desk.ask::<DefinitionsGet>(named).await.unwrap();
    assert_eq!(
        read["runs"],
        json!({ "agent": "claude", "skills": [{ "name": "review" }] })
    );
    let after = json!({ "after": "claude/agent/lead.md" });
    let found = desk.ask::<DefinitionsListFound>(after).await.unwrap();
    assert_eq!(found["items"][0]["ready"]["standing"], "same");
    let wrong = desk
        .ask::<DefinitionsListFound>(json!({ "after": "x" }))
        .await;
    assert_eq!(wrong.unwrap_err().1, "invalid_request");
}

#[tokio::test]
async fn spec_defs_025_where_a_skill_was_installed_from_comes_with_it() {
    let desk = desk();
    let text = "---\nname: workers\ndescription: d\n---\nb\n";
    lay(&desk, "shared/skills/workers/SKILL.md", text);
    let record = json!({ "skills": { "workers": { "source": "cloudflare/skills", "sourceType": "github" } } });
    lay(&desk, "shared/.skill-lock.json", &record.to_string());
    let found = desk.ask::<DefinitionsListFound>(json!({})).await.unwrap();
    assert_eq!(found["items"][0]["origin"], "cloudflare/skills");
}

#[tokio::test]
async fn spec_defs_021_what_was_found_comes_in_pages_that_fit() {
    let desk = desk();
    let fields: String = (0..60)
        .map(|n| format!("{n:02}{}: 1\n", "x".repeat(60)))
        .collect();
    for n in 0..25 {
        let text = format!(
            "---\nname: a{n}\ndescription: {}\n{fields}---\n",
            "語".repeat(1_300)
        );
        lay(&desk, &format!("claude/agents/{n:02}.md"), &text);
    }
    let (mut read, mut asked) = (Vec::new(), json!({}));
    loop {
        let page = desk.ask::<DefinitionsListFound>(asked).await.unwrap();
        assert!(page.to_string().len() < FRAME_BYTES - 1_024);
        let items = page["items"].as_array().unwrap().iter();
        read.extend(items.map(|item| item["id"].clone()));
        if page["more"] == json!(false) {
            break;
        }
        asked = json!({ "after": read.last() });
    }
    let all: Vec<_> = (0..25)
        .map(|n| json!(format!("claude/agent/{n:02}.md")))
        .collect();
    assert_eq!(read, all);
}

#[tokio::test]
async fn spec_defs_019_a_save_changes_the_header_and_the_look_is_listed() {
    let desk = desk();
    let review = skill("review", "d", "b");
    desk.ask::<DefinitionsSave>(save("review", 0, &review))
        .await
        .unwrap();
    let agent = |latest: u32, files: Value, more: Value| {
        let mut asked = json!({ "requestId": format!("lead-{latest}"), "kind": "agent", "name": "lead", "files": files, "ifLatest": latest });
        let asked_fields = asked.as_object_mut().unwrap();
        asked_fields.extend(more.as_object().unwrap().clone());
        asked
    };
    let text = "---\nname: lead\ndescription: d\n---\nGo.\n";
    let first = agent(0, json!([{ "path": "AGENT.md", "text": text }]), json!({}));
    desk.ask::<DefinitionsSave>(first).await.unwrap();
    let runs = json!({ "agent": "codex", "model": "gpt-6.1", "effort": "high", "skills": [{ "name": "review", "version": 1 }] });
    let more = json!({ "baseVersion": 1, "description": "Leads", "runs": runs });
    let second = agent(1, json!([{ "path": "AGENT.md" }]), more);
    desk.ask::<DefinitionsSave>(second).await.unwrap();
    let asked = json!({ "kind": "agent", "name": "lead", "version": 2 });
    let read = desk.ask::<DefinitionsGet>(asked).await.unwrap();
    assert_eq!(
        (&read["description"], &read["runs"]),
        (&json!("Leads"), &runs)
    );
    let half = agent(
        2,
        json!([{ "path": "AGENT.md", "keepStart": 3 }]),
        json!({}),
    );
    let refused = desk.ask::<DefinitionsSave>(half).await.unwrap_err();
    assert_eq!(refused.1, "invalid_request");

    let look = json!({ "color": "coral", "picture": "cat" });
    let set = json!({ "requestId": "look", "kind": "agent", "name": "lead", "look": look });
    desk.ask::<DefinitionsSetLook>(set.clone()).await.unwrap();
    let mut wrong = set;
    wrong["look"]["color"] = json!("Not a word");
    let refused = desk.ask::<DefinitionsSetLook>(wrong).await.unwrap_err();
    assert_eq!(refused.1, "invalid_request");
    let list = desk
        .ask::<DefinitionsList>(json!({ "kind": "agent" }))
        .await
        .unwrap();
    let lead = &list["items"][0];
    assert_eq!((&lead["look"], &lead["turns"]), (&look, &json!(0)));
    assert_eq!(lead["runs"], json!({ "skills": [] }));
    let missing = json!({ "kind": "agent", "name": "lead", "version": 1, "path": "more.md" });
    let missing = desk.ask::<DefinitionsReadFile>(missing).await.unwrap_err();
    assert_eq!(missing.1, "definition_file_not_found");
}

#[test]
fn spec_defs_018_the_contract_names_the_limits_that_are_kept() {
    let schema = include_str!("../../../protocol/product/areas/work/schema.json");
    let schema: Value = serde_json::from_str(schema).unwrap();
    let places = ["bytes", "from", "next", "bodyStart", "keepStart", "keepEnd"];
    let mut met = 0;
    let shapes = schema["$defs"].as_object().unwrap().iter();
    for (name, shape) in shapes.filter(|(name, _)| name.starts_with("Definition")) {
        for place in places {
            if let Some(most) = shape["properties"][place]["maximum"].as_u64() {
                assert_eq!(most, MAX_FILE_BYTES as u64, "{name}.{place}");
                met += 1;
            }
        }
        if let Some(most) = shape["properties"]["files"]["maxItems"].as_u64() {
            assert_eq!(most, MAX_FILES as u64, "{name}.files");
            met += 1;
        }
    }
    assert!(met >= 8, "{met}");
    let save = &schema["$defs"]["DefinitionsSaveParams"]["properties"];
    assert_eq!(save["name"]["maxLength"], MAX_NAME_BYTES);
    assert_eq!(save["note"]["maxLength"], MAX_NOTE_CHARACTERS);
    let found = &schema["$defs"]["DefinitionFound"]["properties"];
    assert_eq!(found["origin"]["x-utf8MaxBytes"], MAX_ORIGIN_BYTES);
}
