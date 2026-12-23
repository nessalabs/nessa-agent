use nessa_issues::application::IssueError;
use nessa_issues::domain::IssueRefusal;
use nessa_protocol::product::generated as wire;

pub fn error_code(error: &IssueError) -> wire::IssueErrorCode {
    use wire::IssueErrorCode as Code;
    match error {
        IssueError::NotFound => Code::IssueNotFound,
        IssueError::Stale => Code::IssueStale,
        IssueError::NotPermitted { .. } => Code::IssueNotPermitted,
        IssueError::PolicyUnavailable | IssueError::Unavailable => Code::IssuesUnavailable,
        IssueError::SourcedElsewhere => Code::IssueProjectExternal,
        IssueError::ParentCycle => Code::IssueParentCycle,
        IssueError::ParentTooDeep => Code::IssueParentTooDeep,
        IssueError::ParentOtherProject => Code::IssueParentOtherProject,
        IssueError::Refused(refusal) => match refusal {
            IssueRefusal::Stale => Code::IssueStale,
            IssueRefusal::Closed => Code::IssueClosed,
            IssueRefusal::StatusMove => Code::IssueStatusMove,
            IssueRefusal::AlreadyThere => Code::IssueAlreadyThere,
            IssueRefusal::NotThere => Code::IssueNotThere,
            IssueRefusal::Unchanged => Code::IssueUnchanged,
            IssueRefusal::OwnParent => Code::IssueOwnParent,
            IssueRefusal::TooManyLinks => Code::IssueTooManyLinks,
            IssueRefusal::TooManyHelpers => Code::IssueTooManyHelpers,
            IssueRefusal::MirrorField => Code::IssueMirrorField,
        },
    }
}
