use nessa_issues::application::{IssueCursor, IssueRef};
use nessa_issues::domain::{
    ExternalIssue, Intent, IssueId, IssueNumber, Label, Labels, Priority, Status,
};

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

pub fn external(
    value: &nessa_contract_work::shapes::IssueExternal,
) -> Result<ExternalIssue, Malformed> {
    ExternalIssue::parse(&value.source, &value.reference).map_err(|_| Malformed)
}

pub fn status(value: nessa_contract_work::shapes::IssueStatus) -> Status {
    match value {
        nessa_contract_work::shapes::IssueStatus::Backlog => Status::Backlog,
        nessa_contract_work::shapes::IssueStatus::Todo => Status::Todo,
        nessa_contract_work::shapes::IssueStatus::Working => Status::Working,
        nessa_contract_work::shapes::IssueStatus::Review => Status::Review,
        nessa_contract_work::shapes::IssueStatus::Done => Status::Done,
        nessa_contract_work::shapes::IssueStatus::Canceled => Status::Canceled,
    }
}

pub fn priority(value: nessa_contract_work::shapes::IssuePriority) -> Priority {
    match value {
        nessa_contract_work::shapes::IssuePriority::None => Priority::None,
        nessa_contract_work::shapes::IssuePriority::Urgent => Priority::Urgent,
        nessa_contract_work::shapes::IssuePriority::High => Priority::High,
        nessa_contract_work::shapes::IssuePriority::Medium => Priority::Medium,
        nessa_contract_work::shapes::IssuePriority::Low => Priority::Low,
    }
}

pub fn intent(value: nessa_contract_work::shapes::IssueIntent) -> Intent {
    match value {
        nessa_contract_work::shapes::IssueIntent::Note => Intent::Note,
        nessa_contract_work::shapes::IssueIntent::Plan => Intent::Plan,
        nessa_contract_work::shapes::IssueIntent::Update => Intent::Update,
        nessa_contract_work::shapes::IssueIntent::Question => Intent::Question,
        nessa_contract_work::shapes::IssueIntent::Review => Intent::Review,
        nessa_contract_work::shapes::IssueIntent::Done => Intent::Done,
    }
}

pub fn cursor_from(cursor: &nessa_contract_work::shapes::IssueCursor) -> IssueCursor {
    IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}
