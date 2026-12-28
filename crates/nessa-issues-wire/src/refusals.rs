use nessa_issues::application::IssueError;
use nessa_issues::domain::IssueRefusal;

pub fn error_code(error: &IssueError) -> nessa_contract_work::shapes::IssueErrorCode {
    use nessa_contract_work::shapes::IssueErrorCode as Code;
    match error {
        IssueError::NotFound => Code::IssueNotFound,
        IssueError::Stale => Code::RevisionMoved,
        IssueError::NotPermitted { .. } => Code::NotAllowed,
        IssueError::PolicyUnavailable | IssueError::Unavailable => Code::Unavailable,
        IssueError::SourcedElsewhere => Code::ProjectIssuesExternal,
        IssueError::ParentCycle => Code::IssueParentCycle,
        IssueError::ParentTooDeep => Code::IssueParentTooDeep,
        IssueError::ParentOtherProject => Code::IssueParentOtherProject,
        IssueError::Reused => Code::RequestReused,
        IssueError::Refused(refusal) => match refusal {
            IssueRefusal::Stale => Code::RevisionMoved,
            IssueRefusal::Closed => Code::IssueClosed,
            IssueRefusal::StatusMove => Code::IssueStatusMove,
            IssueRefusal::AlreadyThere => Code::AlreadyLinked,
            IssueRefusal::NotThere => Code::NotLinked,
            IssueRefusal::Unchanged => Code::IssueUnchanged,
            IssueRefusal::OwnParent => Code::IssueOwnParent,
            IssueRefusal::TooManyLinks => Code::IssueLinkLimitReached,
            IssueRefusal::TooManyHelpers => Code::IssueHelperLimitReached,
            IssueRefusal::MirrorField => Code::IssueMirrorField,
        },
    }
}
