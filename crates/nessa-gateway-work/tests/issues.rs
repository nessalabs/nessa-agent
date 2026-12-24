use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_contract_work::methods::{
    IssueChildren, IssueComment, IssueHandOff, IssueLinkExternal, IssueReadGithub, IssueReadText,
    IssueSetHelper, IssueSetStatus, IssueUpdate,
};
use nessa_contract_work::shapes::{IssueErrorCode, IssueStartLead};
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_gateway_work::issues::{Board, Held, IssueDoor, IssuesArea, LeadRefused};
use nessa_issues::application::{
    CreateIssue, IssueRef, IssueStore, IssuesService, NoteOutbox, OutboxRow, WallClock,
};
use nessa_issues::domain::{
    Actor, Description, EntryKind, Issue, IssueId, Labels, Priority, ProjectId, Status, ThreadId,
    Title,
};
use nessa_issues::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore};
use nessa_issues_wire::issue_ref;
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::{ErrorCode, Method};
use nessa_types::app_identity::ExtensionAppId;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

const STARTED: &str = "started";
const LINK: &str = "nessalabs/nessa-agent#1531";
const METHODS: [&str; 9] = [
    "issue.readText",
    "issue.children",
    "issue.readGithub",
    "issue.update",
    "issue.setStatus",
    "issue.handOff",
    "issue.setHelper",
    "issue.comment",
    "issue.linkExternal",
];

struct Ticking(AtomicI64);

impl WallClock for Ticking {
    fn now_millis(&self) -> i64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Open,
    Issue,
    Project,
    Thread,
    StartLead,
}

struct Door {
    issues: Arc<IssuesService>,
    shuts: Mutex<Option<(Asked, IssueErrorCode)>>,
    shared: AtomicBool,
    may_have_started: AtomicBool,
    held: Arc<AtomicBool>,
    asked: Mutex<Vec<Asked>>,
    abandoned: Mutex<Vec<ThreadId>>,
    before_the_lead_starts: Mutex<Option<Issue>>,
    moves: OwnerMoves,
}

struct Holding(Arc<AtomicBool>);

impl Drop for Holding {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Door {
    fn ask(&self, asked: Asked) -> Result<(), IssueErrorCode> {
        self.asked.lock().unwrap().push(asked);
        assert_eq!(self.held.load(Ordering::SeqCst), asked != Asked::Open);
        match *self.shuts.lock().unwrap() {
            Some((at, code)) if at == asked => Err(code),
            _ => Ok(()),
        }
    }

    fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

#[async_trait]
impl IssueDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Board, Held), IssueErrorCode> {
        self.ask(Asked::Open)?;
        assert!(METHODS.contains(&method));
        assert!(owner.is_none());
        let owner = Owner::person(caller.organization().clone(), principal("ann"));
        self.held.store(true, Ordering::SeqCst);
        let shared = self.shared.load(Ordering::SeqCst);
        Ok((
            Board { owner, shared },
            Box::new(Holding(self.held.clone())),
        ))
    }

    async fn issue(
        &self,
        _: &'static str,
        _: &Caller,
        board: &Board,
        issue: &str,
    ) -> Result<Issue, IssueErrorCode> {
        self.ask(Asked::Issue)?;
        let named = issue_ref(issue).map_err(|_| IssueErrorCode::InvalidRequest)?;
        self.issues
            .issue(board.owner.clone(), named)
            .await
            .map_err(|_| IssueErrorCode::IssueNotFound)
    }

    async fn project(
        &self,
        _: &'static str,
        _: &Caller,
        _: &Board,
        project: &ProjectId,
    ) -> Result<(), IssueErrorCode> {
        assert_eq!(project.as_str(), "default");
        self.ask(Asked::Project)
    }

    async fn thread(&self, _: &Caller, thread: &str) -> Result<ThreadId, IssueErrorCode> {
        self.ask(Asked::Thread)?;
        Ok(ThreadId::new(thread).unwrap())
    }

    async fn start_lead(
        &self,
        _: &Caller,
        project: &ProjectId,
        _: &IssueStartLead,
    ) -> Result<ThreadId, LeadRefused> {
        assert_eq!(project.as_str(), "default");
        self.ask(Asked::StartLead).map_err(|code| LeadRefused {
            code,
            may_have_started: self.may_have_started.load(Ordering::SeqCst),
        })?;
        let moved = self.before_the_lead_starts.lock().unwrap().take();
        if let Some(issue) = moved {
            let edit = nessa_issues::domain::IssueEdit {
                title: Some(Title::new("Renamed meanwhile").unwrap()),
                ..Default::default()
            };
            let change = nessa_issues::application::PersonChange::Edit(edit);
            let steady = self.moves.steady().await;
            self.issues
                .person_change(
                    ann(),
                    author(),
                    IssueRef::Id(issue.id),
                    issue.version,
                    change,
                    &steady,
                )
                .await
                .unwrap();
        }
        Ok(ThreadId::new(STARTED).unwrap())
    }

    async fn abandon(&self, _: &Caller, started: ThreadId) {
        self.abandoned.lock().unwrap().push(started);
    }

    async fn may_use_github(&self, _: &Caller) -> bool {
        false
    }
}

struct Fixture {
    area: IssuesArea,
    door: Arc<Door>,
    issues: Arc<IssuesService>,
    store: Arc<LocalIssueStore>,
    caller: Caller,
    _directory: tempfile::TempDir,
}

fn principal(name: &str) -> PrincipalId {
    PrincipalId::new(name).unwrap()
}

fn ann() -> Owner {
    let caller = person("ann", "org");
    Owner::person(caller.context().organization_id().clone(), principal("ann"))
}

fn author() -> Actor {
    Actor::Person(principal("ann"))
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
        let issues = Arc::new(IssuesService::new(
            store.clone() as Arc<dyn IssueStore>,
            Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
            Arc::new(Ticking(AtomicI64::new(1_000))),
        ));
        let moves = OwnerMoves::default();
        let door = Arc::new(Door {
            issues: issues.clone(),
            shuts: Mutex::default(),
            shared: AtomicBool::new(false),
            may_have_started: AtomicBool::new(false),
            held: Arc::default(),
            asked: Mutex::default(),
            abandoned: Mutex::default(),
            before_the_lead_starts: Mutex::default(),
            moves: moves.clone(),
        });
        Self {
            area: IssuesArea {
                door: door.clone(),
                issues: Some(issues.clone()),
                moves,
            },
            door,
            issues,
            store,
            caller: admitted(person("ann", "org"), AdmittedAs::Owner),
            _directory: directory,
        }
    }

    async fn open(&self, title: &str, parent: Option<&Issue>) -> Issue {
        let create = CreateIssue {
            project: ProjectId::new("default").unwrap(),
            title: Title::new(title).unwrap(),
            description: Description::new("As it was").unwrap(),
            priority: Priority::None,
            labels: Labels::default(),
            parent: parent.map(|issue| IssueRef::Id(issue.id.clone())),
            external: Vec::new(),
            lead: None,
        };
        let steady = OwnerMoves::default().steady().await;
        self.issues
            .create(ann(), author(), create, &steady)
            .await
            .unwrap()
    }

    async fn stored(&self, issue: &IssueId) -> Issue {
        self.issues
            .issue(ann(), IssueRef::Id(issue.clone()))
            .await
            .unwrap()
    }

    async fn call(&self, method: &str, params: Value) -> Told {
        let answer = call(&self.area, &self.caller, method, params).await;
        assert!(!self.door.held.load(Ordering::SeqCst), "{method}");
        answer
    }

    async fn change(&self, method: &str, issue: &Issue, more: Value) -> Issue {
        let answer = self.call(method, on(issue, more)).await.unwrap();
        let stored = self.stored(&issue.id).await;
        assert_eq!(answer["issue"]["issueId"], stored.id.as_str());
        assert_eq!(answer["issue"]["version"], stored.version);
        stored
    }

    fn shut(&self, at: Asked, code: IssueErrorCode) {
        *self.door.shuts.lock().unwrap() = Some((at, code));
    }
}

fn on(issue: &Issue, more: Value) -> Value {
    let mut params = json!({"issue": issue.id.as_str(), "version": issue.version});
    for (field, value) in more.as_object().unwrap() {
        params[field] = value.clone();
    }
    params
}

type Told = Result<Value, (&'static str, &'static str)>;

async fn ask<M>(area: &IssuesArea, caller: &Caller, params: Value) -> Told
where
    M: Method,
    M::Params: DeserializeOwned,
    M::Answer: Serialize,
    IssuesArea: Handle<M>,
{
    let Ok(params) = serde_json::from_value(params) else {
        return Err(("invalid_request", "no"));
    };
    match Handle::<M>::handle(area, caller, params).await {
        Ok(answer) => Ok(serde_json::to_value(answer).unwrap()),
        Err(Refused::Because(error)) => Err((error.code(), "no")),
        Err(Refused::Unknown(error)) => Err((error.code(), "unknown")),
        Err(Refused::Shared(shared)) => Err((shared.code(), "no")),
        Err(Refused::UnknownShared(shared)) => Err((shared.code(), "unknown")),
    }
}

async fn call(area: &IssuesArea, caller: &Caller, method: &str, params: Value) -> Told {
    match method {
        "issue.readText" => ask::<IssueReadText>(area, caller, params).await,
        "issue.children" => ask::<IssueChildren>(area, caller, params).await,
        "issue.readGithub" => ask::<IssueReadGithub>(area, caller, params).await,
        "issue.update" => ask::<IssueUpdate>(area, caller, params).await,
        "issue.setStatus" => ask::<IssueSetStatus>(area, caller, params).await,
        "issue.handOff" => ask::<IssueHandOff>(area, caller, params).await,
        "issue.setHelper" => ask::<IssueSetHelper>(area, caller, params).await,
        "issue.comment" => ask::<IssueComment>(area, caller, params).await,
        "issue.linkExternal" => ask::<IssueLinkExternal>(area, caller, params).await,
        other => panic!("{other} is not asked of the area"),
    }
}

fn params(method: &str, issue: &Issue) -> Value {
    let named = json!({"issue": issue.id.as_str()});
    match method {
        "issue.readText" | "issue.children" => named,
        "issue.readGithub" => json!({"issue": issue.id.as_str(), "refresh": "cached"}),
        "issue.update" => on(issue, json!({"title": "Renamed"})),
        "issue.setStatus" => on(issue, json!({"action": "close"})),
        "issue.handOff" => on(issue, json!({"threadId": "lead"})),
        "issue.setHelper" => on(issue, json!({"threadId": "helper", "helping": true})),
        "issue.comment" => json!({"issue": issue.id.as_str(), "body": "Seen"}),
        "issue.linkExternal" => on(
            issue,
            json!({"external": {"source": "github", "reference": LINK}, "linked": true}),
        ),
        other => panic!("{other} is not asked of the area"),
    }
}

fn no(code: &'static str) -> Told {
    Err((code, "no"))
}

#[tokio::test]
async fn spec_workarea_027_an_edit_changes_what_it_names_and_leaves_the_rest() {
    let fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let issue = fixture.open("Child", None).await;
    let edited = fixture
        .change(
            "issue.update",
            &issue,
            json!({"title": "Renamed", "priority": "high", "labels": ["gateway"]}),
        )
        .await;
    assert_eq!(edited.title.as_str(), "Renamed");
    assert_eq!(edited.description, issue.description);
    assert_eq!(edited.priority, Priority::High);
    assert_eq!(edited.parent, None);

    let number = parent.number.get().to_string();
    let under = fixture
        .change("issue.update", &edited, json!({"parent": number}))
        .await;
    assert_eq!(under.parent, Some(parent.id.clone()));
    assert_eq!(under.labels, edited.labels);
    let kept = fixture
        .change("issue.update", &under, json!({"description": ""}))
        .await;
    assert_eq!(kept.parent, Some(parent.id.clone()));
    assert_eq!(kept.description.as_str(), "");
    let alone = fixture
        .change("issue.update", &kept, json!({"parent": null}))
        .await;
    assert_eq!(alone.parent, None);
}

#[tokio::test]
async fn spec_workarea_027_null_is_not_a_value_except_where_it_takes_away() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for (method, field) in [
        ("issue.update", "title"),
        ("issue.update", "description"),
        ("issue.update", "priority"),
        ("issue.update", "labels"),
        ("issue.handOff", "startLead"),
        ("issue.comment", "intent"),
    ] {
        let mut params = params(method, &issue);
        params[field] = Value::Null;
        assert_eq!(
            fixture.call(method, params).await,
            no("invalid_request"),
            "{method} {field}"
        );
    }
    for method in METHODS {
        let mut params = params(method, &issue);
        params["owner"] = Value::Null;
        assert_eq!(
            fixture.call(method, params).await,
            no("invalid_request"),
            "{method}"
        );
    }
    assert_eq!(fixture.door.asked(), []);
}

#[tokio::test]
async fn spec_workarea_027_a_task_moves_where_the_person_says() {
    let fixture = Fixture::new();
    let mut issue = fixture.open("Task", None).await;
    for (action, status) in [
        ("park", Status::Backlog),
        ("unpark", Status::Todo),
        ("close", Status::Done),
        ("reopen", Status::Todo),
        ("cancel", Status::Canceled),
    ] {
        issue = fixture
            .change("issue.setStatus", &issue, json!({"action": action}))
            .await;
        assert_eq!(issue.status, status, "{action}");
    }
    let again = on(&issue, json!({"action": "cancel"}));
    assert_eq!(
        fixture.call("issue.setStatus", again).await,
        no("issue_status_move")
    );
    let odd = on(&issue, json!({"action": "explode"}));
    assert_eq!(
        fixture.call("issue.setStatus", odd).await,
        no("invalid_request")
    );
}

#[tokio::test]
async fn spec_workarea_027_threads_and_links_come_and_go() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let helper = |helping: bool| json!({"threadId": "helper", "helping": helping});
    let link = |linked: bool| json!({"external": {"source": "github", "reference": LINK}, "linked": linked});
    let helped = fixture
        .change("issue.setHelper", &issue, helper(true))
        .await;
    assert_eq!(helped.helpers.len(), 1);
    assert_eq!(
        fixture
            .call("issue.setHelper", on(&helped, helper(true)))
            .await,
        no("issue_already_there")
    );
    assert_eq!(
        fixture.door.asked(),
        [
            Asked::Open,
            Asked::Thread,
            Asked::Issue,
            Asked::Open,
            Asked::Thread,
            Asked::Issue
        ]
    );
    let alone = fixture
        .change("issue.setHelper", &helped, helper(false))
        .await;
    assert!(alone.helpers.is_empty());
    assert_eq!(fixture.door.asked(), [Asked::Open, Asked::Issue]);
    let linked = fixture
        .change("issue.linkExternal", &alone, link(true))
        .await;
    assert_eq!(linked.external.len(), 1);
    let loose = fixture
        .change("issue.linkExternal", &linked, link(false))
        .await;
    assert!(loose.external.is_empty());
    assert_eq!(
        fixture
            .call("issue.linkExternal", on(&loose, link(false)))
            .await,
        no("issue_not_there")
    );
}

#[tokio::test]
async fn spec_workarea_027_long_text_and_sub_tasks_are_read() {
    let fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let first = fixture.open("First", Some(&parent)).await;
    let second = fixture.open("Second", Some(&parent)).await;
    let named = json!({"issue": parent.id.as_str()});
    let text = fixture.call("issue.readText", named.clone()).await.unwrap();
    assert_eq!(text, json!({"text": "As it was", "bytes": 9}));
    let said = fixture
        .call(
            "issue.comment",
            json!({"issue": parent.id.as_str(), "body": "Seen", "intent": "plan"}),
        )
        .await
        .unwrap();
    let entry = json!({"issue": parent.id.as_str(), "entryId": said["entryId"], "field": "body"});
    let text = fixture.call("issue.readText", entry).await.unwrap();
    assert_eq!(text["text"], "Seen");
    for wrong in [json!({"field": "title"}), json!({"entryId": ""})] {
        let mut params = named.clone();
        for (field, value) in wrong.as_object().unwrap() {
            params[field] = value.clone();
        }
        assert_eq!(
            fixture.call("issue.readText", params).await,
            no("invalid_request")
        );
    }

    let children = fixture.call("issue.children", named.clone()).await.unwrap();
    let shown: Vec<&Value> = children["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|card| &card["issueId"])
        .collect();
    assert_eq!(shown, [first.id.as_str(), second.id.as_str()]);
    assert_eq!(children["complete"], true);
    let mut after = named.clone();
    after["cursor"] = json!({"number": first.number.get()});
    let rest = fixture.call("issue.children", after).await.unwrap();
    assert_eq!(rest["issues"].as_array().unwrap().len(), 1);
    let mut far = named;
    far["cursor"] = json!({"number": u64::from(u32::MAX) + 1});
    assert_eq!(
        fixture.call("issue.children", far).await,
        no("invalid_request")
    );
}

#[tokio::test]
async fn spec_workarea_027_the_lead_is_given_and_taken_back() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let led = fixture
        .change("issue.handOff", &issue, json!({"threadId": "lead"}))
        .await;
    assert_eq!(led.lead.as_ref().unwrap().thread.as_str(), "lead");
    assert_eq!(led.status, Status::Working);
    let back = fixture
        .change("issue.handOff", &led, json!({"threadId": null}))
        .await;
    assert_eq!(back.lead, None);
    assert_eq!(
        fixture
            .call("issue.handOff", on(&back, json!({"threadId": null})))
            .await,
        no("issue_not_there")
    );
    for neither in [json!({}), json!({"threadId": null, "startLead": {}})] {
        assert_eq!(
            fixture.call("issue.handOff", on(&back, neither)).await,
            no("invalid_request")
        );
    }
}

#[tokio::test]
async fn spec_workarea_030_a_new_lead_is_started_only_for_a_task_that_can_take_it() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let start = json!({"startLead": {}});
    let mut old = on(&issue, start.clone());
    old["version"] = json!(issue.version + 7);
    assert_eq!(fixture.call("issue.handOff", old).await, no("issue_stale"));
    let closed = fixture
        .change("issue.setStatus", &issue, json!({"action": "close"}))
        .await;
    assert_eq!(
        fixture
            .call("issue.handOff", on(&closed, start.clone()))
            .await,
        no("issue_closed")
    );
    assert!(!fixture.door.asked().contains(&Asked::StartLead));
    let open = fixture
        .change("issue.setStatus", &closed, json!({"action": "reopen"}))
        .await;
    let led = fixture.change("issue.handOff", &open, start).await;
    assert_eq!(led.lead.unwrap().thread.as_str(), STARTED);
    assert!(fixture.door.abandoned.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_030_a_lead_started_for_a_refused_hand_off_is_taken_away() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let start = on(&issue, json!({"startLead": {}}));
    *fixture.door.before_the_lead_starts.lock().unwrap() = Some(issue.clone());
    assert_eq!(
        fixture.call("issue.handOff", start.clone()).await,
        no("issue_stale")
    );
    let abandoned = std::mem::take(&mut *fixture.door.abandoned.lock().unwrap());
    assert_eq!(abandoned, [ThreadId::new(STARTED).unwrap()]);
    assert_eq!(fixture.stored(&issue.id).await.lead, None);

    let issue = fixture.stored(&issue.id).await;
    let start = on(&issue, json!({"startLead": {}}));
    for (code, told) in [
        (IssueErrorCode::IssuesUnavailable, "issues_unavailable"),
        (
            IssueErrorCode::IssueThreadNotStarted,
            "issue_thread_not_started",
        ),
        (IssueErrorCode::IssueNotPermitted, "issue_not_permitted"),
    ] {
        fixture.shut(Asked::StartLead, code);
        for (may_have_started, happened) in [(false, "no"), (true, "unknown")] {
            let door = &fixture.door;
            door.may_have_started
                .store(may_have_started, Ordering::SeqCst);
            assert_eq!(
                fixture.call("issue.handOff", start.clone()).await,
                Err((told, happened))
            );
        }
    }
    assert!(fixture.door.abandoned.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_029_a_save_that_failed_may_have_happened() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let path = fixture._directory.path().join("private/issues.sqlite3");
    let other = rusqlite::Connection::open(path).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER broken_issue BEFORE UPDATE ON issues \
             BEGIN SELECT RAISE(ABORT, 'no'); END; \
             CREATE TRIGGER broken_entry BEFORE INSERT ON entries \
             BEGIN SELECT RAISE(ABORT, 'no'); END;",
        )
        .unwrap();
    for method in METHODS.into_iter().skip(3) {
        assert_eq!(
            fixture.call(method, params(method, &issue)).await,
            Err(("issues_unavailable", "unknown")),
            "{method}"
        );
    }
    let start = on(&issue, json!({"startLead": {}}));
    assert_eq!(
        fixture.call("issue.handOff", start).await,
        Err(("issues_unavailable", "unknown"))
    );
    assert_eq!(fixture.door.abandoned.lock().unwrap().len(), 1);
    assert_eq!(fixture.stored(&issue.id).await, issue);
}

async fn owed(store: &LocalIssueStore) -> Vec<OutboxRow> {
    store.due(i64::MAX / 2, 10).await.unwrap()
}

#[tokio::test]
async fn spec_workarea_028_a_comment_wakes_the_lead_only_when_the_owner_wrote_it() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    fixture
        .change("issue.handOff", &issue, json!({"threadId": "lead"}))
        .await;
    fixture.door.shared.store(true, Ordering::SeqCst);
    let kai = admitted(
        person("kai", "org"),
        AdmittedAs::Share {
            person: "kai".into(),
        },
    );
    let comment = json!({"issue": issue.id.as_str(), "body": "From a share"});
    let said = call(&fixture.area, &kai, "issue.comment", comment)
        .await
        .unwrap();
    assert_eq!(said["issueId"], issue.id.as_str());
    assert!(owed(&fixture.store).await.is_empty());
    let read = fixture
        .issues
        .read(ann(), IssueRef::Id(issue.id.clone()), None)
        .await
        .unwrap();
    let written = read
        .entries
        .iter()
        .find(|entry| matches!(entry.kind, EntryKind::Comment { .. }))
        .unwrap();
    assert_eq!(written.author, Actor::Person(principal("kai")));

    fixture.door.shared.store(false, Ordering::SeqCst);
    let comment = json!({"issue": issue.id.as_str(), "body": "From the owner"});
    fixture.call("issue.comment", comment).await.unwrap();
    let owed = owed(&fixture.store).await;
    assert_eq!(owed.len(), 1);
    assert_eq!(owed[0].actor_surface, fixture.caller.credential().as_str());
}

#[tokio::test]
async fn spec_workarea_028_plugins_and_visitors_reach_no_task_here() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for admitted_as in [
        AdmittedAs::App {
            app: ExtensionAppId::new("tasks").unwrap(),
            person: principal("ann"),
            project: None,
        },
        AdmittedAs::Visitor {
            person: principal("ann"),
        },
    ] {
        let caller = admitted(person("ann", "org"), admitted_as);
        for method in METHODS {
            assert_eq!(
                call(&fixture.area, &caller, method, params(method, &issue)).await,
                no("issue_not_permitted"),
                "{method}"
            );
        }
    }
    assert_eq!(fixture.door.asked(), []);
    assert_eq!(fixture.stored(&issue.id).await, issue);
}

#[tokio::test]
async fn spec_workarea_028_what_the_door_refuses_changes_nothing() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for (code, told) in [
        (IssueErrorCode::InvalidRequest, "invalid_request"),
        (IssueErrorCode::IssueNotFound, "issue_not_found"),
        (IssueErrorCode::IssueNotPermitted, "issue_not_permitted"),
        (IssueErrorCode::IssuesUnavailable, "issues_unavailable"),
        (IssueErrorCode::IssueSourceNotFound, "issues_unavailable"),
    ] {
        for at in [Asked::Open, Asked::Issue] {
            fixture.shut(at, code);
            for method in METHODS {
                assert_eq!(
                    fixture.call(method, params(method, &issue)).await,
                    no(told),
                    "{method} at {at:?}"
                );
            }
        }
    }
    fixture.shut(Asked::Thread, IssueErrorCode::IssueThreadNotFound);
    for method in ["issue.handOff", "issue.setHelper"] {
        assert_eq!(
            fixture.call(method, params(method, &issue)).await,
            no("issue_thread_not_found")
        );
    }
    fixture.shut(Asked::Project, IssueErrorCode::IssueNotPermitted);
    assert_eq!(
        fixture
            .call("issue.children", params("issue.children", &issue))
            .await,
        no("issue_not_permitted")
    );
    assert_eq!(fixture.stored(&issue.id).await, issue);
}

#[tokio::test]
async fn spec_workarea_029_a_change_waits_for_a_project_that_is_moving() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let moving = fixture.area.moves.moving().await;
    let close = params("issue.setStatus", &issue);
    let mut change = Box::pin(fixture.call("issue.setStatus", close));
    let early = tokio::time::timeout(Duration::from_millis(50), &mut change).await;
    assert!(early.is_err());
    assert_eq!(fixture.stored(&issue.id).await, issue);
    drop(moving);
    change.await.unwrap();
    assert_eq!(fixture.stored(&issue.id).await.status, Status::Done);
}

#[tokio::test]
async fn spec_workarea_029_each_method_tells_its_own_refusals() {
    let mut fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let child = fixture.open("Child", Some(&parent)).await;
    let id = |issue: &Issue| json!({"parent": issue.id.as_str()});
    for (issue, edit, code) in [
        (&parent, id(&parent), "issue_own_parent"),
        (&parent, id(&child), "issue_parent_cycle"),
        (&parent, json!({"title": "Parent"}), "issue_unchanged"),
        (&parent, json!({"parent": "999"}), "issue_not_found"),
        (&parent, json!({"parent": "x"}), "invalid_request"),
        (&parent, json!({"title": ""}), "invalid_request"),
    ] {
        assert_eq!(
            fixture.call("issue.update", on(issue, edit)).await,
            no(code)
        );
    }
    let mut stale = params("issue.update", &parent);
    stale["version"] = json!(parent.version + 3);
    assert_eq!(fixture.call("issue.update", stale).await, no("issue_stale"));
    assert_eq!(
        fixture
            .call("issue.readGithub", params("issue.readGithub", &parent))
            .await,
        no("issue_not_permitted")
    );
    fixture.area.issues = None;
    for method in METHODS {
        assert_eq!(
            fixture.call(method, params(method, &parent)).await,
            no("issues_unavailable"),
            "{method}"
        );
    }
}
