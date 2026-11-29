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
            id: Some(nessa_issues::domain::AssignmentId(4)),
            thread: lead,
            role: nessa_issues::domain::Role::Lead,
            started_at: 15,
        }),
        helpers: vec![],
        change_seq: 12,
        description_source_bytes: None,
        tally: nessa_issues::domain::Tally {
            children: 2,
            entries: 5,
            last_entry_at: 18,
        },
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
            "changeSeq": 12,
            "lead": {"threadId": "6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41", "startedAt": 15},
            "helpers": [],
            "childCount": 2,
            "entryCount": 5,
            "lastEntryAt": 18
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

/// The schema's own limits, so the fit test follows them when they move.
fn schema_limit(definition: &str, path: &[&str], key: &str) -> usize {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    let mut node = &schema["$defs"][definition];
    for step in path {
        node = if *step == "items" {
            &node["items"]
        } else {
            &node["properties"][step]
        };
    }
    usize::try_from(
        node[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{definition} {path:?} {key}")),
    )
    .unwrap()
}

/// `n` bytes of a character JSON writes as two, made distinct by `tag`.
fn worst(n: usize, tag: usize) -> String {
    let tag = tag.to_string();
    format!("{tag}{}", "\"".repeat(n - tag.len()))
}

/// An issue with every field at the largest the schema allows.
fn largest_issue() -> Issue {
    let text = |field: &str| schema_limit("Issue", &[field], "x-utf8MaxBytes");
    let label_bytes = schema_limit("Issue", &["labels", "items"], "x-utf8MaxBytes");
    let label_count = schema_limit("Issue", &["labels"], "maxItems");
    let helper_count = schema_limit("Issue", &["helpers"], "maxItems");
    let link_count = schema_limit("Issue", &["external"], "maxItems");
    let thread_bytes = schema_limit("IssueAssignment", &["threadId"], "x-utf8MaxBytes");
    let actor_bytes = schema_limit("IssueActor", &["id"], "x-utf8MaxBytes");
    let assignment = |n: usize| Assignment {
        id: Some(nessa_issues::domain::AssignmentId(i64::MAX)),
        thread: ThreadId::new(&worst(thread_bytes, n)).unwrap(),
        role: nessa_issues::domain::Role::Helper,
        started_at: i64::MAX / 2,
    };
    // A GitHub reference is at most a 39-byte owner, a 100-byte repository
    // and the issue number, under the schema's 256.
    let repository = format!("{}/{}", "o".repeat(39), "r".repeat(100));
    Issue {
        title: Title::new(&worst(text("title"), 0)).unwrap(),
        description: Description::new(&worst(text("description"), 0)).unwrap(),
        labels: Labels::new(
            (0..label_count)
                .map(|n| Label::new(&worst(label_bytes, n)).unwrap())
                .collect(),
        )
        .unwrap(),
        parent: Some(IssueId::new("iss_0123456789abcdef0123456789abcdef").unwrap()),
        external: (0..link_count)
            .map(|n| {
                ExternalIssue::Github(
                    GithubIssueRef::parse(&format!("{repository}#{}", u64::MAX - n as u64))
                        .unwrap(),
                )
            })
            .collect(),
        created_by: Actor::Person(PrincipalId::new(worst(actor_bytes, 0)).unwrap()),
        created_at: i64::MAX / 2,
        updated_at: i64::MAX / 2,
        version: u64::MAX >> 11,
        change_seq: u64::MAX >> 11,
        lead: Some(Assignment {
            role: nessa_issues::domain::Role::Lead,
            ..assignment(99)
        }),
        helpers: (0..helper_count).map(assignment).collect(),
        tally: nessa_issues::domain::Tally {
            children: u64::MAX >> 11,
            entries: u64::MAX >> 11,
            last_entry_at: i64::MAX / 2,
        },
        ..issue()
    }
}

fn description_edit(issue: &Issue) -> Entry {
    let side = schema_limit("IssueEvent", &["from"], "x-utf8MaxBytes");
    Entry {
        id: EntryId::new("ent_0123456789abcdef0123456789abcdef").unwrap(),
        issue: issue.id.clone(),
        at: i64::MAX / 2,
        author: issue.created_by.clone(),
        kind: EntryKind::Event(IssueEvent::DescriptionChanged {
            from: Description::new(&worst(side, 1)).unwrap(),
            to: Description::new(&worst(side, 2)).unwrap(),
        }),
    }
}

#[test]
fn the_largest_issue_with_the_largest_entry_preview_fits_one_frame() {
    let issue = largest_issue();
    let page = read_page(&issue, &[description_edit(&issue)], false);
    assert!(json_len(&page) <= BUDGET, "{} > {BUDGET}", json_len(&page));
    // Two 16 KiB sides do not fit whole beside it: the page holds the
    // entry cut, each side's whole size beside its preview.
    let event = page.entries[0].event.as_ref().unwrap();
    assert_eq!(event.from_cut, Some(true));
    assert_eq!(event.to_cut, Some(true));
    assert_eq!(event.from.as_ref().unwrap().len(), PREVIEW_BYTES);
    assert_eq!(event.from_bytes, Some(16384));
    assert!(!page.more_entries);
}

#[test]
fn a_description_edit_with_two_full_sides_reads_cut_beside_a_small_issue_too() {
    let issue = issue();
    let page = read_page(&issue, &[description_edit(&issue)], false);
    let entry = &page.entries[0];
    // Whole, the two sides escape to 64 KiB: more than a frame holds.
    assert_eq!(entry.event.as_ref().unwrap().to_cut, Some(true));
    assert!(json_len(&page) <= BUDGET);
}

#[test]
fn a_comment_is_answered_by_an_ack_that_carries_no_body() {
    let ack = wire::IssueEntryAck {
        entry_id: "ent_0123456789abcdef0123456789abcdef".to_owned(),
        issue_id: "iss_0123456789abcdef0123456789abcdef".to_owned(),
        at: 1 << 52,
    };
    assert!(json_len(&ack) < 256);
    let value = serde_json::to_value(&ack).unwrap();
    assert!(value.get("body").is_none());
}

#[test]
fn a_card_is_the_issue_without_its_description() {
    let card = serde_json::to_value(wire_card(&issue())).unwrap();
    assert!(card.get("description").is_none());
    assert_eq!(card["descriptionBytes"], 16);
    assert_eq!(card["helperCount"], 0);
    assert_eq!(card["childCount"], 2);
    let largest = largest_issue();
    let cards: Vec<_> = (0..256).map(|_| wire_card(&largest)).collect();
    let list = wire::IssueListResult {
        issues: Vec::new(),
        before: None,
        head: wire::IssueCursor {
            incarnation: "a".repeat(32),
            change_seq: 1,
        },
        more: true,
        restarted: None,
    };
    // A list holds as many of the largest cards as fit, and always one.
    let kept = fit(&list, &cards, |card| Some(card));
    assert!((1..256).contains(&kept));
    let mut full = list;
    full.issues = cards.into_iter().take(kept).collect();
    assert!(json_len(&full) <= BUDGET);
}

#[test]
fn an_opened_entry_carries_the_values_it_opened_with() {
    let issue = issue();
    let opened = Entry {
        id: EntryId::new("ent_0123456789abcdef0123456789abcdef").unwrap(),
        issue: issue.id.clone(),
        at: 10,
        author: issue.created_by.clone(),
        kind: EntryKind::Event(IssueEvent::Opened(Box::new(issue.opened()))),
    };
    let wire = serde_json::to_value(wire_entry(&opened)).unwrap();
    assert_eq!(wire["event"]["change"], "opened");
    assert_eq!(
        wire["event"]["opened"],
        json!({
            "title": "Fix export",
            "description": "Works on Safari.",
            "descriptionBytes": 16,
            "status": "working",
            "priority": "high",
            "labels": ["bug"],
            "external": [{"source": "github", "reference": "nessalabs/nessa-agent#1540"}],
            "leadThreadId": "6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41"
        })
    );
    let child = Entry {
        kind: EntryKind::Event(IssueEvent::SubIssueOpened {
            child: IssueId::new("iss_fedcba9876543210fedcba9876543210").unwrap(),
            number: IssueNumber::new(9).unwrap(),
        }),
        ..opened
    };
    assert_eq!(
        serde_json::to_value(wire_entry(&child)).unwrap()["event"],
        json!({
            "change": "subIssueOpened",
            "childId": "iss_fedcba9876543210fedcba9876543210",
            "childNumber": 9
        })
    );
}

/// `issue.read` of an issue whose first edit filled an empty description:
/// the event's `from` is the empty text. The gateway's own answer is the
/// fixture `pnpm protocol:check` validates against the schema, so the two
/// cannot drift apart.
#[test]
fn a_first_edit_from_an_empty_description_reads_as_the_fixture() {
    let mut issue = issue();
    issue.description = Description::new("Now it says something.").unwrap();
    issue.lead = None;
    let edit = Entry {
        id: EntryId::new("ent_0123456789abcdef0123456789abcdef").unwrap(),
        issue: issue.id.clone(),
        at: 20,
        author: issue.created_by.clone(),
        kind: EntryKind::Event(IssueEvent::DescriptionChanged {
            from: Description::default(),
            to: issue.description.clone(),
        }),
    };
    let page = serde_json::to_value(read_page(&issue, &[edit], false)).unwrap();
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("../../../../protocol/product/fixtures.json")).unwrap();
    assert_eq!(page["entries"][0]["event"]["from"], "");
    assert_eq!(page, fixtures["IssueReadResult"]);
}
