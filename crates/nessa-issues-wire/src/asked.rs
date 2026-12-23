use nessa_issues::application::{IssueCursor, IssueRef};
use nessa_issues::domain::{
    ExternalIssue, Intent, IssueId, IssueNumber, Label, Labels, Priority, Status,
};
use nessa_protocol::product::generated as wire;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

pub fn issue_ref(value: &str) -> Result<IssueRef, Malformed> {
    if value.starts_with("iss_") {
        return IssueId::new(value).map(IssueRef::Id).map_err(|_| Malformed);
    }
    let number = value.parse::<u32>().map_err(|_| Malformed)?;
    IssueNumber::new(number)
        .map(IssueRef::Number)
        .map_err(|_| Malformed)
}

pub fn labels(values: Vec<String>) -> Result<Labels, Malformed> {
    let labels = values
        .iter()
        .map(|label| Label::new(label))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Malformed)?;
    Labels::new(labels).map_err(|_| Malformed)
}

pub fn external(value: &wire::IssueExternal) -> Result<ExternalIssue, Malformed> {
    ExternalIssue::parse(&value.source, &value.reference).map_err(|_| Malformed)
}

pub fn status(value: wire::IssueStatus) -> Status {
    match value {
        wire::IssueStatus::Backlog => Status::Backlog,
        wire::IssueStatus::Todo => Status::Todo,
        wire::IssueStatus::Working => Status::Working,
        wire::IssueStatus::Review => Status::Review,
        wire::IssueStatus::Done => Status::Done,
        wire::IssueStatus::Canceled => Status::Canceled,
    }
}

pub fn priority(value: wire::IssuePriority) -> Priority {
    match value {
        wire::IssuePriority::None => Priority::None,
        wire::IssuePriority::Urgent => Priority::Urgent,
        wire::IssuePriority::High => Priority::High,
        wire::IssuePriority::Medium => Priority::Medium,
        wire::IssuePriority::Low => Priority::Low,
    }
}

pub fn intent(value: wire::IssueIntent) -> Intent {
    match value {
        wire::IssueIntent::Note => Intent::Note,
        wire::IssueIntent::Plan => Intent::Plan,
        wire::IssueIntent::Update => Intent::Update,
        wire::IssueIntent::Question => Intent::Question,
        wire::IssueIntent::Review => Intent::Review,
        wire::IssueIntent::Done => Intent::Done,
    }
}

pub fn cursor_from(cursor: &wire::IssueCursor) -> IssueCursor {
    IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}
