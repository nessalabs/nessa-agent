use nessa_issues::application::IssueCursor;
use nessa_issues::domain::{
    Actor, Assignment, ExternalIssue, Intent, Issue, Labels, Priority, Status,
};
use nessa_protocol::product::generated as wire;

pub fn wire_status(value: Status) -> wire::IssueStatus {
    match value {
        Status::Backlog => wire::IssueStatus::Backlog,
        Status::Todo => wire::IssueStatus::Todo,
        Status::Working => wire::IssueStatus::Working,
        Status::Review => wire::IssueStatus::Review,
        Status::Done => wire::IssueStatus::Done,
        Status::Canceled => wire::IssueStatus::Canceled,
    }
}

pub fn wire_priority(value: Priority) -> wire::IssuePriority {
    match value {
        Priority::None => wire::IssuePriority::None,
        Priority::Urgent => wire::IssuePriority::Urgent,
        Priority::High => wire::IssuePriority::High,
        Priority::Medium => wire::IssuePriority::Medium,
        Priority::Low => wire::IssuePriority::Low,
    }
}

pub(super) fn wire_intent(value: Intent) -> wire::IssueIntent {
    match value {
        Intent::Note => wire::IssueIntent::Note,
        Intent::Plan => wire::IssueIntent::Plan,
        Intent::Update => wire::IssueIntent::Update,
        Intent::Question => wire::IssueIntent::Question,
        Intent::Review => wire::IssueIntent::Review,
        Intent::Done => wire::IssueIntent::Done,
    }
}

pub fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub fn bytes(text: &str) -> u64 {
    u64::try_from(text.len()).unwrap_or(u64::MAX)
}

pub fn wire_actor(actor: &Actor) -> wire::IssueActor {
    match actor {
        Actor::Person(person) => wire::IssueActor {
            kind: "person".to_owned(),
            id: person.as_str().to_owned(),
            person: None,
        },
        Actor::App { app, person } => wire::IssueActor {
            kind: "app".to_owned(),
            id: app.as_str().to_owned(),
            person: Some(person.as_str().to_owned()),
        },
        Actor::Thread(thread) => wire::IssueActor {
            kind: "thread".to_owned(),
            id: thread.as_str().to_owned(),
            person: None,
        },
        Actor::Tracker(source) => wire::IssueActor {
            kind: "tracker".to_owned(),
            id: source.as_str().to_owned(),
            person: None,
        },
    }
}

pub fn wire_external(link: &ExternalIssue) -> wire::IssueExternal {
    wire::IssueExternal {
        source: link.source().as_str().to_owned(),
        reference: link.reference(),
    }
}

fn wire_assignment(assignment: &Assignment) -> wire::IssueAssignment {
    wire::IssueAssignment {
        thread_id: assignment.thread.as_str().to_owned(),
        started_at: millis(assignment.started_at),
    }
}

pub(super) fn names(labels: &Labels) -> Vec<String> {
    labels
        .as_slice()
        .iter()
        .map(|label| label.as_str().to_owned())
        .collect()
}

pub fn wire_issue(issue: &Issue) -> wire::Issue {
    wire::Issue {
        issue_id: issue.id.as_str().to_owned(),
        number: u64::from(issue.number.get()),
        project_id: issue.project.as_str().to_owned(),
        title: issue.title.as_str().to_owned(),
        description: issue.description.as_str().to_owned(),
        description_cut: issue.description_source_bytes.map(|_| true),
        description_source_bytes: issue.description_source_bytes,
        status: wire_status(issue.status),
        priority: wire_priority(issue.priority),
        labels: names(&issue.labels),
        parent_id: issue.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: issue.external.iter().map(wire_external).collect(),
        mirror_of: issue.mirror_of.as_ref().map(wire_external),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        done_children: issue.tally.done_children,
        entry_count: issue.tally.entries,
        last_entry_at: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_card(issue: &Issue) -> wire::IssueCard {
    wire::IssueCard {
        issue_id: issue.id.as_str().to_owned(),
        number: u64::from(issue.number.get()),
        project_id: issue.project.as_str().to_owned(),
        title: issue.title.as_str().to_owned(),
        description_bytes: bytes(issue.description.as_str()),
        status: wire_status(issue.status),
        priority: wire_priority(issue.priority),
        labels: names(&issue.labels),
        parent_id: issue.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: issue.external.iter().map(wire_external).collect(),
        mirror_of: issue.mirror_of.as_ref().map(wire_external),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        done_children: issue.tally.done_children,
        helper_count: u64::try_from(issue.helpers.len()).unwrap_or(u64::MAX),
        entry_count: issue.tally.entries,
        last_entry_at: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_cursor(cursor: &IssueCursor) -> wire::IssueCursor {
    wire::IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}
