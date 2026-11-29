//! The `issue.*` methods' wire mapping: how an issue is named, how each of
//! the crate's refusals is told, and an issue and its timeline as a client
//! reads them.
use super::*;
use nessa_auth::domain::PrincipalId;
use nessa_issues::domain::{DecisionRef, EntryId, GithubIssueRef};
use serde_json::json;

#[test]
fn an_issue_is_named_by_identity_or_by_number() {
    let id = "iss_0123456789abcdef0123456789abcdef";
    assert!(matches!(issue_ref(id), Ok(IssueRef::Id(found)) if found.as_str() == id));
    assert!(matches!(issue_ref("12"), Ok(IssueRef::Number(n)) if n.get() == 12));
    for refused in ["0", "-1", "x", "4294967296", ""] {
        assert!(
            matches!(issue_ref(refused), Err(Refused::Invalid)),
            "{refused}"
        );
    }
}

#[test]
fn every_refusal_has_its_own_code() {
    let refusals = [
        (IssueRefusal::Stale, "issue_stale"),
        (IssueRefusal::Closed, "issue_closed"),
        (IssueRefusal::StatusMove, "issue_status_move"),
        (IssueRefusal::AlreadyThere, "issue_already_there"),
        (IssueRefusal::NotThere, "issue_not_there"),
        (IssueRefusal::Unchanged, "issue_unchanged"),
        (IssueRefusal::OwnParent, "issue_own_parent"),
        (IssueRefusal::TooManyLinks, "issue_too_many_links"),
    ];
    for (refusal, expected) in refusals {
        let told = code(&Refused::Issue(IssueError::Refused(refusal)));
        assert_eq!(told.as_str(), expected);
    }
    let errors = [
        (IssueError::NotFound, "issue_not_found"),
        (IssueError::Stale, "issue_stale"),
        (
            IssueError::NotPermitted {
                policy_ids: Box::new([]),
            },
            "issue_not_permitted",
        ),
        (IssueError::PolicyUnavailable, "issues_unavailable"),
        (IssueError::Unavailable, "issues_unavailable"),
    ];
    for (error, expected) in errors {
        assert_eq!(code(&Refused::Issue(error)).as_str(), expected);
    }
    assert_eq!(
        code(&Refused::ThreadNotFound).as_str(),
        "issue_thread_not_found"
    );
    assert_eq!(code(&Refused::Invalid).as_str(), "invalid_request");
}

fn issue() -> Issue {
    let lead = ThreadId::new("6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41").unwrap();
    Issue {
        id: IssueId::new("iss_0123456789abcdef0123456789abcdef").unwrap(),
        number: IssueNumber::new(7).unwrap(),
        project: ProjectId::new("default").unwrap(),
        title: Title::new("Fix export").unwrap(),
        description: Description::new("Works on Safari.").unwrap(),
        status: Status::Working,
        priority: Priority::High,
        labels: Labels::new(vec![Label::new("bug").unwrap()]).unwrap(),
        parent: None,
        external: vec![ExternalIssue::Github(
            GithubIssueRef::parse("nessalabs/nessa-agent#1540").unwrap(),
        )],
        created_by: Actor::Person(PrincipalId::new("person").unwrap()),
        created_at: 10,
        updated_at: 20,
        version: 3,
        lead: Some(Assignment {
            thread: lead,
            role: nessa_issues::domain::Role::Lead,
            started_at: 15,
        }),
        helpers: vec![],
    }
}

#[test]
fn an_issue_reads_as_the_schema_names_it() {
    let wire = serde_json::to_value(wire_issue(&issue())).unwrap();
    assert_eq!(
        wire,
        json!({
            "issueId": "iss_0123456789abcdef0123456789abcdef",
            "number": 7,
            "projectId": "default",
            "title": "Fix export",
            "description": "Works on Safari.",
            "status": "working",
            "priority": "high",
            "labels": ["bug"],
            "external": [{"source": "github", "reference": "nessalabs/nessa-agent#1540"}],
            "createdBy": {"kind": "person", "id": "person"},
            "createdAt": 10,
            "updatedAt": 20,
            "version": 3,
            "lead": {"threadId": "6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41", "startedAt": 15},
            "helpers": []
        })
    );
}

#[test]
fn a_timeline_tells_comments_and_events_apart() {
    let issue = issue();
    let thread = issue.lead.clone().unwrap().thread;
    let comment = Entry {
        id: EntryId::new("ent_0123456789abcdef0123456789abcdef").unwrap(),
        issue: issue.id.clone(),
        at: 30,
        author: Actor::Thread(thread.clone()),
        kind: EntryKind::Comment {
            body: CommentBody::new("Which browser first?").unwrap(),
            intent: Intent::Question,
            decision: Some(DecisionRef {
                thread: thread.clone(),
                decision: "dec_1".to_owned(),
            }),
        },
    };
    let wire = serde_json::to_value(wire_entry(&comment)).unwrap();
    assert_eq!(wire["kind"], "comment");
    assert_eq!(wire["intent"], "question");
    assert_eq!(
        wire["author"],
        json!({"kind": "thread", "id": thread.as_str()})
    );
    assert_eq!(
        wire["decision"],
        json!({"threadId": thread.as_str(), "decisionId": "dec_1"})
    );
    assert!(wire.get("event").is_none());

    let moved = Entry {
        kind: EntryKind::Event(IssueEvent::StatusChanged {
            from: Status::Working,
            to: Status::Review,
        }),
        ..comment.clone()
    };
    let wire = serde_json::to_value(wire_entry(&moved)).unwrap();
    assert_eq!(
        wire["event"],
        json!({"change": "statusChanged", "from": "working", "to": "review"})
    );
    assert!(wire.get("body").is_none());

    let handed = Entry {
        kind: EntryKind::Event(IssueEvent::HandedTo {
            thread: thread.clone(),
            from: None,
        }),
        ..comment
    };
    let wire = serde_json::to_value(wire_entry(&handed)).unwrap();
    assert_eq!(
        wire["event"],
        json!({"change": "handedTo", "threadId": thread.as_str()})
    );
}

#[test]
fn labels_and_links_out_of_bounds_are_invalid() {
    assert!(labels(vec!["a".to_owned(); 2]).is_ok());
    assert!(matches!(
        labels(vec![" ".to_owned()]),
        Err(Refused::Invalid)
    ));
    assert!(matches!(
        labels((0..17).map(|n| n.to_string()).collect()),
        Err(Refused::Invalid)
    ));
    let bad = wire::IssueExternal {
        source: "github".to_owned(),
        reference: "nope".to_owned(),
    };
    assert!(matches!(external(&bad), Err(Refused::Invalid)));
}

#[test]
fn a_projects_source_reads_as_the_schema_names_it_and_each_source_refusal_has_its_code() {
    let project = ProjectId::new("default").unwrap();
    assert_eq!(
        serde_json::to_value(wire_source(&project, None)).unwrap(),
        json!({"projectId": "default", "source": {"kind": "nessa"}})
    );
    let github = ProjectSource {
        project: ExternalProject::parse("github", "nessalabs/nessa-agent").unwrap(),
        synced_at: Some(42),
    };
    assert_eq!(
        serde_json::to_value(wire_source(&project, Some(&github))).unwrap(),
        json!({
            "projectId": "default",
            "source": {"kind": "github", "repository": "nessalabs/nessa-agent"},
            "syncedAt": 42
        })
    );
    for (error, expected) in [
        (IssueError::SourcedElsewhere, "issue_project_external"),
        (IssueError::NoSource, "issue_project_not_external"),
        (
            IssueError::Source(SourceError::NotConnected),
            "issue_source_not_connected",
        ),
        (
            IssueError::Source(SourceError::NotFound),
            "issue_source_not_found",
        ),
        (
            IssueError::Source(SourceError::Unauthorized),
            "issue_source_unauthorized",
        ),
        (
            IssueError::Source(SourceError::Unreachable),
            "issue_source_unreachable",
        ),
    ] {
        assert_eq!(error_code(&error).as_str(), expected);
    }
    let tracker = wire_actor(&Actor::Tracker(
        nessa_issues::domain::ExternalSource::Github,
    ));
    assert_eq!(
        serde_json::to_value(tracker).unwrap(),
        json!({"kind": "tracker", "id": "github"})
    );
}
