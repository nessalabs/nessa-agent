use nessa_auth::application::owner_moves::OwnerMoves;
use super::*;
use nessa_issues::application::{CreateIssue, IssueRef, IssuesService, PersonChange};
use nessa_issues::domain::{Actor, CommentBody, Description, IssueEdit, Labels, Priority, ProjectId, Title};
use nessa_auth::domain::Owner;
use nessa_issues::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock};

struct IssueFixture {
    state: ProductRouteState,
    session: AuthenticatedSession,
    service: Arc<IssuesService>,
    path: std::path::PathBuf,
    _directory: TempDir,
}

fn issues_at(path: &std::path::Path) -> Arc<IssuesService> {
    Arc::new(IssuesService::new(
        Arc::new(LocalIssueStore::open(path).unwrap()),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    ))
}

impl IssueFixture {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("issues.sqlite3");
        let service = issues_at(&path);
        let (state, authority) = fixture(MembershipRole::Member);
        grants(&authority, &nessa_types::permissions::work_and(&["conversation.read"]));
        let state = state.with_issues(service.clone());
        let session = authenticate(&state).await;
        Self {
            state,
            session,
            service,
            path,
            _directory: directory,
        }
    }

    fn restart(&mut self, recreate: bool) {
        if recreate {
            self.path = self.path.with_file_name("issues-recreated.sqlite3");
        }
        self.service = issues_at(&self.path);
        self.state = self.state.clone().with_issues(self.service.clone());
    }

    fn connect(&self) -> Client {
        connect(self.state.clone(), &self.session)
    }

    fn owner(&self) -> Owner {
        let context = self.session.context();
        Owner::person(
            context.organization_id().clone(),
            context.principal_id().clone(),
        )
    }

    fn author(&self) -> Actor {
        Actor::Person(self.session.context().principal_id().clone())
    }

    async fn open(&self, title: &str) -> nessa_issues::domain::Issue {
        self.open_under(title, None).await
    }

    async fn open_under(
        &self,
        title: &str,
        parent: Option<&nessa_issues::domain::Issue>,
    ) -> nessa_issues::domain::Issue {
        self.service
            .create(self.owner(), self.author(), CreateIssue {
                    project: ProjectId::new("default").unwrap(),
                    title: Title::new(title).unwrap(),
                    description: Description::default(),
                    priority: Priority::None,
                    labels: Labels::default(),
                    parent: parent.map(|issue| IssueRef::Id(issue.id.clone())),
                    external: Vec::new(),
                    lead: None,
                }, &OwnerMoves::default().steady().await)
            .await
            .unwrap()
    }

    async fn close(&self, issue: &nessa_issues::domain::Issue) {
        let now = self
            .service
            .issue(self.owner(), IssueRef::Id(issue.id.clone()))
            .await
            .unwrap();
        self.service
            .person_change(self.owner(), self.author(), IssueRef::Id(issue.id.clone()), now.version, PersonChange::Move(nessa_issues::domain::PersonMove::Close), &OwnerMoves::default().steady().await)
            .await
            .unwrap();
    }

    async fn retitle(&self, issue: &nessa_issues::domain::Issue, title: &str) {
        let now = self
            .service
            .issue(self.owner(), IssueRef::Id(issue.id.clone()))
            .await
            .unwrap();
        self.service
            .person_change(self.owner(), self.author(), IssueRef::Id(issue.id.clone()), now.version, PersonChange::Edit(IssueEdit {
                    title: Some(Title::new(title).unwrap()),
                    ..IssueEdit::default()
                }), &OwnerMoves::default().steady().await)
            .await
            .unwrap();
    }
}

pub(super) async fn subscribe(client: &mut Client, after: Option<&Value>) -> (String, Value) {
    let mut params = json!({"projectId": "default"});
    if let Some(after) = after {
        params["after"] = after.clone();
    }
    client.send("feed", "issue.subscribe", params);
    let (reply, _) = client.reply("feed").await;
    assert_eq!(reply["ok"], true, "{reply}");
    let id = reply["payload"]["subscriptionId"]
        .as_str()
        .unwrap()
        .to_owned();
    (id, reply["payload"].clone())
}

async fn titles_until(client: &mut Client, id: &str, title: &str) -> (Vec<String>, Value) {
    let frames = client
        .until(id, |frame| {
            frame["payload"]["issues"]
                .as_array()
                .unwrap()
                .iter()
                .any(|issue| issue["title"] == title)
        })
        .await;
    let titles = frames
        .iter()
        .flat_map(|frame| {
            assert_eq!(frame["event"], "issue.changed");
            frame["payload"]["issues"]
                .as_array()
                .unwrap()
                .iter()
                .map(|issue| issue["title"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    (titles, frames.last().unwrap()["payload"]["cursor"].clone())
}

#[tokio::test]
async fn ten_thousand_issues_page_whole_by_change_and_by_number() {
    let fixture = IssueFixture::new().await;
    const COUNT: usize = 10_000;
    for n in 0..COUNT {
        fixture.open(&format!("issue {n}")).await;
    }
    let mut client = fixture.connect();
    let mut seen = std::collections::HashSet::new();
    let mut before: Option<Value> = None;
    let mut head: Option<Value> = None;
    let mut pages = 0;
    loop {
        let mut params = json!({"projectId": "default"});
        if let Some(before) = &before {
            params["before"] = before.clone();
        }
        client.send("list", "issue.list", params);
        let (reply, _) = client.reply("list").await;
        assert_eq!(reply["ok"], true, "{reply}");
        let payload = &reply["payload"];
        assert!(serde_json::to_vec(&reply).unwrap().len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(payload.get("restarted").is_none(), "{payload}");
        head.get_or_insert_with(|| payload["head"].clone());
        for issue in payload["issues"].as_array().unwrap() {
            assert!(issue.get("description").is_none());
            assert!(seen.insert(issue["issueId"].as_str().unwrap().to_owned()));
        }
        pages += 1;
        if payload["more"] == false {
            break;
        }
        before = Some(payload["before"].clone());
    }
    assert_eq!(seen.len(), COUNT);
    assert!(pages >= COUNT / 256);
    let (id, _) = subscribe(&mut client, None).await;
    let mut numbers = Vec::new();
    let mut cursor: Option<Value> = None;
    loop {
        let mut params = json!({"subscriptionId": id});
        if let Some(cursor) = &cursor {
            params["cursor"] = cursor.clone();
        }
        client.send("page", "issue.page", params);
        let (reply, _) = client.reply("page").await;
        assert_eq!(reply["ok"], true, "{reply}");
        for issue in reply["payload"]["issues"].as_array().unwrap() {
            numbers.push(issue["number"].as_u64().unwrap());
        }
        if reply["payload"]["complete"] == true {
            break;
        }
        cursor = Some(reply["payload"]["cursor"].clone());
    }
    assert_eq!(numbers, (1..=COUNT as u64).collect::<Vec<_>>());
    client.close().await;
}

#[tokio::test]
async fn a_feed_resumes_from_its_cursor_across_a_restart() {
    let mut fixture = IssueFixture::new().await;
    let first = fixture.open("first").await;
    let mut client = fixture.connect();
    let (id, reply) = subscribe(&mut client, None).await;
    assert_eq!(reply["resumed"], false);
    let second = fixture.open("second").await;
    let (titles, cursor) = titles_until(&mut client, &id, "second").await;
    assert_eq!(titles, ["second"]);
    client.close().await;

    fixture.retitle(&first, "first, renamed").await;
    fixture.restart(false);
    let mut client = fixture.connect();
    let (id, reply) = subscribe(&mut client, Some(&cursor)).await;
    assert_eq!(reply["resumed"], true, "{reply}");
    let (titles, _) = titles_until(&mut client, &id, "first, renamed").await;
    assert_eq!(titles, ["first, renamed"]);
    fixture.retitle(&second, "second, renamed").await;
    let (titles, cursor) = titles_until(&mut client, &id, "second, renamed").await;
    assert_eq!(titles, ["second, renamed"]);
    client.close().await;

    fixture.restart(true);
    fixture.open("after recreate").await;
    let mut client = fixture.connect();
    let (_, reply) = subscribe(&mut client, Some(&cursor)).await;
    assert_eq!(reply["resumed"], false, "{reply}");
    assert_ne!(reply["head"]["incarnation"], cursor["incarnation"]);
    client.send(
        "list",
        "issue.list",
        json!({"projectId": "default", "before": cursor}),
    );
    let (listed, _) = client.reply("list").await;
    assert_eq!(listed["payload"]["restarted"], true, "{listed}");
    assert_eq!(listed["payload"]["issues"][0]["title"], "after recreate");
    client.close().await;
}

#[tokio::test]
async fn comments_move_an_issue_in_the_feed_and_the_ack_carries_no_body() {
    let fixture = IssueFixture::new().await;
    let issue = fixture.open("talked about").await;
    let mut client = fixture.connect();
    let (id, _) = subscribe(&mut client, None).await;
    let body = "x".repeat(CommentBody::MAX_BYTES);
    client.send(
        "say",
        "issue.comment",
        json!({"issue": issue.id.as_str(), "body": body, "intent": "note"}),
    );
    let (reply, _) = client.reply("say").await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["payload"].get("body").is_none());
    assert_eq!(reply["payload"]["issueId"], issue.id.as_str());
    let frames = client
        .until(&id, |frame| frame["payload"]["issues"][0]["entryCount"] == 2)
        .await;
    assert_eq!(frames.last().unwrap()["payload"]["issues"][0]["title"], "talked about");
    client.send(
        "text",
        "issue.readText",
        json!({"issue": issue.id.as_str(), "entryId": reply["payload"]["entryId"], "field": "body"}),
    );
    let (text, _) = client.reply("text").await;
    assert_eq!(text["payload"]["bytes"], CommentBody::MAX_BYTES);
    client.close().await;
}

#[tokio::test]
async fn a_parents_sub_issues_page_on_its_feed_and_a_closing_child_moves_the_parent() {
    let fixture = IssueFixture::new().await;
    let parent = fixture.open("parent").await;
    let mut children = Vec::new();
    for n in 0..3 {
        children.push(fixture.open_under(&format!("child {n}"), Some(&parent)).await);
    }
    fixture.open("not a child").await;
    fixture.close(&children[1]).await;
    let mut client = fixture.connect();
    let (id, _) = subscribe(&mut client, None).await;
    client.send(
        "kids",
        "issue.page",
        json!({"subscriptionId": id, "parent": parent.id.as_str()}),
    );
    let (reply, _) = client.reply("kids").await;
    assert_eq!(reply["ok"], true, "{reply}");
    let titles: Vec<_> = reply["payload"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["title"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(titles, ["child 0", "child 1", "child 2"]);
    assert_eq!(reply["payload"]["complete"], true);

    client.send(
        "both",
        "issue.page",
        json!({"subscriptionId": id, "parent": parent.id.as_str(), "closedSince": 0}),
    );
    let (both, _) = client.reply("both").await;
    assert_eq!(both["ok"], false, "{both}");

    let stranger = nessa_issues::domain::IssueId::mint();
    client.send(
        "gone",
        "issue.page",
        json!({"subscriptionId": id, "parent": stranger.as_str()}),
    );
    let (gone, _) = client.reply("gone").await;
    assert_eq!(gone["error"]["code"], "issue_not_found", "{gone}");

    fixture.close(&children[0]).await;
    let frames = client
        .until(&id, |frame| {
            frame["payload"]["issues"]
                .as_array()
                .unwrap()
                .iter()
                .any(|issue| issue["title"] == "parent" && issue["doneChildren"] == 2)
        })
        .await;
    assert!(!frames.is_empty(), "the feed stays open after a refused page");
    client.close().await;
}

impl IssueFixture {
    async fn open_in(&self, project: &str, title: &str) -> nessa_issues::domain::Issue {
        self.service
            .create(self.owner(), self.author(), CreateIssue {
                    project: ProjectId::new(project).unwrap(),
                    title: Title::new(title).unwrap(),
                    description: Description::default(),
                    priority: Priority::None,
                    labels: Labels::default(),
                    parent: None,
                    external: Vec::new(),
                    lead: None,
                }, &OwnerMoves::default().steady().await)
            .await
            .unwrap()
    }
}

async fn counts_until(client: &mut Client, id: &str, want: &Value) -> Vec<Value> {
    client
        .until(id, |frame| {
            frame["event"] == "issue.counts" && &frame["payload"]["projects"] == want
        })
        .await
}

#[tokio::test]
async fn a_feed_of_every_project_counts_and_shows_only_projects_the_person_may_read() {
    let fixture = IssueFixture::new().await;
    let kept = fixture.open("Mine").await;
    fixture.open("Also mine").await;
    let hidden = fixture.open_in("ch_aaaaaaaaaa", "Not a channel of theirs").await;
    let mut client = fixture.connect();
    client.send("feed", "issue.subscribe", json!({}));
    let (reply, _) = client.reply("feed").await;
    assert_eq!(reply["ok"], true, "{reply}");
    let id = reply["payload"]["subscriptionId"]
        .as_str()
        .unwrap()
        .to_owned();
    counts_until(&mut client, &id, &json!([{"projectId": "default", "open": 2}])).await;

    client.send("page", "issue.page", json!({"subscriptionId": id}));
    let (page, _) = client.reply("page").await;
    assert_eq!(page["ok"], true, "{page}");
    let titles: Vec<_> = page["payload"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["title"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(titles, ["Mine", "Also mine"]);

    client.send(
        "child",
        "issue.page",
        json!({"subscriptionId": id, "parent": hidden.id.as_str()}),
    );
    let (child, _) = client.reply("child").await;
    assert_eq!(child["error"]["code"], "issue_not_found", "{child}");

    fixture.close(&kept).await;
    fixture.open_in("ch_aaaaaaaaaa", "Hidden again").await;
    let want = json!([{"projectId": "default", "open": 1}]);
    let (mut counted, mut closed) = (false, false);
    let frames = client
        .until(&id, |frame| {
            if frame["event"] == "issue.counts" {
                counted = frame["payload"]["projects"] == want;
            }
            if frame["event"] == "issue.changed" {
                closed |= frame["payload"]["issues"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|issue| issue["issueId"] == kept.id.as_str() && issue["status"] == "done");
            }
            counted && closed
        })
        .await;
    for frame in &frames {
        if frame["event"] != "issue.changed" {
            continue;
        }
        let issues = frame["payload"]["issues"].as_array().unwrap();
        for issue in issues {
            assert_eq!(issue["projectId"], "default", "{frame}");
        }
        assert_eq!(
            frame["payload"]["cursor"]["changeSeq"],
            issues.last().unwrap()["changeSeq"],
            "{frame}"
        );
    }
    client.quiet(&id).await;
    client.close().await;
}

#[tokio::test]
async fn a_feed_of_every_project_is_refused_a_null_project() {
    let fixture = IssueFixture::new().await;
    let mut client = fixture.connect();
    client.send("feed", "issue.subscribe", json!({"projectId": null}));
    let (reply, _) = client.reply("feed").await;
    assert_eq!(reply["ok"], false, "{reply}");
    client.close().await;
}

#[tokio::test]
async fn a_feed_of_every_project_never_resumes() {
    let fixture = IssueFixture::new().await;
    fixture.open("Mine").await;
    let mut client = fixture.connect();
    client.send("first", "issue.subscribe", json!({}));
    let (first, _) = client.reply("first").await;
    let head = first["payload"]["head"].clone();
    let id = first["payload"]["subscriptionId"].clone();
    client.send("stop", "issue.unsubscribe", json!({"subscriptionId": id}));
    let (stopped, _) = client.reply("stop").await;
    assert_eq!(stopped["ok"], true, "{stopped}");
    client.send("again", "issue.subscribe", json!({"after": head}));
    let (again, _) = client.reply("again").await;
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["payload"]["resumed"], false, "{again}");
    client.send("one", "issue.subscribe", json!({"projectId": "default", "after": head}));
    let (one, _) = client.reply("one").await;
    assert_eq!(one["payload"]["resumed"], true, "{one}");
    client.close().await;
}

struct SignedIn;

impl nessa_issues::application::LinkedWorkSource for SignedIn {
    fn generation(&self) -> Option<nessa_issues::application::SignInMark> {
        Some((1, 1))
    }

    fn read<'a>(
        &'a self,
        _: &'a [nessa_issues::domain::GithubIssueRef],
    ) -> nessa_issues::application::SourceFuture<'a, nessa_issues::domain::LinkedWork> {
        Box::pin(async { Ok(nessa_issues::domain::LinkedWork::default()) })
    }
}

struct Unheard;

impl nessa_issues::application::LinkedWorkNotifier for Unheard {
    fn changed(&self, _: &Owner, _: &ProjectId) {}
}

pub(super) fn issues_with_source(
    path: &std::path::Path,
    policy: CedarIssuePolicyEvaluator,
) -> (
    Arc<IssuesService>,
    Arc<nessa_issues::application::LinkedWorkReads>,
) {
    let store = Arc::new(LocalIssueStore::open(path).unwrap());
    struct Wake(IssuesService);
    impl nessa_issues::application::SourceNotifier for Wake {
        fn source_changed(&self, owner: &Owner, project: &ProjectId) {
            self.0.wake(owner, project);
        }
    }
    let service = IssuesService::new(store.clone(), Arc::new(policy), Arc::new(SystemWallClock));
    let sources = nessa_issues::application::IssueSources::new(
        store.clone(),
        None,
        None,
        Arc::new(SystemWallClock),
        Arc::new(Wake(service.clone())),
    );
    let linked = Arc::new(nessa_issues::application::LinkedWorkReads::new(
        Arc::new(SignedIn),
        Arc::new(SystemWallClock),
        Arc::new(Unheard),
    ));
    let service = service.with_sources(sources).with_linked(linked.clone());
    (Arc::new(service), linked)
}

fn task(title: &str) -> CreateIssue {
    CreateIssue {
        project: ProjectId::new("default").unwrap(),
        title: Title::new(title).unwrap(),
        description: Description::default(),
        priority: Priority::None,
        labels: Labels::default(),
        parent: None,
        external: Vec::new(),
        lead: None,
    }
}

async fn github_moves(
    issues: &IssuesService,
    linked: &nessa_issues::application::LinkedWorkReads,
    board: &Owner,
    author: &Actor,
    title: &str,
) -> nessa_issues::domain::Issue {
    let linked_issue = issues
        .create(
            board.clone(),
            author.clone(),
            task(title),
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    linked
        .read(
            board,
            &linked_issue.project,
            &linked_issue.id,
            &[nessa_issues::domain::GithubIssueRef::parse("nessalabs/nessa-agent#7").unwrap()],
            nessa_issues::application::Refresh::Now,
        )
        .await
        .unwrap();
    linked.github_event("nessalabs", "nessa-agent");
    linked_issue
}

async fn frames_until(client: &mut Client, id: &str, event: &str, title: &str) -> Vec<Value> {
    client
        .until(id, |frame| {
            frame["event"] == event
                && (event != "issue.changed"
                    || frame["payload"]["issues"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|issue| issue["title"] == title))
        })
        .await
}

#[tokio::test]
async fn the_owners_feed_tells_it_the_projects_source_and_its_github_changes() {
    let mut fixture = IssueFixture::new().await;
    let (service, linked) =
        issues_with_source(&fixture.path, CedarIssuePolicyEvaluator::new().unwrap());
    fixture.service = service;
    fixture.state = fixture.state.clone().with_issues(fixture.service.clone());
    let mut client = fixture.connect();
    let (id, _) = subscribe(&mut client, None).await;
    let frames = frames_until(&mut client, &id, "issue.sourceChanged", "").await;
    assert_eq!(frames.last().unwrap()["payload"]["source"]["kind"], "nessa");
    let linked_issue = github_moves(
        &fixture.service,
        &linked,
        &fixture.owner(),
        &fixture.author(),
        "Linked",
    )
    .await;
    fixture.open("Wake").await;
    let frames = frames_until(&mut client, &id, "issue.githubChanged", "").await;
    assert_eq!(
        frames.last().unwrap()["payload"]["issueId"],
        linked_issue.id.as_str()
    );
    client.close().await;
}

struct PhoneFeed {
    state: ProductRouteState,
    phone: nessa_conversation_stores::owner_phone_test_support::Fixture,
    issues: Arc<IssuesService>,
    linked: Arc<nessa_issues::application::LinkedWorkReads>,
    _directory: TempDir,
}

struct UnsureOfSources(nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator);

impl crate::conversation::application::OwnerPhonePolicyEvaluator for UnsureOfSources {
    fn evaluate(
        &self,
        facts: crate::conversation::application::OwnerPhonePolicyFacts<'_>,
    ) -> Result<
        crate::conversation::application::OwnerPhoneDecision,
        nessa_auth::application::ports::AccessError,
    > {
        if let crate::conversation::application::OwnerPhoneOperation::ProductMethod {
            method: "issue.readSource",
            ..
        } = facts.operation
        {
            return Err(nessa_auth::application::ports::AccessError::Unavailable);
        }
        self.0.evaluate(facts)
    }
}

async fn phone_feed(
    policy: Arc<dyn crate::conversation::application::OwnerPhonePolicyEvaluator>,
) -> PhoneFeed {
    use nessa_gateway_machines::agents_test_support::StubAgentProbe;
    use crate::conversation::application::ConversationLimits;
    use crate::conversation_test_support::{self, EveryConversationGranted};
    use nessa_conversation_stores::owner_phone_test_support::{fixture as paired_phone, ActualHolding};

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
            policy: Arc::new(nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.registry.clone(),
            owner_phone_policy: policy,
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agent_probe: Arc::new(StubAgentProbe::answering(false, false)),
        },
    )
    .with_passive_read(
        phone.receivers.clone(),
        repository,
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    )
    .with_issues(issues.clone());
    PhoneFeed {
        state,
        phone,
        issues,
        linked,
        _directory: directory,
    }
}

#[tokio::test]
async fn an_owner_phones_feed_follows_the_owners_tasks_without_the_projects_source_or_github() {
    let PhoneFeed {
        state,
        phone,
        issues,
        linked,
        _directory,
    } = phone_feed(Arc::new(
        nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
    ))
    .await;
    let board = Owner::person(
        phone.purpose.organization().clone(),
        phone.purpose.owner().clone(),
    );
    let author = Actor::Person(phone.purpose.owner().clone());
    let mut client = connect(state, &phone.session);
    let (id, _) = subscribe(&mut client, None).await;
    github_moves(&issues, &linked, &board, &author, "Linked").await;
    issues
        .create(
            board,
            author,
            task("Wake"),
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    let frames = frames_until(&mut client, &id, "issue.changed", "Wake").await;
    assert!(
        frames.iter().all(|frame| frame["event"] == "issue.changed"),
        "{frames:?}"
    );
    client.quiet(&id).await;
    for method in ["issue.readSource", "issue.readGithub"] {
        client.send(method, method, json!({"projectId": "default"}));
        let (refused, _) = client.reply(method).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    }
    client.close().await;
}

#[tokio::test]
async fn a_feed_that_cannot_learn_whether_it_may_send_the_source_ends_rather_than_skip_it() {
    let PhoneFeed {
        state,
        phone,
        _directory,
        ..
    } = phone_feed(Arc::new(UnsureOfSources(
        nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
    )))
    .await;
    let mut client = connect(state, &phone.session);
    let (id, _) = subscribe(&mut client, None).await;
    let frames = frames_until(&mut client, &id, "issue.subscriptionEnded", "").await;
    let ended = frames.last().unwrap();
    assert_eq!(
        ended["payload"]["code"], "temporarily_unavailable",
        "{ended}"
    );
    assert!(
        frames
            .iter()
            .all(|frame| frame["event"] != "issue.sourceChanged"),
        "{frames:?}"
    );
    client.close().await;
}

struct Unsubscribed {
    policy: nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator,
    unsubscribed: Arc<std::sync::atomic::AtomicBool>,
}

impl crate::conversation::application::OwnerPhonePolicyEvaluator for Unsubscribed {
    fn evaluate(
        &self,
        facts: crate::conversation::application::OwnerPhonePolicyFacts<'_>,
    ) -> Result<
        crate::conversation::application::OwnerPhoneDecision,
        nessa_auth::application::ports::AccessError,
    > {
        let subscribe = matches!(
            facts.operation,
            crate::conversation::application::OwnerPhoneOperation::ProductMethod {
                method: "issue.subscribe",
                ..
            }
        );
        if subscribe && self.unsubscribed.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(crate::conversation::application::OwnerPhoneDecision::Deny {
                rules: Vec::new(),
            });
        }
        self.policy.evaluate(facts)
    }
}

#[tokio::test]
async fn an_owner_phones_feed_ends_once_its_tasks_are_no_longer_permitted() {
    let unsubscribed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let PhoneFeed {
        state,
        phone,
        issues,
        _directory,
        ..
    } = phone_feed(Arc::new(Unsubscribed {
        policy: nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
        unsubscribed: unsubscribed.clone(),
    }))
    .await;
    let board = Owner::person(
        phone.purpose.organization().clone(),
        phone.purpose.owner().clone(),
    );
    let author = Actor::Person(phone.purpose.owner().clone());
    let mut client = connect(state, &phone.session);
    let (id, _) = subscribe(&mut client, None).await;
    let moves = OwnerMoves::default().steady().await;
    issues
        .create(board.clone(), author.clone(), task("Before"), &moves)
        .await
        .unwrap();
    frames_until(&mut client, &id, "issue.changed", "Before").await;
    client.quiet(&id).await;
    unsubscribed.store(true, std::sync::atomic::Ordering::SeqCst);
    issues
        .create(board, author, task("After"), &moves)
        .await
        .unwrap();
    let frames = frames_until(&mut client, &id, "issue.subscriptionEnded", "").await;
    let ended = frames.last().unwrap();
    assert_eq!(ended["payload"]["code"], "forbidden", "{ended}");
    assert!(
        frames.iter().all(|frame| frame["event"] != "issue.changed"),
        "{frames:?}"
    );
    client.quiet(&id).await;
    client.close().await;
}

struct DefaultSharedWith(nessa_auth::domain::PrincipalId);

impl nessa_auth::application::resource_shares::ShareRows for DefaultSharedWith {
    fn reaching(
        &self,
        _: &nessa_auth::domain::OrganizationId,
        resource: nessa_auth::application::resource_shares::SharedResource<'_>,
    ) -> Result<
        Vec<nessa_auth::application::resource_shares::ShareRow>,
        nessa_auth::application::ports::AccessError,
    > {
        let project = resource.kind
            == nessa_auth::application::resource_shares::SharedKind::Channel
            && resource.id == "default";
        Ok(project
            .then(|| nessa_auth::application::resource_shares::ShareRow {
                subject: nessa_auth::domain::OwnerRef::Person(self.0.clone()),
                role: nessa_auth::application::resource_shares::ShareRole::Read,
                ends_at_ms: None,
            })
            .into_iter()
            .collect())
    }
}

#[tokio::test]
async fn a_feed_of_a_project_shared_by_someone_else_tells_its_tasks_but_not_its_source_or_github() {
    let mut fixture = IssueFixture::new().await;
    let viewer = fixture.session.context().principal_id().clone();
    let (service, linked) = issues_with_source(
        &fixture.path,
        CedarIssuePolicyEvaluator::new()
            .unwrap()
            .with_shares(Arc::new(DefaultSharedWith(viewer))),
    );
    fixture.service = service;
    fixture.state = fixture.state.clone().with_issues(fixture.service.clone());
    let sharer = nessa_auth::domain::PrincipalId::new("someone-else").unwrap();
    let board = Owner::person(
        fixture.session.context().organization_id().clone(),
        sharer.clone(),
    );
    let author = Actor::Person(sharer);
    let mut client = fixture.connect();
    client.send(
        "feed",
        "issue.subscribe",
        json!({"owner": {"kind": "person", "id": "someone-else"}, "projectId": "default"}),
    );
    let (reply, _) = client.reply("feed").await;
    assert_eq!(reply["ok"], true, "{reply}");
    let id = reply["payload"]["subscriptionId"]
        .as_str()
        .unwrap()
        .to_owned();
    github_moves(&fixture.service, &linked, &board, &author, "Linked").await;
    fixture
        .service
        .create(
            board,
            author,
            task("Wake"),
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    let frames = frames_until(&mut client, &id, "issue.changed", "Wake").await;
    assert!(
        frames.iter().all(|frame| frame["event"] == "issue.changed"),
        "{frames:?}"
    );
    client.quiet(&id).await;
    client.close().await;
}

#[cfg(unix)]
#[path = "restricted.rs"]
mod restricted;

#[path = "issue_slots.rs"]
mod slots;
