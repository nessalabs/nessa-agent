//! The issue tools a thread has: what each call reads from its arguments,
//! and what it answers over a real issues service. Admission against the
//! thread's live turn is the conversation service's, tested there.
use super::*;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_issues::application::{CreateIssue, PersonChange};
use nessa_issues::domain::{Actor, Labels, Owner, ProjectId, Status};
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};

const ISSUE: &str = "iss_0123456789abcdef0123456789abcdef";

#[test]
fn each_tool_reads_only_its_own_arguments() {
    assert_eq!(request("my_issues", json!({})), Ok(Request::Mine));
    assert!(request("my_issues", json!({"threadId": "x"})).is_err());
    assert!(request("read_issue", json!({"issueId": "7"})).is_err());
    let entry = "ent_0123456789abcdef0123456789abcdef";
    assert!(matches!(
        request("read_issue", json!({"issueId": ISSUE, "before": entry})),
        Ok(Request::Read { before: Some(before), .. }) if before.as_str() == entry
    ));
    assert!(request("read_issue", json!({"issueId": ISSUE, "before": "iss_x"})).is_err());
    assert!(matches!(
        request("post_to_issue", json!({"issueId": ISSUE, "body": "On it"})),
        Ok(Request::Post {
            intent: Intent::Update,
            ..
        })
    ));
    let asked = request(
        "ask_on_issue",
        json!({
            "issueId": ISSUE,
            "question": "Which browser first?",
            "choices": [
                {"label": "Safari", "consequence": "Fix the export there first."},
                {"label": "Firefox", "consequence": "Fix the upload there first."},
            ],
            "recommended": 0,
            "reason": "Most reports are from Safari.",
        }),
    );
    let Ok(Request::Ask { issue, ask }) = asked else {
        panic!("{asked:?}");
    };
    assert_eq!(issue.as_str(), ISSUE);
    assert_eq!(ask.question, "Which browser first?");
    // ask_owner's own rules refuse an ask, with its codes.
    assert_eq!(
        request(
            "ask_on_issue",
            json!({"issueId": ISSUE, "question": "Which?", "choices": [], "recommended": 0, "reason": "x"}),
        ),
        Err("ask_choices")
    );
    assert!(request("ask_on_issue", json!({"question": "Which?"})).is_err());
    for refused in [
        json!({"issueId": ISSUE, "body": " "}),
        json!({"issueId": ISSUE, "body": "x", "intent": "shout"}),
        // A question is asked with ask_on_issue, as a Decision.
        json!({"issueId": ISSUE, "body": "x", "intent": "question"}),
        json!({"issueId": ISSUE, "body": "x", "decisionId": "dec_1"}),
        json!({"issueId": ISSUE, "body": "x", "threadId": "other"}),
    ] {
        assert!(
            request("post_to_issue", refused.clone()).is_err(),
            "{refused}"
        );
    }
    assert!(matches!(
        request(
            "move_issue",
            json!({"issueId": ISSUE, "version": 2, "to": "review"})
        ),
        Ok(Request::Move {
            version: 2,
            to: AgentMove::Submit,
            ..
        })
    ));
    assert!(request(
        "move_issue",
        json!({"issueId": ISSUE, "version": 2, "to": "canceled"})
    )
    .is_err());
    assert!(matches!(
        request(
            "split_issue",
            json!({"issueId": ISSUE, "version": 3, "title": "Safari", "priority": "low"})
        ),
        Ok(Request::Split {
            version: 3,
            priority: Priority::Low,
            ..
        })
    ));
    // A split names the parent version it was decided on.
    assert!(request("split_issue", json!({"issueId": ISSUE, "title": "Safari"})).is_err());
    assert!(matches!(
        request("read_text", json!({"issueId": ISSUE})),
        Ok(Request::Text { entry: None, .. })
    ));
    assert!(matches!(
        request(
            "read_text",
            json!({"issueId": ISSUE, "entryId": "ent_0123456789abcdef0123456789abcdef"})
        ),
        Ok(Request::Text { entry: Some(_), .. })
    ));
    assert!(request("read_text", json!({"issueId": ISSUE, "entryId": ISSUE})).is_err());
    assert!(request(
        "split_issue",
        json!({"issueId": ISSUE, "version": 0, "title": "x", "priority": "p0"})
    )
    .is_err());
    assert!(request("close_issue", json!({"issueId": ISSUE})).is_err());
    assert!(request("my_issues", json!([])).is_err());
}

fn owner() -> Owner {
    Owner::new(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("person").unwrap(),
    )
}

fn issues() -> (tempfile::TempDir, IssuesService) {
    let directory = tempfile::tempdir().unwrap();
    // The store opens only in a directory nobody else can write.
    let private = directory.path().join("private");
    std::fs::create_dir_all(&private).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let store = LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap();
    let service = IssuesService::new(
        Arc::new(store),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    );
    (directory, service)
}

fn thread(name: &str) -> ThreadId {
    ThreadId::new(name).unwrap()
}

/// The answer's one copy: the JSON in its text block.
fn structured(value: &Value) -> Value {
    serde_json::from_str(value["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[tokio::test]
async fn a_lead_sees_posts_moves_and_splits_and_a_stranger_sees_nothing() {
    let (_directory, service) = issues();
    let issue = service
        .create(
            owner(),
            Actor::Person(PrincipalId::new("person").unwrap()),
            CreateIssue {
                project: ProjectId::new("default").unwrap(),
                title: Title::new("Fix export").unwrap(),
                description: Description::new(&"x".repeat(Description::MAX_BYTES)).unwrap(),
                priority: Priority::High,
                labels: Labels::default(),
                parent: None,
                external: Vec::new(),
                lead: Some(thread("lead")),
            },
        )
        .await
        .unwrap();
    let id = issue.id.clone();

    let mine = run(&service, thread("lead"), Request::Mine).await;
    let listed = &structured(&mine)["issues"];
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["yourRole"], "lead");
    assert_eq!(listed[0]["status"], "working");
    // A list stays one answer however long a description is.
    assert!(listed[0]["description"].as_str().unwrap().len() < 700);

    let none = run(&service, thread("stranger"), Request::Mine).await;
    assert_eq!(structured(&none)["issues"], json!([]));
    let refused = run(
        &service,
        thread("stranger"),
        Request::Read {
            issue: id.clone(),
            before: None,
        },
    )
    .await;
    assert_eq!(refused["isError"], true);
    assert_eq!(structured(&refused)["error"], "issue_not_found");

    let posted = run(
        &service,
        thread("lead"),
        Request::Post {
            issue: id.clone(),
            body: CommentBody::new("Plan: pin the host").unwrap(),
            intent: Intent::Plan,
        },
    )
    .await;
    // The answer names the entry and never repeats what was posted.
    assert!(structured(&posted)["entryId"]
        .as_str()
        .unwrap()
        .starts_with("ent_"));
    assert!(structured(&posted).get("body").is_none());

    // The largest post is answered as written, not as too large, and a
    // read of many of them still fits one answer.
    let largest = "\"".repeat(CommentBody::MAX_BYTES);
    let mut written = Vec::new();
    for _ in 0..25 {
        let posted = run(
            &service,
            thread("lead"),
            Request::Post {
                issue: id.clone(),
                body: CommentBody::new(&largest).unwrap(),
                intent: Intent::Update,
            },
        )
        .await;
        assert_eq!(posted["isError"], false, "{posted}");
        written.push(structured(&posted)["entryId"].as_str().unwrap().to_owned());
    }
    let read = run(
        &service,
        thread("lead"),
        Request::Read {
            issue: id.clone(),
            before: None,
        },
    )
    .await;
    assert_eq!(read["isError"], false, "{}", read["content"][0]["text"]);
    let shown = structured(&read);
    assert_eq!(shown["olderEntries"], true);
    assert_eq!(shown["issue"]["descriptionBytes"], Description::MAX_BYTES);
    let newest = shown["entries"].as_array().unwrap().last().unwrap();
    assert_eq!(newest["entryId"], written.last().unwrap().as_str());
    assert_eq!(newest["bodyBytes"], CommentBody::MAX_BYTES);
    // The whole of a cut text is one read away.
    let whole = run(
        &service,
        thread("lead"),
        Request::Text {
            issue: id.clone(),
            entry: Some(EntryId::new(written.last().unwrap()).unwrap()),
        },
    )
    .await;
    assert_eq!(
        structured(&whole)["text"].as_str().map(str::len),
        Some(largest.len()),
        "{}",
        structured(&whole)
    );
    let description = run(
        &service,
        thread("lead"),
        Request::Text {
            issue: id.clone(),
            entry: None,
        },
    )
    .await;
    assert_eq!(
        structured(&description)["text"].as_str().unwrap().len(),
        Description::MAX_BYTES
    );

    let stale = run(
        &service,
        thread("lead"),
        Request::Move {
            issue: id.clone(),
            version: issue.version + 1,
            to: AgentMove::Submit,
        },
    )
    .await;
    assert_eq!(structured(&stale)["error"], "issue_stale");
    let moved = run(
        &service,
        thread("lead"),
        Request::Move {
            issue: id.clone(),
            version: issue.version,
            to: AgentMove::Submit,
        },
    )
    .await;
    assert_eq!(structured(&moved)["issue"]["status"], "review");

    let parent_version = structured(&moved)["issue"]["version"].as_u64().unwrap();
    let stale_split = run(
        &service,
        thread("lead"),
        Request::Split {
            issue: id.clone(),
            version: issue.version,
            title: Title::new("Safari only").unwrap(),
            description: Description::default(),
            priority: Priority::Low,
        },
    )
    .await;
    assert_eq!(structured(&stale_split)["error"], "issue_stale");
    let split = run(
        &service,
        thread("lead"),
        Request::Split {
            issue: id.clone(),
            version: parent_version,
            title: Title::new("Safari only").unwrap(),
            description: Description::default(),
            priority: Priority::Low,
        },
    )
    .await;
    assert_eq!(structured(&split)["issue"]["yourRole"], "none");

    let read = run(
        &service,
        thread("lead"),
        Request::Read {
            issue: id.clone(),
            before: None,
        },
    )
    .await;
    let read = structured(&read);
    let entries = read["entries"].as_array().unwrap();
    assert!(entries
        .iter()
        .any(|entry| entry["event"]["change"] == "statusChanged"));
    assert_eq!(read["issue"]["yourRole"], "lead");

    // Once the person closes it, the thread is no longer on it.
    let current = service
        .read(owner(), IssueRef::Id(id.clone()), None)
        .await
        .unwrap()
        .issue;
    service
        .person_change(
            owner(),
            Actor::Person(PrincipalId::new("person").unwrap()),
            IssueRef::Id(id.clone()),
            current.version,
            PersonChange::Move(nessa_issues::domain::PersonMove::Close),
        )
        .await
        .unwrap();
    let closed = service
        .read(owner(), IssueRef::Id(id.clone()), None)
        .await
        .unwrap()
        .issue;
    assert_eq!(closed.status, Status::Done);
    let late = run(
        &service,
        thread("lead"),
        Request::Post {
            issue: id,
            body: CommentBody::new("one more thing").unwrap(),
            intent: Intent::Update,
        },
    )
    .await;
    assert_eq!(structured(&late)["error"], "issue_not_found");
}

#[test]
fn the_tools_list_names_each_tool_once_with_a_closed_schema() {
    let (_directory, service) = issues();
    let tools = IssueTools::new(Arc::new(service)).tools();
    let names: Vec<_> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "my_issues",
            "read_issue",
            "read_text",
            "post_to_issue",
            "ask_on_issue",
            "move_issue",
            "split_issue"
        ]
    );
    for tool in &tools {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
}

#[tokio::test]
async fn a_large_description_edit_reads_cut_and_keeps_every_older_entry() {
    let (_directory, service) = issues();
    // Text JSON escapes to two bytes, at the largest size, on both sides.
    let before = "\"".repeat(Description::MAX_BYTES);
    let after = "\\".repeat(Description::MAX_BYTES);
    let issue = service
        .create(
            owner(),
            Actor::Person(PrincipalId::new("person").unwrap()),
            CreateIssue {
                project: ProjectId::new("default").unwrap(),
                title: Title::new("Rewrite the spec").unwrap(),
                description: Description::new(&before).unwrap(),
                priority: Priority::High,
                labels: Labels::default(),
                parent: None,
                external: Vec::new(),
                lead: Some(thread("lead")),
            },
        )
        .await
        .unwrap();
    service
        .person_change(
            owner(),
            Actor::Person(PrincipalId::new("person").unwrap()),
            nessa_issues::application::IssueRef::Id(issue.id.clone()),
            issue.version,
            PersonChange::Edit(nessa_issues::domain::IssueEdit {
                description: Some(Description::new(&after).unwrap()),
                ..nessa_issues::domain::IssueEdit::default()
            }),
        )
        .await
        .unwrap();
    let read = run(
        &service,
        thread("lead"),
        Request::Read {
            issue: issue.id.clone(),
            before: None,
        },
    )
    .await;
    assert_eq!(read["isError"], false, "{}", read["structuredContent"]);
    let shown = structured(&read);
    let entries = shown["entries"].as_array().unwrap();
    let change = |entry: &Value| entry["event"]["change"].as_str().map(str::to_owned);
    let changes: Vec<_> = entries.iter().filter_map(change).collect();
    assert!(changes.contains(&"opened".to_owned()), "{changes:?}");
    let edit = entries
        .iter()
        .find(|entry| change(entry).as_deref() == Some("descriptionChanged"))
        .expect("the edit is shown");
    assert_eq!(edit["event"]["fromCut"], true);
    assert_eq!(edit["event"]["toCut"], true);
    assert_eq!(edit["event"]["fromBytes"], Description::MAX_BYTES);
    assert_eq!(structured(&read)["olderEntries"], false);
}
