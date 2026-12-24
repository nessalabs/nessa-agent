use nessa_issues::application::IssueCursor;
use nessa_issues::domain::{
    Actor, Assignment, ExternalIssue, Intent, Issue, Labels, Priority, Status,
};

pub fn wire_status(value: Status) -> nessa_contract_work::shapes::IssueStatus {
    match value {
        Status::Backlog => nessa_contract_work::shapes::IssueStatus::Backlog,
        Status::Todo => nessa_contract_work::shapes::IssueStatus::Todo,
        Status::Working => nessa_contract_work::shapes::IssueStatus::Working,
        Status::Review => nessa_contract_work::shapes::IssueStatus::Review,
        Status::Done => nessa_contract_work::shapes::IssueStatus::Done,
        Status::Canceled => nessa_contract_work::shapes::IssueStatus::Canceled,
    }
}

pub fn wire_priority(value: Priority) -> nessa_contract_work::shapes::IssuePriority {
    match value {
        Priority::None => nessa_contract_work::shapes::IssuePriority::None,
        Priority::Urgent => nessa_contract_work::shapes::IssuePriority::Urgent,
        Priority::High => nessa_contract_work::shapes::IssuePriority::High,
        Priority::Medium => nessa_contract_work::shapes::IssuePriority::Medium,
        Priority::Low => nessa_contract_work::shapes::IssuePriority::Low,
    }
}

pub(super) fn wire_intent(value: Intent) -> nessa_contract_work::shapes::IssueIntent {
    match value {
        Intent::Note => nessa_contract_work::shapes::IssueIntent::Note,
        Intent::Plan => nessa_contract_work::shapes::IssueIntent::Plan,
        Intent::Update => nessa_contract_work::shapes::IssueIntent::Update,
        Intent::Question => nessa_contract_work::shapes::IssueIntent::Question,
        Intent::Review => nessa_contract_work::shapes::IssueIntent::Review,
        Intent::Done => nessa_contract_work::shapes::IssueIntent::Done,
    }
}

pub fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub fn bytes(text: &str) -> u64 {
    u64::try_from(text.len()).unwrap_or(u64::MAX)
}

pub fn wire_actor(actor: &Actor) -> nessa_contract_work::shapes::IssueActor {
    match actor {
        Actor::Person(person) => nessa_contract_work::shapes::IssueActor {
            kind: "person".to_owned(),
            id: person.as_str().to_owned(),
            person: None,
        },
        Actor::App { app, person } => nessa_contract_work::shapes::IssueActor {
            kind: "plugin".to_owned(),
            id: app.as_str().to_owned(),
            person: Some(person.as_str().to_owned()),
        },
        Actor::Thread(thread) => nessa_contract_work::shapes::IssueActor {
            kind: "session".to_owned(),
            id: thread.as_str().to_owned(),
            person: None,
        },
        Actor::Tracker(source) => nessa_contract_work::shapes::IssueActor {
            kind: "tracker".to_owned(),
            id: source.as_str().to_owned(),
            person: None,
        },
    }
}

pub fn wire_external(link: &ExternalIssue) -> nessa_contract_work::shapes::IssueExternal {
    nessa_contract_work::shapes::IssueExternal {
        source: link.source().as_str().to_owned(),
        reference: link.reference(),
    }
}

fn wire_assignment(assignment: &Assignment) -> nessa_contract_work::shapes::IssueAssignment {
    nessa_contract_work::shapes::IssueAssignment {
        session_id: assignment.thread.as_str().to_owned(),
        started_at_ms: millis(assignment.started_at),
    }
}

pub(super) fn names(labels: &Labels) -> Vec<String> {
    labels
        .as_slice()
        .iter()
        .map(|label| label.as_str().to_owned())
        .collect()
}

pub fn wire_issue(issue: &Issue) -> nessa_contract_work::shapes::Issue {
    nessa_contract_work::shapes::Issue {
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
        created_at_ms: millis(issue.created_at),
        updated_at_ms: millis(issue.updated_at),
        revision: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        done_children: issue.tally.done_children,
        entry_count: issue.tally.entries,
        last_entry_at_ms: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_card(issue: &Issue) -> nessa_contract_work::shapes::IssueCard {
    nessa_contract_work::shapes::IssueCard {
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
        created_at_ms: millis(issue.created_at),
        updated_at_ms: millis(issue.updated_at),
        revision: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        done_children: issue.tally.done_children,
        helper_count: u64::try_from(issue.helpers.len()).unwrap_or(u64::MAX),
        entry_count: issue.tally.entries,
        last_entry_at_ms: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_cursor(cursor: &IssueCursor) -> nessa_contract_work::shapes::IssueCursor {
    nessa_contract_work::shapes::IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}
