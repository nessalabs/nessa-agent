use super::super::super::subscriptions::following::workflows::{asks, following, StandIn};
use super::*;
use crate::conversation::domain::ChannelId;
use crate::product::MOST_CALLS_WAITING;
use nessa_app_package::{read_record_value, RecordKey, RecordPrefix, RecordWriter};
use nessa_contract_work::methods::{RecordsGet, RecordsGetError};
use nessa_contract_work::shapes::{RecordsGetParams, RecordsGetResult};
use nessa_gateway_follows::contract_tests::{log_contract, LogHarness, SourceHarness};
use nessa_gateway_work::following::{Records, RecordsFollowDoor};
use nessa_gateway_work::records::RecordsArea;
use nessa_installed_apps::record::Expected;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::Semaphore;

const QUIET: Duration = Duration::from_millis(400);

fn notes() -> ExtensionAppId {
    ExtensionAppId::new("notes").unwrap()
}

async fn agent_writes(apps: &InstalledApps, key: &str, value: Value) {
    apps.write_record(
        notes(),
        RecordKey::new(key.to_owned()).unwrap(),
        read_record_value(value.to_string()).unwrap(),
        Expected::Anything,
        RecordWriter::Agent {
            chat: OWN_CHAT.into(),
        },
    )
    .await
    .unwrap();
}

struct Shelf {
    _gateway: Gateway,
    state: ProductRouteState,
}

impl Shelf {
    async fn new() -> Self {
        let gateway = with_an_app_that(PluginRight::RecordsChange).await;
        Self {
            state: gateway.started_unchecked(),
            _gateway: gateway,
        }
    }

    fn apps(&self) -> Arc<InstalledApps> {
        self.state.accounts.apps.clone().unwrap()
    }
}

struct Log {
    shelf: tokio::sync::Mutex<Shelf>,
    caller: AuthenticatedSession,
    written: AtomicUsize,
}

#[async_trait::async_trait]
impl SourceHarness for Log {
    type Source = Records;

    async fn follow(&self) -> Records {
        let prefix = RecordPrefix::new("todo/".to_owned()).unwrap();
        let apps = self
            .shelf
            .lock()
            .await
            .state
            .accounts
            .apps
            .clone()
            .map(|apps| apps as Arc<dyn RecordsFollowDoor>);
        Records::new(apps, notes(), prefix)
    }

    fn caller(&self) -> AuthenticatedSession {
        self.caller.clone()
    }

    async fn change(&self) -> String {
        let key = format!("todo/{}", self.written.fetch_add(1, Ordering::SeqCst));
        let apps = self.shelf.lock().await.apps();
        agent_writes(&apps, "other/one", json!({ "not": "asked for" })).await;
        agent_writes(&apps, &key, json!({ "done": false })).await;
        format!("\"{key}\"")
    }
}

#[async_trait::async_trait]
impl LogHarness for Log {
    async fn replace_the_store(&self) {
        *self.shelf.lock().await = Shelf::new().await;
    }

    async fn change_the_reach(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn spec_follow_042_a_plugins_records_keep_what_every_source_promises() {
    let shelf = Shelf::new().await;
    let (state, _) = fixture(MembershipRole::Admin);
    let caller = authenticate(&state).await;
    log_contract(&Log {
        shelf: tokio::sync::Mutex::new(shelf),
        caller,
        written: AtomicUsize::new(0),
    })
    .await;
}

struct Page(TestPeer);

impl Page {
    async fn open(gateway: &Gateway, state: ProductRouteState) -> Self {
        let (peer, ready) = gateway.sign_in_to(state).await;
        assert_eq!(ready["ok"], true, "{ready}");
        Self(peer)
    }

    fn send(&self, id: &str, method: &str, params: Value) {
        self.0
            .input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": id, "method": method, "params": params })
                    .to_string()
                    .into(),
            )))
            .unwrap();
    }

    async fn next(&mut self) -> Message {
        tokio::time::timeout(Duration::from_secs(10), self.0.output.recv())
            .await
            .expect("a frame in time")
            .expect("an open socket")
    }

    async fn ask(&mut self, id: &str, method: &str, params: Value) -> Value {
        self.send(id, method, params);
        let answered = text(self.next().await);
        assert_eq!(answered["id"], id, "{answered}");
        answered
    }

    async fn told(&mut self) -> Value {
        let told = text(self.next().await);
        assert_eq!(told["event"], "follows.changed", "{told}");
        told["payload"].clone()
    }

    async fn ended(&mut self) -> Value {
        let told = text(self.next().await);
        assert_eq!(told["event"], "follows.ended", "{told}");
        told["payload"].clone()
    }

    async fn quiet(&mut self) {
        let more = tokio::time::timeout(QUIET, self.0.output.recv()).await;
        assert!(more.is_err(), "{more:?}");
    }
}

fn with_records(state: ProductRouteState) -> ProductRouteState {
    let apps = state.accounts.apps.clone();
    state.with_areas(RecordsArea { apps }.routes())
}

fn code(answered: &Value) -> &str {
    answered["error"]["code"].as_str().unwrap_or("answered")
}

#[tokio::test]
async fn spec_follow_042_a_plugins_page_is_told_what_itself_and_an_agent_write() {
    let gateway = with_an_app_that(PluginRight::RecordsChange).await;
    let state = with_records(gateway.started_unchecked());
    let apps = state.accounts.apps.clone().unwrap();
    agent_writes(&apps, "todo/a", json!(1)).await;
    agent_writes(&apps, "else/b", json!(2)).await;
    let mut page = Page::open(&gateway, state).await;
    let follow = json!({ "followId": "todo", "prefix": "todo/" });
    let answered = page.ask("f1", "records.follow", follow).await;
    assert_eq!(answered["ok"], true, "{answered}");
    let start = page.told().await;
    assert_eq!(start["whole"], true, "{start}");
    assert_eq!(start["change"]["key"], "todo/a", "{start}");
    assert_eq!(start["change"]["sessionId"], OWN_CHAT, "{start}");

    agent_writes(&apps, "todo/c", json!(3)).await;
    let changed = page.told().await;
    assert_eq!(changed["change"]["key"], "todo/c", "{changed}");
    assert!(changed["whole"].is_null(), "{changed}");
    let place = changed["place"].clone();

    let own = json!({ "key": "todo/a", "json": "4" });
    page.send("s1", "records.set", own);
    let (mut set, mut heard) = (Value::Null, Value::Null);
    for _ in 0..2 {
        let frame = text(page.next().await);
        match frame["type"].as_str() {
            Some("res") => set = frame,
            _ => heard = frame["payload"].clone(),
        }
    }
    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(heard["change"]["json"], "4", "{heard}");

    agent_writes(&apps, "else/b", json!(5)).await;
    let again = json!({ "followId": "again", "prefix": "todo/", "after": place });
    page.send("f2", "records.follow", again);
    let mut resumed = Value::Null;
    for _ in 0..3 {
        let frame = text(page.next().await);
        if frame["payload"]["followId"] == "again" {
            resumed = frame["payload"].clone();
            break;
        }
    }
    assert!(resumed["whole"].is_null(), "{resumed}");
    assert_eq!(resumed["change"]["json"], "4", "{resumed}");
}

#[tokio::test]
async fn spec_follow_042_a_deletion_starts_again_and_a_stop_tells_nothing_more() {
    let gateway = with_an_app_that(PluginRight::RecordsChange).await;
    let state = with_records(gateway.started_unchecked());
    let apps = state.accounts.apps.clone().unwrap();
    agent_writes(&apps, "a", json!(1)).await;
    agent_writes(&apps, "b", json!(2)).await;
    let mut page = Page::open(&gateway, state).await;
    let opened = page
        .ask("f1", "records.follow", json!({ "followId": "all" }))
        .await;
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(page.told().await["change"]["key"], "a");
    assert_eq!(page.told().await["change"]["key"], "b");
    page.send("d1", "records.delete", json!({ "key": "a" }));
    let mut started = Value::Null;
    for _ in 0..2 {
        let frame = text(page.next().await);
        if frame["type"] == "event" {
            started = frame["payload"].clone();
        }
    }
    assert_eq!(started["whole"], true, "{started}");
    assert_eq!(started["change"]["key"], "b", "{started}");
    let stopped = page
        .ask("x1", "follows.stop", json!({ "followId": "all" }))
        .await;
    assert_eq!(stopped["ok"], true, "{stopped}");
    agent_writes(&apps, "c", json!(3)).await;
    page.quiet().await;
}

#[tokio::test]
async fn spec_follow_041_a_plugin_follows_only_what_its_rights_let_it_read() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let state = with_records(gateway.started_unchecked());
    let mut page = Page::open(&gateway, state).await;
    for method in [
        "agents.follow",
        "sessions.follow",
        "sessions.followView",
        "artifacts.follow",
        "issues.follow",
        "sessions.followList",
        "grants.follow",
        "workflows.followList",
        "workflowRuns.followList",
        "workflowRuns.followView",
    ] {
        let params = json!({ "followId": "f", "sessionId": OWN_CHAT });
        let refused = page.ask(method, method, params).await;
        assert_eq!(code(&refused), "not_allowed", "{method}: {refused}");
        assert_eq!(refused["error"]["applied"], "no", "{method}: {refused}");
    }
    let records = gateway.journal.settled(11).await;
    assert_eq!(denials(&records).len(), 10);
    page.quiet().await;
}

#[tokio::test]
async fn spec_follow_041_a_plugin_no_longer_let_in_is_told_nothing_more() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let state = with_records(gateway.started());
    let apps = state.accounts.apps.clone().unwrap();
    let mut page = Page::open(&gateway, state).await;
    page.ask("f1", "records.follow", json!({ "followId": "all" }))
        .await;
    assert_eq!(page.told().await["whole"], true);
    gateway.rule("b1", true);
    agent_writes(&apps, "secret", json!("not for a blocked plugin")).await;
    loop {
        match page.next().await {
            Message::Text(told) => assert!(!told.contains("secret"), "{told}"),
            close => {
                assert_eq!(closed_for(close), "authorization_lost");
                break;
            }
        }
    }
}

struct Slow(Arc<Semaphore>);

#[async_trait::async_trait]
impl Handle<RecordsGet> for Slow {
    async fn handle(
        &self,
        _: &Caller,
        _: RecordsGetParams,
    ) -> Result<RecordsGetResult, Refused<RecordsGetError>> {
        let _done = self.0.acquire().await.unwrap();
        Ok(RecordsGetResult { record: None })
    }
}

#[tokio::test]
async fn spec_follow_043_a_call_under_way_holds_up_no_follow_and_calls_keep_their_order() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let gate = Arc::new(Semaphore::new(0));
    let state = gateway
        .started_unchecked()
        .with_areas(Routes::new().on::<RecordsGet, _>(&Arc::new(Slow(gate.clone()))));
    let apps = state.accounts.apps.clone().unwrap();
    let mut page = Page::open(&gateway, state).await;
    page.send("slow", "records.get", json!({ "key": "a" }));
    page.send("next", "records.get", json!({ "key": "b" }));
    let opened = page
        .ask("f1", "records.follow", json!({ "followId": "all" }))
        .await;
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(page.told().await["whole"], true);
    agent_writes(&apps, "a", json!(1)).await;
    assert_eq!(page.told().await["change"]["key"], "a");
    let stopped = page
        .ask("x1", "follows.stop", json!({ "followId": "all" }))
        .await;
    assert_eq!(stopped["ok"], true, "{stopped}");
    page.quiet().await;
    gate.add_permits(2);
    assert_eq!(text(page.next().await)["id"], "slow");
    assert_eq!(text(page.next().await)["id"], "next");
}

#[tokio::test]
async fn spec_manage_008_it_is_answered_while_a_slow_call_runs_and_the_queue_is_full() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let gate = Arc::new(Semaphore::new(0));
    let state = gateway
        .started_unchecked()
        .with_areas(Routes::new().on::<RecordsGet, _>(&Arc::new(Slow(gate.clone()))));
    let mut page = Page::open(&gateway, state).await;
    page.send("slow", "records.get", json!({ "key": "a" }));
    let alive = page.ask("alive", "connection.get", json!({})).await;
    assert_eq!(alive["ok"], true, "{alive}");
    for call in 0..MOST_CALLS_WAITING {
        page.send(&format!("w{call}"), "records.get", json!({ "key": "a" }));
    }
    let over = page.ask("over", "records.get", json!({ "key": "a" })).await;
    assert_eq!(code(&over), "busy", "{over}");
    assert_eq!(over["error"]["applied"], "no", "{over}");
    let still = page.ask("still", "connection.get", json!({})).await;
    assert_eq!(still["ok"], true, "{still}");
    let wrong = page.ask("wrong", "connection.get", json!({ "a": 1 })).await;
    assert_eq!(code(&wrong), "invalid_request", "{wrong}");
    gate.add_permits(1);
    assert_eq!(text(page.next().await)["id"], "slow");
    for call in 0..MOST_CALLS_WAITING {
        assert_eq!(text(page.next().await)["id"], format!("w{call}"));
    }
    assert!(denials(&gateway.journal.settled(0).await).is_empty());
}

#[tokio::test]
async fn spec_follow_043_a_blocked_plugin_ends_while_a_call_is_under_way() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let gate = Arc::new(Semaphore::new(0));
    let state = gateway
        .started()
        .with_areas(Routes::new().on::<RecordsGet, _>(&Arc::new(Slow(gate.clone()))));
    let mut page = Page::open(&gateway, state).await;
    page.send("slow", "records.get", json!({ "key": "a" }));
    gateway.rule("b1", true);
    assert_eq!(closed_for(page.next().await), "authorization_lost");
}

#[tokio::test]
async fn spec_follow_044_a_plugin_follows_the_tasks_of_its_own_project_and_no_other() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let mut page = Page::open(&gateway, board.state.clone()).await;
    let refused = page
        .ask(
            "f0",
            "issues.follow",
            json!({ "followId": "other", "projectId": board.another }),
        )
        .await;
    assert_eq!(code(&refused), "not_allowed", "{refused}");
    let opened = page
        .ask("f1", "issues.follow", json!({ "followId": "own" }))
        .await;
    assert_eq!(opened["ok"], true, "{opened}");
    let start = page.told().await;
    assert_eq!(start["whole"], true, "{start}");
    assert_eq!(start["change"]["issue"]["title"], "own", "{start}");
    page.send(
        "c1",
        "issues.create",
        json!({ "requestId": "made", "projectId": board.own, "title": "made by the plugin" }),
    );
    for _ in 0..8 {
        let frame = text(page.next().await);
        assert!(!frame.to_string().contains("another"), "{frame}");
        assert_ne!(frame["ok"], false, "{frame}");
        if frame["payload"]["change"]["issue"]["title"] == "made by the plugin" {
            return;
        }
    }
    panic!("the new task was not told");
}

#[tokio::test]
async fn spec_follow_044_a_plugin_with_no_project_follows_no_tasks() {
    let gateway = with_an_app_that(PluginRight::IssuesRead).await;
    let state = with_work_areas(gateway.started_unchecked());
    let mut page = Page::open(&gateway, state).await;
    let refused = page
        .ask("f1", "issues.follow", json!({ "followId": "own" }))
        .await;
    assert_eq!(code(&refused), "not_allowed", "{refused}");
    assert_eq!(
        denials(&gateway.journal.settled(2).await),
        ["issues.follow"]
    );
}

#[tokio::test]
async fn spec_follow_041_a_plugin_follows_no_chat_it_may_not_read() {
    let gateway = with_an_app_that(PluginRight::SessionsRead).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let mut page = Page::open(&gateway, board.state.clone()).await;
    for method in ["sessions.follow", "sessions.followView", "turns.followView"] {
        let mut params = json!({ "followId": method, "sessionId": NO_CHAT });
        if method == "turns.followView" {
            params["turnId"] = json!("any");
        }
        let answered = page.ask(method, method, params).await;
        if answered["ok"] == true {
            let ended = page.ended().await;
            assert_eq!(ended["again"], false, "{ended}");
            assert_eq!(ended["refusal"]["code"], "session_not_found", "{ended}");
        } else {
            assert_eq!(code(&answered), "session_not_found", "{answered}");
        }
    }
}

#[tokio::test]
async fn spec_follow_041_a_right_turned_off_ends_the_follow() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let state = with_records(gateway.started());
    let apps = state.accounts.apps.clone().unwrap();
    let mut page = Page::open(&gateway, state).await;
    page.ask("f1", "records.follow", json!({ "followId": "all" }))
        .await;
    assert_eq!(page.told().await["whole"], true);
    gateway.turn_off();
    agent_writes(&apps, "secret", json!("written after the right was off")).await;
    loop {
        match page.next().await {
            Message::Text(told) => assert!(!told.contains("secret"), "{told}"),
            close => {
                assert_eq!(closed_for(close), "credential_revoked");
                break;
            }
        }
    }
}

#[tokio::test]
async fn spec_follow_041_a_plugin_names_an_artifacts_chat() {
    let gateway = with_an_app_that(PluginRight::ArtifactsRead).await;
    let mut page = Page::open(&gateway, gateway.started_unchecked()).await;
    let artifact = json!({ "followId": "f", "artifactId": "0123456789abcdef0123456789abcdef" });
    let refused = page.ask("a1", "artifacts.follow", artifact).await;
    assert_eq!(code(&refused), "invalid_request", "{refused}");
    let in_a_chat = json!({ "followId": "f", "artifactId": "0123456789abcdef0123456789abcdef", "sessionId": NO_CHAT });
    let opened = page.ask("a2", "artifacts.follow", in_a_chat).await;
    assert_eq!(opened["ok"], true, "{opened}");
}

#[tokio::test]
async fn spec_follow_044_a_plugin_that_lost_its_project_follows_no_other() {
    let gateway = with_an_app_that(PluginRight::IssuesReadEverywhere).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let mut page = Page::open(&gateway, board.state.clone()).await;
    for (id, project, title) in [
        ("own", &board.own, "own"),
        ("more", &board.another, "another"),
    ] {
        let follow = json!({ "followId": id, "projectId": project });
        let opened = page.ask(id, "issues.follow", follow).await;
        assert_eq!(opened["ok"], true, "{opened}");
        let start = page.told().await;
        assert_eq!(start["change"]["issue"]["title"], title, "{start}");
    }
    let own = ChannelId::new(&board.own).unwrap();
    assert!(board.channels.remove(&own).await.unwrap());
    issue_made(&board, "told to nobody").await;
    for _ in 0..2 {
        let ended = page.ended().await;
        assert_eq!(ended["again"], false, "{ended}");
        assert_eq!(ended["refusal"]["code"], "not_allowed", "{ended}");
    }
}

#[tokio::test]
async fn spec_follow_044_a_board_that_can_not_be_looked_up_is_no_denial() {
    for away in ["setup", "projects"] {
        let gateway = with_an_app_that(PluginRight::IssuesRead).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let mut page = Page::open(&gateway, board.state.clone()).await;
        let (database, table) = if away == "setup" {
            (gateway.database(), "installed_app_setup")
        } else {
            (
                board.folder.path().join("gateway/channels.sqlite3"),
                "channels",
            )
        };
        nessa_data::local::rusqlite::Connection::open(database)
            .unwrap()
            .execute_batch(&format!("ALTER TABLE {table} RENAME TO away"))
            .unwrap();
        page.send("f1", "issues.follow", json!({ "followId": "own" }));
        assert_eq!(
            closed_for(page.next().await),
            "temporary_unavailable",
            "{away}"
        );
        let records = gateway.journal.settled(2).await;
        assert!(denials(&records).is_empty(), "{away}: {records:?}");
    }
}

async fn issue_made(board: &Board, title: &str) {
    use nessa_auth::application::owner_moves::OwnerMoves;
    use nessa_auth::{domain::Owner, domain::OwnerRef};
    use nessa_issues::application::CreateIssue;
    use nessa_issues::domain::{Actor, Description, Labels, Priority, ProjectId, Title};
    let person = PrincipalId::new("owner").unwrap();
    let owner = Owner::new(
        OrganizationId::new("organization").unwrap(),
        OwnerRef::Person(person.clone()),
    );
    for project in [&board.own, &board.another] {
        let issue = CreateIssue {
            named: None,
            project: ProjectId::new(project).unwrap(),
            title: Title::new(title).unwrap(),
            description: Description::default(),
            priority: Priority::None,
            labels: Labels::default(),
            parent: None,
            external: Vec::new(),
            lead: None,
        };
        let issues = board.state.issues.clone().unwrap();
        issues
            .create(
                owner.clone(),
                Actor::Person(person.clone()),
                issue,
                &OwnerMoves::default().steady().await,
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn spec_workflow_027_a_plugin_follows_its_persons_workflows() {
    let gateway = with_an_app_that(PluginRight::WorkflowsReadEverywhere).await;
    let kept = StandIn::new();
    let state = crate::product::library_door::tests::with_work_follows(
        gateway.started_unchecked(),
        Some(kept.clone()),
    );
    let mut page = Page::open(&gateway, state).await;
    for (method, params, what) in asks() {
        let opened = page.ask(method, method, following(method, &params)).await;
        assert_eq!(opened["ok"], true, "{opened}");
        let told = page.told().await;
        assert_eq!(told["change"]["what"], what, "{told}");
        assert_eq!(told["change"]["of"], "organization/owner", "{told}");
    }
    let written = kept.write();
    for _ in asks() {
        assert_eq!(page.told().await["change"]["written"], written);
    }
}
