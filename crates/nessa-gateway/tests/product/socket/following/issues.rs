use super::super::issues::{issues_with_source, IssueFixture};
use super::*;
use crate::conversation::application::{
    OwnerPhoneDecision, OwnerPhoneOperation, OwnerPhonePolicyEvaluator, OwnerPhonePolicyFacts,
};
use crate::product::library_door::tests::{work_follows, ToIssuesFollow};
use crate::product::IssueAccess;
use async_trait::async_trait;
use nessa_gateway_frame::follows::Admitted;
use nessa_gateway_work::following::{IssueBoardAccess, Issues};
use nessa_auth::{application::owner_moves::OwnerMoves, application::ports::AccessError, application::resource_shares::ShareRole, application::resource_shares::ShareRow, application::resource_shares::ShareRows, application::resource_shares::SharedKind, application::resource_shares::SharedResource};
use nessa_auth::{domain::Owner, domain::OwnerRef, domain::PrincipalId};
use nessa_contract_work::{
    limits::MAX_ISSUE_COUNTS_PROJECTS,
    shapes::{IssueCounts, IssueProjectCount, IssuesFollowParams, IssuesFollowed},
};
use nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator;
use nessa_gateway_follows::contract_tests::{log_contract, LogHarness, SourceHarness};
use nessa_gateway_follows::{Followed, Then};
use nessa_issues::application::{CreateIssue, IssuesService, LinkedWorkReads, Refresh};
use nessa_issues::domain::{
    Actor, CommentBody, Description, GithubIssueRef, Issue, IssueId, Labels, Priority, ProjectId,
    Title,
};
use nessa_issues::infrastructure::cedar::CedarIssuePolicyEvaluator;
use std::sync::atomic::AtomicUsize;

const HIDDEN: &str = "ch_aaaaaaaaaa";

fn ask(value: Value) -> IssuesFollowParams {
    let mut ask = json!({"followId": "tasks"});
    ask.as_object_mut()
        .unwrap()
        .extend(value.as_object().unwrap().clone());
    serde_json::from_value(ask).unwrap()
}

struct Log {
    board: Mutex<IssueFixture>,
    session: AuthenticatedSession,
    ask: Value,
    titles: AtomicUsize,
}

impl Log {
    async fn new(ask: Value) -> Self {
        let board = IssueFixture::new().await;
        Self {
            session: board.session.clone(),
            board: Mutex::new(board),
            ask,
            titles: AtomicUsize::new(0),
        }
    }

    fn service(&self) -> Arc<IssuesService> {
        self.board.lock().unwrap().service.clone()
    }

    fn state(&self) -> ProductRouteState {
        self.board.lock().unwrap().state.clone()
    }

    async fn open(&self, project: &str) -> String {
        let title = format!("task {}", self.titles.fetch_add(1, Ordering::SeqCst));
        let owner = Owner::person(
            self.session.context().organization_id().clone(),
            self.session.context().principal_id().clone(),
        );
        let author = Actor::Person(self.session.context().principal_id().clone());
        create(&self.service(), &owner, &author, project, &title).await;
        format!("\"title\":\"{title}\"")
    }
}

#[async_trait]
impl SourceHarness for Log {
    type Source = Issues;

    async fn follow(&self) -> Issues {
        let state = self.state();
        let door = Arc::new(ToIssuesFollow(IssueAccess::over(state.clone())));
        Issues::open(
            door,
            state.issues.clone(),
            &self.session,
            false,
            &ask(self.ask.clone()),
        )
        .unwrap()
        .0
    }

    fn caller(&self) -> Admitted<Option<IssueBoardAccess>> {
        Admitted {
            session: self.session.clone(),
            proof: Some(IssueBoardAccess::Owner),
        }
    }

    async fn change(&self) -> String {
        self.open("default").await
    }
}

#[async_trait]
impl LogHarness for Log {
    async fn replace_the_store(&self) {
        self.board.lock().unwrap().restart(true);
    }

    async fn change_the_reach(&self) -> bool {
        if self.ask.get("projectId").is_some() {
            return false;
        }
        self.open(HIDDEN).await;
        true
    }
}

async fn create(
    issues: &IssuesService,
    owner: &Owner,
    author: &Actor,
    project: &str,
    title: &str,
) -> Issue {
    let moves = OwnerMoves::default().steady().await;
    let task = CreateIssue {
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
    issues
        .create(owner.clone(), author.clone(), task, &moves)
        .await
        .unwrap()
}

#[derive(Default)]
struct Shown {
    titles: Vec<String>,
    issues: Vec<Value>,
    facts: Vec<Value>,
    place: Option<Value>,
    whole: bool,
}

impl Client {
    async fn follow_issues(&mut self, follow: &str, what: Value) -> Value {
        let mut params = json!({"followId": follow});
        params
            .as_object_mut()
            .unwrap()
            .extend(what.as_object().unwrap().clone());
        self.ask("issues.follow", params).await
    }

    async fn shown_until(
        &mut self,
        follow: &str,
        mut done: impl FnMut(&Shown, &Value) -> bool,
    ) -> Shown {
        let mut shown = Shown::default();
        loop {
            let told = self.told(follow).await;
            assert_eq!(told["event"], "follows.changed", "{told}");
            let payload = &told["payload"];
            shown.whole |= payload["whole"] == true;
            if !payload["place"].is_null() {
                shown.place = Some(payload["place"].clone());
            }
            let change = &payload["change"];
            if !change["issue"].is_null() {
                let issue = change["issue"].clone();
                shown
                    .titles
                    .push(issue["title"].as_str().unwrap().to_owned());
                shown.issues.push(issue);
            } else if !change.is_null() {
                shown.facts.push(change.clone());
            }
            if done(&shown, payload) {
                return shown;
            }
        }
    }

    async fn all_now(&mut self, follow: &str) -> Shown {
        self.shown_until(follow, |_, payload| payload["more"] != true)
            .await
    }

    async fn shown_with(&mut self, follow: &str, title: &str) -> Shown {
        self.shown_until(follow, |shown, _| {
            shown.titles.iter().any(|told| told == title)
        })
        .await
    }
}

fn default_project() -> Value {
    json!({"projectId": "default"})
}

fn after(shown: &Shown) -> Value {
    json!({"projectId": "default", "after": shown.place})
}

#[tokio::test]
async fn spec_follow_025_the_tasks_of_a_project_keep_what_every_source_promises() {
    log_contract(&Log::new(default_project()).await).await;
}

#[tokio::test]
async fn spec_follow_025_the_tasks_of_every_project_keep_what_every_source_promises() {
    log_contract(&Log::new(json!({})).await).await;
}

#[tokio::test]
async fn spec_follow_025_ten_thousand_tasks_come_whole() {
    let fixture = IssueFixture::new().await;
    const COUNT: usize = 10_000;
    for n in 0..COUNT {
        fixture.open(&format!("issue {n}")).await;
    }
    let mut client = fixture.connect();
    client.follow_issues("tasks", default_project()).await;
    let shown = client.all_now("tasks").await;
    let told: std::collections::HashSet<_> = shown.titles.iter().collect();
    assert_eq!((shown.titles.len(), told.len()), (COUNT, COUNT));
    assert!(shown.whole);
    assert!(shown
        .issues
        .iter()
        .all(|issue| issue.get("description").is_none()));
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_tasks_go_on_after_a_restart_and_start_over_in_a_new_store() {
    let mut fixture = IssueFixture::new().await;
    let first = fixture.open("first").await;
    let mut client = fixture.connect();
    client.follow_issues("tasks", default_project()).await;
    let shown = client.all_now("tasks").await;
    assert!(shown.whole);
    assert_eq!(shown.titles, ["first"]);
    let second = fixture.open("second").await;
    let shown = client.shown_with("tasks", "second").await;
    assert_eq!((shown.whole, shown.titles.len()), (false, 1));
    client.close().await;

    fixture.retitle(&first, "first, renamed").await;
    fixture.restart(false);
    let mut client = fixture.connect();
    client.follow_issues("tasks", after(&shown)).await;
    let shown = client.all_now("tasks").await;
    assert_eq!(
        (shown.whole, shown.titles.as_slice()),
        (false, ["first, renamed".to_owned()].as_slice())
    );
    fixture.retitle(&second, "second, renamed").await;
    let shown = client.shown_with("tasks", "second, renamed").await;
    client.close().await;

    fixture.restart(true);
    fixture.open("after recreate").await;
    let mut client = fixture.connect();
    client.follow_issues("tasks", after(&shown)).await;
    let shown = client.all_now("tasks").await;
    assert!(shown.whole);
    assert_eq!(shown.titles, ["after recreate"]);
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_old_closed_tasks_are_left_out_of_a_start_and_told_when_they_change() {
    let fixture = IssueFixture::new().await;
    let old = fixture.open("Closed").await;
    fixture.close(&old).await;
    fixture.open("Open").await;
    let mut client = fixture.connect();
    let recent = json!({"projectId": "default", "closedSince": 4_102_444_800_000_u64});
    client.follow_issues("tasks", recent.clone()).await;
    let shown = client.all_now("tasks").await;
    assert_eq!(shown.titles, ["Open"]);
    fixture.retitle(&old, "Closed, renamed").await;
    let shown = client.shown_with("tasks", "Closed, renamed").await;
    assert_eq!(shown.issues.last().unwrap()["status"], "done");
    let mut longer = after(&shown);
    longer["closedSince"] = json!(0);
    client.follow_issues("every", longer).await;
    let every = client.all_now("every").await;
    assert!(every.whole, "a longer look back starts over");
    assert_eq!(every.titles, ["Open", "Closed, renamed"]);
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_a_task_moves_with_its_comments_and_its_sub_tasks() {
    let fixture = IssueFixture::new().await;
    let parent = fixture.open("parent").await;
    let child = fixture.open_under("child", Some(&parent)).await;
    let mut client = fixture.connect();
    client.follow_issues("tasks", default_project()).await;
    let first = client.all_now("tasks").await;
    let standing = first.issues.iter().find(|issue| issue["title"] == "parent");
    let entries = standing.unwrap()["entryCount"].as_u64();
    let body = "x".repeat(CommentBody::MAX_BYTES);
    let comment = json!({"requestId": "say", "issueId": parent.id.as_str(), "body": body, "intent": "note"});
    client.send("say", "issues.addComment", comment);
    let commented = client
        .shown_until("tasks", |shown, _| {
            shown
                .issues
                .iter()
                .any(|issue| issue["title"] == "parent" && issue["entryCount"].as_u64() > entries)
        })
        .await;
    assert!(!json!(commented.issues).to_string().contains("xxx"));
    fixture.close(&child).await;
    client
        .shown_until("tasks", |shown, _| {
            shown
                .issues
                .iter()
                .any(|issue| issue["title"] == "parent" && issue["doneChildren"] == 1)
        })
        .await;
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_a_follow_of_every_project_counts_and_shows_only_what_the_person_may_read()
{
    let fixture = IssueFixture::new().await;
    let kept = fixture.open("Mine").await;
    fixture.open("Also mine").await;
    let hidden = fixture.open_in(HIDDEN, "Not a project of theirs").await;
    let counted =
        |open: u64| json!({"counts": {"projects": [{"projectId": "default", "open": open}]}});
    let mut client = fixture.connect();
    client.follow_issues("tasks", json!({})).await;
    let shown = client.all_now("tasks").await;
    assert_eq!(shown.titles, ["Mine", "Also mine"]);
    assert_eq!(shown.facts, [counted(2)]);
    let children = json!({"parentIssueId": hidden.id.as_str()});
    let children = client.ask("issues.listChildren", children).await;
    assert_eq!(children["error"]["code"], "not_allowed", "{children}");

    fixture.close(&kept).await;
    fixture.open_in(HIDDEN, "Hidden again").await;
    let shown = client
        .shown_until("tasks", |shown, _| {
            shown.facts.last() == Some(&counted(1))
                && shown.issues.iter().any(|issue| issue["status"] == "done")
        })
        .await;
    assert!(shown
        .issues
        .iter()
        .all(|issue| issue["projectId"] == "default"));
    client.nothing_told("tasks").await;
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_a_null_is_no_answer_to_what_to_follow() {
    let fixture = IssueFixture::new().await;
    let mut client = fixture.connect();
    for field in ["projectId", "owner", "closedSince"] {
        let reply = client.follow_issues("tasks", json!({field: null})).await;
        assert_eq!(
            reply["error"]["code"], "invalid_request",
            "{field}: {reply}"
        );
    }
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_counts_of_as_many_projects_as_there_can_be_fit_one_frame() {
    let projects = (0..MAX_ISSUE_COUNTS_PROJECTS).map(|_| IssueProjectCount {
        project_id: "ch_aaaaaaaaaa".to_owned(),
        open: 9_007_199_254_740_991,
    });
    let counts = IssuesFollowed {
        issue: None,
        source: None,
        source_unreadable: None,
        counts: Some(IssueCounts {
            projects: projects.collect(),
        }),
        github: None,
    };
    let bytes = serde_json::to_vec(&counts).unwrap().len();
    assert!(bytes + 1_024 < MAX_PAYLOAD_BYTES as usize, "{bytes}");
}

#[tokio::test]
async fn spec_follow_025_what_nobody_announces_is_looked_at_each_minute() {
    for (what, looks) in [
        (json!({}), Some(Duration::from_secs(60))),
        (default_project(), None),
    ] {
        let log = Log::new(what).await;
        let read = log.follow().await.read(&log.caller(), None).await;
        let Then::Rest { look_again, .. } = read.ok().unwrap().then else {
            panic!("an empty log rests")
        };
        assert_eq!(look_again, looks);
    }
}

#[tokio::test]
async fn spec_follow_026_a_gateway_without_tasks_says_so_for_good() {
    let (state, authority) = fixture(MembershipRole::Member);
    grants(&authority, &["sessions.history", "issues.read"]);
    let session = authenticate(&state).await;
    let mut client = connect(state, &session);
    client.follow_issues("tasks", json!({})).await;
    assert_eq!(refusal(&client.told("tasks").await), "not_supported");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_025_a_task_s_sub_tasks_are_read_in_pages() {
    let fixture = IssueFixture::new().await;
    let parent = fixture.open("parent").await;
    for n in 0..300 {
        fixture
            .open_under(&format!("child {n}"), Some(&parent))
            .await;
    }
    fixture.open("not a child").await;
    let mut client = fixture.connect();
    let mut titles = Vec::new();
    let mut cursor = None;
    loop {
        let mut params = json!({"parentIssueId": parent.id.as_str()});
        if let Some(cursor) = cursor.take() {
            params["after"] = cursor;
        }
        let reply = client.ask("issues.listChildren", params).await;
        assert_eq!(reply["ok"], true, "{reply}");
        let page = &reply["payload"];
        for issue in page["items"].as_array().unwrap() {
            titles.push(issue["title"].as_str().unwrap().to_owned());
        }
        if page["complete"] == true {
            assert!(page.get("next").is_none(), "{page}");
            break;
        }
        cursor = Some(page["next"].clone());
    }
    let expected: Vec<_> = (0..300).map(|n| format!("child {n}")).collect();
    assert_eq!(titles, expected);
    let stranger = IssueId::mint();
    let gone = client
        .ask("issues.listChildren", json!({"parentIssueId": stranger.as_str()}))
        .await;
    assert_eq!(gone["error"]["code"], "issue_not_found", "{gone}");
    client.close().await;
}
async fn github_moves(
    issues: &IssuesService,
    linked: &LinkedWorkReads,
    board: &Owner,
    author: &Actor,
    title: &str,
) -> Issue {
    let linked_issue = create(issues, board, author, "default", title).await;
    linked
        .read(
            board,
            &linked_issue.project,
            &linked_issue.id,
            &[GithubIssueRef::parse("nessalabs/nessa-agent#7").unwrap()],
            Refresh::Now,
        )
        .await
        .unwrap();
    linked.github_event("nessalabs", "nessa-agent");
    linked_issue
}

fn facts_named<'a>(shown: &'a Shown, name: &str) -> Vec<&'a Value> {
    shown
        .facts
        .iter()
        .filter(|fact| !fact[name].is_null())
        .collect()
}

#[tokio::test]
async fn spec_follow_025_the_owner_is_told_the_projects_source_and_its_github_work() {
    let mut fixture = IssueFixture::new().await;
    let policy = CedarIssuePolicyEvaluator::new().unwrap();
    let (service, linked) = issues_with_source(&fixture.path, policy);
    fixture.service = service;
    fixture.state = fixture.state.clone().with_issues(fixture.service.clone());
    let mut client = fixture.connect();
    client.follow_issues("tasks", default_project()).await;
    let shown = client.all_now("tasks").await;
    assert_eq!(
        facts_named(&shown, "source")[0]["source"]["source"]["kind"],
        "nessa"
    );
    assert_eq!(
        facts_named(&shown, "github")[0]["github"]["reads"],
        json!([])
    );
    let (owner, author) = (fixture.owner(), fixture.author());
    let moved = github_moves(&fixture.service, &linked, &owner, &author, "Linked").await;
    fixture.open("Wake").await;
    let shown = client
        .shown_until("tasks", |shown, payload| {
            let mut told = facts_named(shown, "github").into_iter();
            payload["more"] != true && told.any(|fact| fact["github"]["reads"] != json!([]))
        })
        .await;
    let reads = facts_named(&shown, "github").last().unwrap()["github"]["reads"].clone();
    assert_eq!(reads[0]["issueId"], moved.id.as_str());
    let mark = reads[0]["mark"].as_u64().unwrap();
    client.close().await;
    let mut client = fixture.connect();
    client.follow_issues("tasks", after(&shown)).await;
    let shown = client.all_now("tasks").await;
    assert!(!shown.whole);
    let again = &facts_named(&shown, "github")[0]["github"]["reads"][0];
    assert_eq!(again["mark"], mark, "the same work has the same mark");
    client.close().await;
}

pub(super) struct PhoneFeed {
    pub(super) state: ProductRouteState,
    pub(super) phone: nessa_conversation_stores::owner_phone_test_support::Fixture,
    issues: Arc<IssuesService>,
    linked: Arc<LinkedWorkReads>,
    _directory: TempDir,
}

struct UnsureOfSources(CedarOwnerPhonePolicyEvaluator);

impl OwnerPhonePolicyEvaluator for UnsureOfSources {
    fn evaluate(
        &self,
        facts: OwnerPhonePolicyFacts<'_>,
    ) -> Result<OwnerPhoneDecision, AccessError> {
        if let OwnerPhoneOperation::ProductMethod {
            method: "issues.getSource",
            ..
        } = facts.operation
        {
            return Err(AccessError::Unavailable);
        }
        self.0.evaluate(facts)
    }
}

pub(super) async fn phone_feed(policy: Arc<dyn OwnerPhonePolicyEvaluator>) -> PhoneFeed {
    use crate::conversation::application::ConversationLimits;
    use crate::conversation_test_support::{self, EveryConversationGranted};
    use nessa_conversation_stores::owner_phone_test_support::{
        fixture as paired_phone, ActualHolding,
    };

    let phone = paired_phone().await;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let (issues, linked) = issues_with_source(
        &private.join("issues.sqlite3"),
        CedarIssuePolicyEvaluator::new().unwrap(),
    );
    let (_, _, repository, _) = conversation_test_support::fixture(ConversationLimits::default());
    let clock = Arc::new(crate::product::owner_phone::routes_tests::channel::FixedClock);
    let state = crate::product::ProductRouteState::new(
        nessa_auth::domain::ResourceId::new("gateway").unwrap(),
        nessa_auth::domain::OrganizationId::new("org").unwrap(),
        nessa_auth::domain::AudienceId::new("gateway").unwrap(),
        crate::product::ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: policy,
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_passive_read(
        phone.receivers.clone(),
        repository,
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    )
    .with_issues(issues.clone());
    let work_opener = work_follows(&state, None);
    let state = state.with_follow_openers(
        nessa_gateway_frame::FollowOpeners::new()
            .and(work_opener)
            .and(Arc::new(nessa_gateway_people::GrantsFollow::new(Some((
                phone.receivers.clone(),
                Arc::new(EveryConversationGranted),
            ))))),
    );
    PhoneFeed {
        state,
        phone,
        issues,
        linked,
        _directory: directory,
    }
}

struct NoLongerFollowed {
    policy: CedarOwnerPhonePolicyEvaluator,
    ended: Arc<std::sync::atomic::AtomicBool>,
}

impl OwnerPhonePolicyEvaluator for NoLongerFollowed {
    fn evaluate(
        &self,
        facts: OwnerPhonePolicyFacts<'_>,
    ) -> Result<OwnerPhoneDecision, AccessError> {
        let follows = matches!(
            facts.operation,
            OwnerPhoneOperation::ProductMethod {
                method: "issues.follow",
                ..
            }
        );
        if follows && self.ended.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(OwnerPhoneDecision::Deny { rules: Vec::new() });
        }
        self.policy.evaluate(facts)
    }
}

struct DefaultSharedWith {
    viewer: PrincipalId,
    ended: Arc<AtomicBool>,
}

impl ShareRows for DefaultSharedWith {
    fn reaching(
        &self,
        _: &nessa_auth::domain::OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        let project = resource.kind == SharedKind::Channel && resource.id == "default";
        let shared = project && !self.ended.load(Ordering::SeqCst);
        Ok(shared
            .then(|| ShareRow {
                subject: OwnerRef::Person(self.viewer.clone()),
                role: ShareRole::Read,
                ends_at_ms: None,
            })
            .into_iter()
            .collect())
    }
}

fn phone_owner(
    phone: &nessa_conversation_stores::owner_phone_test_support::Fixture,
) -> (Owner, Actor) {
    let owner = phone.purpose.owner().clone();
    let board = Owner::person(phone.purpose.organization().clone(), owner.clone());
    (board, Actor::Person(owner))
}

#[tokio::test]
async fn spec_follow_026_an_owner_phone_follows_the_tasks_without_their_source_or_github() {
    let PhoneFeed {
        state,
        phone,
        issues,
        linked,
        _directory,
    } = phone_feed(Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap())).await;
    let (board, author) = phone_owner(&phone);
    let mut client = connect(state, &phone.session);
    client.follow_issues("tasks", default_project()).await;
    github_moves(&issues, &linked, &board, &author, "Linked").await;
    create(&issues, &board, &author, "default", "Wake").await;
    let shown = client.shown_with("tasks", "Wake").await;
    assert_eq!(shown.facts, Vec::<Value>::new());
    client.nothing_told("tasks").await;
    for method in ["issues.getSource", "issues.getGithub"] {
        let refused = client.ask(method, default_project()).await;
        assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    }
    client.close().await;
}

#[tokio::test]
async fn spec_follow_026_a_follow_that_can_not_learn_what_it_may_tell_is_asked_for_again() {
    let policy = CedarOwnerPhonePolicyEvaluator::new().unwrap();
    let PhoneFeed {
        state,
        phone,
        _directory,
        ..
    } = phone_feed(Arc::new(UnsureOfSources(policy))).await;
    let mut client = connect(state, &phone.session);
    client.follow_issues("tasks", default_project()).await;
    let told = client.told("tasks").await;
    assert_eq!(told["event"], "follows.ended", "{told}");
    assert_eq!(told["payload"]["again"], true, "{told}");
    assert_eq!(told["payload"]["refusal"]["code"], "unavailable", "{told}");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_026_an_owner_phones_follow_ends_once_its_tasks_are_no_longer_permitted() {
    let ended = Arc::new(AtomicBool::new(false));
    let policy = NoLongerFollowed {
        policy: CedarOwnerPhonePolicyEvaluator::new().unwrap(),
        ended: ended.clone(),
    };
    let PhoneFeed {
        state,
        phone,
        issues,
        _directory,
        ..
    } = phone_feed(Arc::new(policy)).await;
    let (board, author) = phone_owner(&phone);
    let mut client = connect(state, &phone.session);
    client.follow_issues("tasks", default_project()).await;
    create(&issues, &board, &author, "default", "Before").await;
    client.shown_with("tasks", "Before").await;
    ended.store(true, Ordering::SeqCst);
    create(&issues, &board, &author, "default", "After").await;
    assert_eq!(refusal(&client.told("tasks").await), "not_allowed");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_026_a_shared_project_tells_its_tasks_but_not_its_source_or_github() {
    let mut fixture = IssueFixture::new().await;
    let ended = Arc::new(AtomicBool::new(false));
    let shares = DefaultSharedWith {
        viewer: fixture.session.context().principal_id().clone(),
        ended: ended.clone(),
    };
    let policy = CedarIssuePolicyEvaluator::new().unwrap();
    let policy = policy.with_shares(Arc::new(shares));
    let (service, linked) = issues_with_source(&fixture.path, policy);
    fixture.service = service;
    fixture.state = fixture.state.clone().with_issues(fixture.service.clone());
    let sharer = PrincipalId::new("someone-else").unwrap();
    let organization = fixture.session.context().organization_id().clone();
    let board = Owner::person(organization, sharer.clone());
    let author = Actor::Person(sharer);
    let mut client = fixture.connect();
    let theirs = json!({"kind": "person", "id": "someone-else"});
    let shared = json!({"owner": theirs, "projectId": "default"});
    client.follow_issues("tasks", shared).await;
    github_moves(&fixture.service, &linked, &board, &author, "Linked").await;
    create(&fixture.service, &board, &author, "default", "Wake").await;
    let shown = client.shown_with("tasks", "Wake").await;
    assert_eq!(shown.facts, Vec::<Value>::new());
    client.nothing_told("tasks").await;
    for what in [
        json!({"owner": theirs}),
        json!({"owner": theirs, "projectId": HIDDEN}),
    ] {
        client.follow_issues("other", what.clone()).await;
        let told = client.told("other").await;
        assert_eq!(refusal(&told), "issue_not_permitted", "{what}");
    }
    ended.store(true, Ordering::SeqCst);
    client.nothing_told("tasks").await;
    a_minute_later().await;
    assert_eq!(refusal(&client.told("tasks").await), "issue_not_permitted");
    client.close().await;
}

async fn a_minute_later() {
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(61)).await;
    tokio::time::resume();
}

#[tokio::test]
async fn spec_follow_025_a_source_that_can_not_be_read_keeps_nothing_else_back() {
    let mut fixture = IssueFixture::new().await;
    let policy = CedarIssuePolicyEvaluator::new().unwrap();
    let (service, _) = issues_with_source(&fixture.path, policy);
    fixture.service = service;
    fixture.state = fixture.state.clone().with_issues(fixture.service.clone());
    fixture.open("Kept").await;
    let store = nessa_data::local::rusqlite::Connection::open(&fixture.path).unwrap();
    store
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let written = store.execute(
        "INSERT INTO project_sources (organization_id, owner_kind, owner_id, project, kind, state, source_version)
         SELECT organization_id, owner_kind, owner_id, project, 'elsewhere', 'armed', 1 FROM issues LIMIT 1",
        [],
    );
    assert_eq!(written.unwrap(), 1);
    let mut client = fixture.connect();
    client.follow_issues("tasks", default_project()).await;
    let shown = client.all_now("tasks").await;
    assert_eq!(shown.titles, ["Kept"]);
    assert!(facts_named(&shown, "source").is_empty());
    assert_eq!(facts_named(&shown, "sourceUnreadable").len(), 1);
    assert_eq!(facts_named(&shown, "github").len(), 1);
    store.execute("DELETE FROM project_sources", []).unwrap();
    client.nothing_told("tasks").await;
    a_minute_later().await;
    let shown = client
        .shown_until("tasks", |shown, _| !facts_named(shown, "source").is_empty())
        .await;
    assert_eq!(
        facts_named(&shown, "source")[0]["source"]["source"]["kind"],
        "nessa"
    );
    assert!(shown.titles.is_empty());
    client.close().await;
}
