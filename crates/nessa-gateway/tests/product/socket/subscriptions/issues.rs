//! A project's issue feed and paged list over the real socket and a real
//! issue store (`docs/state/services/gateway/issue-timeline.md`).
use super::*;
use nessa_issues::application::{CreateIssue, IssueRef, IssuesService, PersonChange};
use nessa_issues::domain::{
    Actor, CommentBody, Description, IssueEdit, Labels, Owner, Priority, ProjectId, Title,
};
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
        grants(&authority, &["conversation.read", "conversation.write"]);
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

    /// The gateway started again on the same store file, or on a new one
    /// when `recreate` (a store made again from nothing, as after its file
    /// was lost). The old file stays: the old service may still hold it
    /// open, and Windows does not delete an open file.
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
        Owner::new(
            context.organization_id().clone(),
            context.principal_id().clone(),
        )
    }

    fn author(&self) -> Actor {
        Actor::Person(self.session.context().principal_id().clone())
    }

    async fn open(&self, title: &str) -> nessa_issues::domain::Issue {
        self.service
            .create(
                self.owner(),
                self.author(),
                CreateIssue {
                    project: ProjectId::new("default").unwrap(),
                    title: Title::new(title).unwrap(),
                    description: Description::default(),
                    priority: Priority::None,
                    labels: Labels::default(),
                    parent: None,
                    external: Vec::new(),
                    lead: None,
                },
            )
            .await
            .unwrap()
    }

    async fn retitle(&self, issue: &nessa_issues::domain::Issue, title: &str) {
        let now = self
            .service
            .issue(self.owner(), IssueRef::Id(issue.id.clone()))
            .await
            .unwrap();
        self.service
            .person_change(
                self.owner(),
                self.author(),
                IssueRef::Id(issue.id.clone()),
                now.version,
                PersonChange::Edit(IssueEdit {
                    title: Some(Title::new(title).unwrap()),
                    ..IssueEdit::default()
                }),
            )
            .await
            .unwrap();
    }
}

async fn subscribe(client: &mut Client, after: Option<&Value>) -> (String, Value) {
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

/// Frames of `id` until one names `title`; every issue title seen, by frame.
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
    // issue.list, newest change first, each page cut to fit one frame.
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
    // issue.page, by number, through the feed.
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

    // Changes land while nobody follows; the gateway starts again.
    fixture.retitle(&first, "first, renamed").await;
    fixture.restart(false);
    let mut client = fixture.connect();
    let (id, reply) = subscribe(&mut client, Some(&cursor)).await;
    assert_eq!(reply["resumed"], true, "{reply}");
    let (titles, _) = titles_until(&mut client, &id, "first, renamed").await;
    // Only what changed after the cursor, once.
    assert_eq!(titles, ["first, renamed"]);
    // And live again after the restart.
    fixture.retitle(&second, "second, renamed").await;
    let (titles, cursor) = titles_until(&mut client, &id, "second, renamed").await;
    assert_eq!(titles, ["second, renamed"]);
    client.close().await;

    // A recreated store has no such history: the cursor reads as a restart.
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
    // The whole comment reads back by its entry.
    client.send(
        "text",
        "issue.readText",
        json!({"issue": issue.id.as_str(), "entryId": reply["payload"]["entryId"], "field": "body"}),
    );
    let (text, _) = client.reply("text").await;
    assert_eq!(text["payload"]["bytes"], CommentBody::MAX_BYTES);
    client.close().await;
}
