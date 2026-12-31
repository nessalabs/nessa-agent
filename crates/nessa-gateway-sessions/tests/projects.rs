use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::{
    AccessAdmission, AccessError, AccessHold, AccessReader, PortFuture,
};
use nessa_auth_ports::domain::{CredentialId, MembershipRole, Owner};
use nessa_contract_sessions::methods::{
    ProjectsCreate, ProjectsGetIcon, ProjectsList, ProjectsPackFolder, ProjectsReadFolderPack,
    ProjectsSetCoordinator, ProjectsSetDefaults, ProjectsSetHome, ProjectsSetOwnBranches,
    ProjectsWriteFolderPack,
};
use nessa_conversation::application::{ChannelError, ConversationCaller, CopyRefusal};
use nessa_conversation::domain::{Channel, ChannelId, ChannelPlace, ChannelRequest};
use nessa_gateway_frame::testing::{admitted, owner, person, SignedIn};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_gateway_sessions::stand_ins::{
    offered_agent, BookFault, KeptIssueOrigins, StandInProjects, OFFERED_MODEL, REPOSITORY_ID,
};
use nessa_gateway_sessions::{IssueOrigins, MadeProjects, NoConversations, NotDone, ProjectsArea};
use nessa_issues::application::{SourceError, SourceRefused, SourceState};
use nessa_issues::domain::GithubRepo;
use nessa_product_values::{Applied, ErrorCode, Method};
use nessa_types::agents::{AgentId, AgentRegistry};
use serde_json::{json, Value};

const BOX: &str = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";

type Told = Result<Value, (&'static str, Applied)>;

struct Setup {
    area: ProjectsArea,
    kept: Arc<StandInProjects>,
    issues: Arc<KeptIssueOrigins>,
}

fn setup() -> Setup {
    let kept = Arc::new(StandInProjects::default());
    let issues = Arc::new(KeptIssueOrigins::default());
    Setup {
        area: ProjectsArea {
            kept: kept.clone(),
            made: kept.clone(),
            copies: kept.clone(),
            issues: Some(issues.clone()),
            teams: None,
        },
        kept,
        issues,
    }
}

fn someone() -> Caller {
    owner(person("person", "org"))
}

async fn by<M: Method>(area: &ProjectsArea, caller: &Caller, params: Value) -> Told
where
    ProjectsArea: Handle<M>,
{
    let params = serde_json::from_value(params).expect("params");
    match Handle::<M>::handle(area, caller, params).await {
        Ok(answer) => Ok(serde_json::to_value(answer).expect("JSON")),
        Err(Refused::Because(own)) => Err((own.code(), Applied::No)),
        Err(Refused::Unknown(own)) => Err((own.code(), Applied::Unknown)),
        Err(Refused::Shared(shared)) => Err((shared.code(), Applied::No)),
        Err(Refused::UnknownShared(shared)) => Err((shared.code(), Applied::Unknown)),
    }
}

fn a_create(request: &str) -> Value {
    json!({ "requestId": request, "name": "Notes", "agent": "claude", "model": OFFERED_MODEL })
}

fn with(mut params: Value, more: Value) -> Value {
    let given = params.as_object_mut().expect("an object");
    given.extend(more.as_object().expect("an object").clone());
    params
}

async fn create(setup: &Setup, params: Value) -> Told {
    by::<ProjectsCreate>(&setup.area, &someone(), params).await
}

async fn a_project(setup: &Setup) -> String {
    let made = create(setup, a_create("first")).await.unwrap();
    made["project"]["projectId"].as_str().unwrap().to_owned()
}

const METHODS: [&str; 10] = [
    "projects.create",
    "projects.list",
    "projects.getIcon",
    "projects.setCoordinator",
    "projects.setOwnBranches",
    "projects.setDefaults",
    "projects.setHome",
    "projects.packFolder",
    "projects.readFolderPack",
    "projects.writeFolderPack",
];

async fn call(area: &ProjectsArea, method: &str, project: &str) -> Told {
    let on = |more| {
        with(
            json!({ "projectId": project, "requestId": "request" }),
            more,
        )
    };
    let digest = format!("sha256:{}", "0".repeat(64));
    let caller = someone();
    match method {
        "projects.create" => by::<ProjectsCreate>(area, &caller, a_create("another")).await,
        "projects.list" => by::<ProjectsList>(area, &caller, json!({})).await,
        "projects.getIcon" => {
            by::<ProjectsGetIcon>(area, &caller, json!({ "projectId": project })).await
        }
        "projects.setCoordinator" => {
            by::<ProjectsSetCoordinator>(area, &caller, on(json!({ "on": false }))).await
        }
        "projects.setOwnBranches" => {
            by::<ProjectsSetOwnBranches>(area, &caller, on(json!({ "on": false }))).await
        }
        "projects.setDefaults" => {
            let more = json!({ "agent": "claude", "model": "other" });
            by::<ProjectsSetDefaults>(area, &caller, on(more)).await
        }
        "projects.setHome" => {
            let more = json!({ "ifRevision": 0, "home": null });
            by::<ProjectsSetHome>(area, &caller, on(more)).await
        }
        "projects.packFolder" => by::<ProjectsPackFolder>(area, &caller, on(json!({}))).await,
        "projects.readFolderPack" => {
            let params = json!({ "projectId": project, "digest": digest, "offset": 0 });
            by::<ProjectsReadFolderPack>(area, &caller, params).await
        }
        _ => {
            let more = json!({ "digest": digest, "size": 4, "offset": 0, "data": "YWI=" });
            by::<ProjectsWriteFolderPack>(area, &caller, on(more)).await
        }
    }
}

fn is_a_read(method: &str) -> bool {
    matches!(
        method,
        "projects.list" | "projects.getIcon" | "projects.readFolderPack"
    )
}

#[tokio::test]
async fn spec_sessarea_061_a_project_is_made_and_told() {
    let setup = setup();
    let told = create(&setup, a_create("first")).await.unwrap();
    assert_eq!(told["project"]["name"], "Notes");
    assert_eq!(told["project"]["approvalMode"], "ask");
    assert_eq!(told["project"]["place"]["revision"], 0);
    assert_eq!(
        told["project"]["owner"],
        json!({ "kind": "person", "id": "person" })
    );
    assert_eq!(create(&setup, a_create("first")).await.unwrap(), told);
    assert_eq!(setup.kept.projects().len(), 1);
    let other = with(a_create("first"), json!({ "name": "Other" }));
    let conflict = ("request_reused", Applied::No);
    assert_eq!(create(&setup, other).await, Err(conflict));
    let made_by = &setup.kept.changed_by()[0];
    assert_eq!(made_by.principal_id.as_str(), "person");
    assert_eq!(made_by.action_id, "first");
    assert!(setup.issues.turn_is_free());
}

#[tokio::test]
async fn spec_sessarea_061_issues_come_from_the_repository_that_was_named() {
    let setup = setup();
    let issues = json!({ "issues": { "kind": "github", "repository": "acme/app" } });
    let asked = with(a_create("first"), issues);
    let told = create(&setup, asked.clone()).await.unwrap();
    assert_eq!(told["issues"]["kind"], "github");
    assert_eq!(told["issues"]["repository"], "acme/app");
    assert_eq!(told["issues"]["repositoryId"], REPOSITORY_ID);
    assert_eq!(told["issues"]["state"], "armed");
    setup
        .issues
        .refuse(SourceRefused::Source(SourceError::NotFound));
    assert_eq!(create(&setup, asked).await.unwrap(), told);
}

#[tokio::test]
async fn spec_sessarea_061_no_project_is_made_without_its_repository() {
    let issues = json!({ "issues": { "kind": "github", "repository": "acme/app" } });
    for (why, told) in [
        (
            SourceRefused::Source(SourceError::NotFound),
            ("project_issues_source_not_found", Applied::No),
        ),
        (
            SourceRefused::Source(SourceError::NotConnected),
            ("project_issues_source_not_connected", Applied::No),
        ),
        (
            SourceRefused::Source(SourceError::Unauthorized),
            ("project_issues_source_unauthorized", Applied::No),
        ),
        (
            SourceRefused::Source(SourceError::RateLimited),
            ("project_issues_source_unreachable", Applied::No),
        ),
        (
            SourceRefused::Unavailable,
            ("unavailable", Applied::Unknown),
        ),
    ] {
        let setup = setup();
        setup.issues.refuse(why);
        let asked = with(a_create("first"), issues.clone());
        assert_eq!(create(&setup, asked).await, Err(told));
        assert!(setup.kept.projects().is_empty());
        assert!(setup.issues.turn_is_free());
    }
    let mut setup = setup();
    setup.area.issues = None;
    let told = create(&setup, with(a_create("first"), issues)).await;
    let unreachable = ("project_issues_source_unreachable", Applied::No);
    assert_eq!(told, Err(unreachable));
}

#[tokio::test]
async fn spec_sessarea_061_a_repository_is_let_go_when_no_project_was_made() {
    let issues = json!({ "issues": { "kind": "github", "repository": "acme/app" } });
    for (holds_on, applied, state) in [
        (false, Applied::No, None),
        (true, Applied::Unknown, Some(SourceState::Pending)),
    ] {
        let setup = setup();
        setup.kept.refuse(ChannelError::LimitReached);
        if holds_on {
            setup.issues.hold_on();
        }
        let told = create(&setup, with(a_create("first"), issues.clone())).await;
        assert_eq!(told, Err(("project_limit_reached", applied)));
        let who = nessa_conversation::application::ConversationCaller::signed_in(
            &person("person", "org"),
            "first".to_owned(),
        );
        let kept = setup.kept.as_ref();
        let owner = nessa_gateway_sessions::KeptProjects::whose(kept, &who).unwrap();
        let id = nessa_gateway_sessions::MadeProjects::id(kept, &who, &owner, "first");
        assert_eq!(setup.issues.state(&id), state);
    }
}

#[tokio::test]
async fn spec_sessarea_062_an_answer_that_is_lost_is_unknown() {
    for method in METHODS {
        for fault in [BookFault::Breaks, BookFault::LosesTheAnswer] {
            if is_a_read(method) && fault == BookFault::LosesTheAnswer {
                continue;
            }
            let setup = setup();
            let project = match method {
                "projects.writeFolderPack" => a_twin(&setup).await,
                _ => a_project(&setup).await,
            };
            setup.kept.next(fault);
            let told = call(&setup.area, method, &project).await;
            let lost = ("unavailable", Applied::Unknown);
            assert_eq!(told, Err(lost), "{method}");
        }
    }
    let setup = setup();
    setup.kept.lose_the_place();
    let told = create(&setup, a_create("first")).await;
    let lost = ("unavailable", Applied::Unknown);
    assert_eq!(told, Err(lost));
    assert_eq!(setup.kept.projects().len(), 1);
}

async fn a_twin(setup: &Setup) -> String {
    let root = json!({ "twinOf": { "gateway": "gw_mac", "project": "default" } });
    let made = create(setup, with(a_create("twin"), root)).await.unwrap();
    made["project"]["projectId"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn spec_sessarea_062_the_policy_and_a_shutdown_refuse_every_method() {
    for (why, told) in [
        (ChannelError::Forbidden, ("not_allowed", Applied::No)),
        (ChannelError::Unavailable, ("busy", Applied::Unknown)),
        (ChannelError::NotConfigured, ("not_supported", Applied::No)),
    ] {
        for method in METHODS {
            let setup = setup();
            let project = a_project(&setup).await;
            setup.kept.refuse(why);
            assert_eq!(
                call(&setup.area, method, &project).await,
                Err(told),
                "{method}"
            );
        }
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_projects_without_conversations() {
    let none = Arc::new(NoConversations);
    let area = ProjectsArea {
        kept: none.clone(),
        made: none.clone(),
        copies: none,
        issues: None,
        teams: None,
    };
    for method in METHODS {
        let told = call(&area, method, "default").await;
        let none = ("not_supported", Applied::No);
        assert_eq!(told, Err(none), "{method}");
    }
}

#[tokio::test]
async fn spec_sessarea_062_what_is_no_project_is_refused_before_the_service() {
    let setup = setup();
    let invalid = Err(("invalid_request", Applied::No));
    for method in METHODS
        .iter()
        .filter(|method| !matches!(**method, "projects.create" | "projects.list"))
    {
        let told = call(&setup.area, method, "not a project").await;
        assert_eq!(told, invalid, "{method}");
    }
    for after in ["default", "not a project", "ch_bbbbbbbbbb"] {
        let params = json!({ "after": after });
        let told = by::<ProjectsList>(&setup.area, &someone(), params).await;
        assert_eq!(told, invalid, "{after}");
    }
    for more in [
        json!({ "agent": "No Body" }),
        json!({ "owner": { "kind": "robot", "id": "id" } }),
        json!({ "issues": { "kind": "other" } }),
    ] {
        let told = create(&setup, with(a_create("first"), more.clone())).await;
        assert_eq!(told, invalid, "{more}");
    }
    let seed = json!({ "projectId": "default", "requestId": "seed",
        "digest": "sha256:0", "size": 4, "offset": 0, "data": "*" });
    let told = by::<ProjectsWriteFolderPack>(&setup.area, &someone(), seed).await;
    assert_eq!(told, invalid);
    assert!(setup.kept.changed_by().is_empty());
}

#[tokio::test]
async fn spec_sessarea_062_a_group_needs_its_members_to_stand_still() {
    let setup = setup();
    let owner = json!({ "owner": { "kind": "group", "id": "group" } });
    let told = create(&setup, with(a_create("first"), owner)).await;
    assert_eq!(told, Err(("busy", Applied::No)));
    assert!(setup.kept.projects().is_empty());
}

struct StillMembers(Option<Arc<()>>);

impl AccessAdmission for StillMembers {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold> {
        Box::pin(async move {
            let held = self.0.clone().ok_or(AccessError::CredentialRevoked)?;
            let person = SignedIn::now("person", "org", MembershipRole::Admin);
            Ok(AccessHold::held(person.read(credential).await?, held))
        })
    }
}

struct SeesWhatIsHeld {
    projects: Arc<StandInProjects>,
    issues: Arc<KeptIssueOrigins>,
    members: Arc<()>,
    seen: Mutex<Vec<(&'static str, usize, bool)>>,
}

impl SeesWhatIsHeld {
    fn look(&self, during: &'static str) {
        let holds = Arc::strong_count(&self.members) - 3;
        let turn = !self.issues.turn_is_free();
        self.seen.lock().unwrap().push((during, holds, turn));
    }
}

#[async_trait]
impl MadeProjects for SeesWhatIsHeld {
    fn id(&self, by: &ConversationCaller, owner: &Owner, request_id: &str) -> ChannelId {
        self.projects.id(by, owner, request_id)
    }

    fn offers(&self, agent: AgentId) -> bool {
        self.projects.offers(agent)
    }

    async fn made_before(
        &self,
        by: &ConversationCaller,
        owner: &Owner,
        request_id: &str,
    ) -> Result<bool, NotDone> {
        self.look("asked");
        self.projects.made_before(by, owner, request_id).await
    }

    async fn make(
        &self,
        by: ConversationCaller,
        owner: Owner,
        request_id: String,
        asked: ChannelRequest,
    ) -> Result<Channel, NotDone> {
        self.look("before");
        let made = self.projects.make(by, owner, request_id, asked).await;
        self.look("after");
        made
    }

    async fn place_of(&self, project: &Channel) -> Result<ChannelPlace, NotDone> {
        self.look("placed");
        self.projects.place_of(project).await
    }
}

#[tokio::test]
async fn spec_sessarea_062_members_and_the_turn_are_held_until_a_project_is_made() {
    for (kind, holds) in [("group", 1), ("person", 0)] {
        let mut setup = setup();
        let members = Arc::new(());
        let sees = Arc::new(SeesWhatIsHeld {
            projects: setup.kept.clone(),
            issues: setup.issues.clone(),
            members: members.clone(),
            seen: Mutex::default(),
        });
        setup.area.made = sees.clone();
        setup.area.teams = Some(Arc::new(StillMembers(Some(members.clone()))));
        let owner = json!({ "owner": { "kind": kind, "id": "person" } });
        let told = create(&setup, with(a_create("first"), owner.clone())).await;
        assert_eq!(told.unwrap()["project"]["owner"], owner["owner"]);
        let seen = sees.seen.lock().unwrap().clone();
        let all = ["asked", "before", "after", "placed"];
        assert_eq!(seen, all.map(|during| (during, holds, true)), "{kind}");
        assert!(setup.issues.turn_is_free());
        drop(setup);
        assert_eq!(Arc::strong_count(&members), 2, "{kind}: let go when done");
    }
}

#[tokio::test]
async fn spec_sessarea_062_no_project_for_a_group_that_cannot_be_held() {
    let mut setup = setup();
    setup.area.teams = Some(Arc::new(StillMembers(None)));
    let owner = json!({ "owner": { "kind": "group", "id": "group" } });
    let told = create(&setup, with(a_create("first"), owner)).await;
    assert_eq!(told, Err(("busy", Applied::No)));
    assert!(setup.kept.projects().is_empty());
}

fn an_app() -> Caller {
    let admitted_as = AdmittedAs::App {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: person("person", "org").context().principal_id().clone(),
        project: None,
    };
    admitted(person("app:person:notes", "org"), admitted_as)
}

#[tokio::test]
async fn spec_sessarea_062_a_project_made_before_its_agent_left_is_told_again() {
    for caller in [someone(), an_app()] {
        let setup = setup();
        let made = by::<ProjectsCreate>(&setup.area, &caller, a_create("first")).await;
        setup.kept.stop_offering_agents();
        let again = by::<ProjectsCreate>(&setup.area, &caller, a_create("first")).await;
        assert_eq!(again.unwrap()["project"], made.unwrap()["project"]);
        let new = by::<ProjectsCreate>(&setup.area, &caller, a_create("second")).await;
        assert_eq!(new, Err(("invalid_request", Applied::No)));
        setup.kept.refuse(ChannelError::Forbidden);
        let not_theirs = by::<ProjectsCreate>(&setup.area, &caller, a_create("second")).await;
        assert_eq!(not_theirs, Err(("not_allowed", Applied::No)));
    }
}

#[tokio::test]
async fn spec_sessarea_062_an_app_cannot_choose_where_issues_come_from() {
    let setup = setup();
    let app = an_app();
    let issues = with(a_create("first"), json!({ "issues": { "kind": "nessa" } }));
    let told = by::<ProjectsCreate>(&setup.area, &app, issues).await;
    assert_eq!(told, Err(("not_allowed", Applied::No)));
    let made = by::<ProjectsCreate>(&setup.area, &app, a_create("first")).await;
    let id = made.unwrap()["project"]["projectId"].clone();
    let id = ChannelId::new(id.as_str().unwrap()).unwrap();
    let owner = setup.kept.projects()[0].owner().clone();
    let repository = GithubRepo::parse("acme/app").unwrap();
    let kind = setup.issues.set_aside(&owner, &id, &repository).await;
    setup.issues.arm(&owner, &id, kind.unwrap()).await;
    let again = by::<ProjectsCreate>(&setup.area, &app, a_create("first")).await;
    assert_eq!(again.unwrap()["issues"], Value::Null);
}

#[tokio::test]
async fn spec_sessarea_062_an_agent_that_is_not_offered_is_refused_before_github_is_asked() {
    let setup = setup();
    setup
        .issues
        .refuse(SourceRefused::Source(SourceError::NotFound));
    let agents = AgentRegistry::compiled();
    let other = agents.ids().find(|agent| *agent != offered_agent());
    let other = other.unwrap();
    let issues = json!({ "issues": { "kind": "github", "repository": "acme/app" },
        "agent": other.name() });
    let told = create(&setup, with(a_create("first"), issues)).await;
    assert_eq!(told, Err(("invalid_request", Applied::No)));
}

#[tokio::test]
async fn spec_threadbranch_003_over_the_gateway() {
    let setup = setup();
    let project = a_project(&setup).await;
    let off = call(&setup.area, "projects.setOwnBranches", &project).await;
    let off = off.unwrap();
    assert_eq!(off["project"]["ownBranches"], false);
    assert_eq!(off["project"]["coordinatorOn"], true);
    let none = call(&setup.area, "projects.setOwnBranches", "default").await;
    assert_eq!(none, Err(("not_allowed", Applied::No)));
}

#[tokio::test]
async fn spec_sessarea_063_settings_and_home_are_changed_and_told() {
    let setup = setup();
    let project = a_project(&setup).await;
    let off = call(&setup.area, "projects.setCoordinator", &project).await;
    assert_eq!(off.unwrap()["project"]["coordinatorOn"], false);
    let none = call(&setup.area, "projects.setCoordinator", "default").await;
    assert_eq!(none, Err(("not_allowed", Applied::No)));
    let set = call(&setup.area, "projects.setDefaults", &project).await;
    assert_eq!(set.unwrap()["project"]["model"], "other");

    let to = |version: u64, home: Value| {
        let params = json!({ "projectId": project, "requestId": "home",
            "ifRevision": version, "home": home });
        by::<ProjectsSetHome>(&setup.area, OnceCaller::get(), params)
    };
    let twin = json!({ "box": BOX, "project": "ch_bbbbbbbbbb" });
    let none = to(0, twin.clone()).await;
    assert_eq!(none, Err(("box_not_found", Applied::No)));
    setup.kept.put_box(BOX);
    let moved = to(0, twin.clone()).await.unwrap();
    let place = json!({ "revision": 1, "homeBox": BOX, "twins": [twin] });
    assert_eq!(moved["project"]["place"], place);
    let stale = to(0, json!(null)).await;
    assert_eq!(stale, Err(("revision_moved", Applied::No)));
    let wrong = to(1, json!({ "box": "box", "project": "ch_bbbbbbbbbb" })).await;
    assert_eq!(wrong, Err(("invalid_request", Applied::No)));
}

struct OnceCaller;

impl OnceCaller {
    fn get() -> &'static Caller {
        static CALLER: std::sync::OnceLock<Caller> = std::sync::OnceLock::new();
        CALLER.get_or_init(someone)
    }
}

#[tokio::test]
async fn spec_sessarea_064_an_icon_is_told_or_is_none() {
    let setup = setup();
    let project = a_project(&setup).await;
    let none = call(&setup.area, "projects.getIcon", &project).await;
    assert_eq!(none, Ok(json!({ "icon": null })));
    let id = ChannelId::new(&project).unwrap();
    setup.kept.put_icon(&id, b"<svg/>");
    let icon = call(&setup.area, "projects.getIcon", &project)
        .await
        .unwrap();
    assert_eq!(icon["icon"]["mediaType"], "image/svg+xml");
    assert_eq!(icon["icon"]["data"], "PHN2Zy8+");
}

#[tokio::test]
async fn spec_sessarea_065_a_folder_is_packed_read_and_seeded() {
    let setup = setup();
    let project = a_project(&setup).await;
    let id = ChannelId::new(&project).unwrap();
    setup.kept.put_folder(&id, b"abcd");
    let pack = call(&setup.area, "projects.packFolder", &project).await;
    let pack = pack.unwrap()["pack"].clone();
    assert_eq!(
        (&pack["size"], &pack["history"]),
        (&json!(4), &json!(false))
    );
    let read = json!({ "projectId": project, "digest": pack["digest"], "offset": 2 });
    let read = by::<ProjectsReadFolderPack>(&setup.area, &someone(), read).await;
    assert_eq!(read, Ok(json!({ "data": "Y2Q=" })));
    let gone = call(&setup.area, "projects.readFolderPack", &project).await;
    assert_eq!(gone, Err(("folder_pack_gone", Applied::No)));

    let twin = a_twin(&setup).await;
    for (offset, data, told) in [
        (0, "YWI=", json!({ "received": 2, "seeded": false })),
        (2, "Y2Q=", json!({ "received": 4, "seeded": true })),
    ] {
        let part = json!({ "projectId": twin, "requestId": "seed",
            "digest": pack["digest"], "size": 4, "offset": offset, "data": data });
        let part = by::<ProjectsWriteFolderPack>(&setup.area, &someone(), part).await;
        assert_eq!(part, Ok(told));
    }
}

#[tokio::test]
async fn spec_sessarea_065_each_reason_not_to_copy_has_its_code() {
    for (why, told) in [
        (
            CopyRefusal::TooLarge,
            ("project_folder_too_large", Applied::No),
        ),
        (CopyRefusal::Unavailable, ("unavailable", Applied::Unknown)),
    ] {
        let setup = setup();
        let project = a_project(&setup).await;
        setup.kept.refuse(ChannelError::Copy(why));
        let told_of = call(&setup.area, "projects.packFolder", &project).await;
        assert_eq!(told_of, Err(told));
    }
}

#[test]
fn the_area_answers_all_its_methods() {
    let routes = setup().area.routes();
    for method in METHODS {
        assert!(routes.answers(method), "{method}");
    }
}
