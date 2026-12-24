use nessa_contract_work::methods::{
    IssueProvidersCloseIssueError, IssuesAddCommentError, IssuesCallSlotError, IssuesCreateError,
    IssuesGetError, IssuesGetGithubError, IssuesGetSourceError, IssuesGetTextError,
    IssuesListChildrenError, IssuesListError, IssuesOpenSlotError, IssuesSetExternalLinkError,
    IssuesSetHelperError, IssuesSetLeadError, IssuesSetSourceError, IssuesSetStatusError,
    IssuesSyncSourceError, IssuesUpdateError,
};
use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_issues::application::IssueError;
use nessa_issues_wire::{error_code, Malformed};
use nessa_product_values::{ErrorCode, SharedRefusal};

pub(super) trait Told: ErrorCode + Sized {
    fn told(code: IssueErrorCode) -> Option<Reason<Self>>;
}

pub(super) fn malformed<E>(_: Malformed) -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

pub(super) fn refused<E: Told>(code: IssueErrorCode) -> Refused<E> {
    if code == IssueErrorCode::InvalidRequest {
        return malformed(Malformed);
    }
    Refused::nothing_done(E::told(code).unwrap_or_else(|| {
        tracing::warn!(
            code = code.as_str(),
            "an issue method refused with a code it does not list"
        );
        Reason::Shared(SharedRefusal::Unavailable)
    }))
}

pub(super) fn unsure<E>(refused: Refused<E>) -> Refused<E> {
    match refused {
        Refused::Because(error) | Refused::Unknown(error) => Refused::Unknown(error),
        Refused::Shared(shared) | Refused::UnknownShared(shared) => Refused::UnknownShared(shared),
    }
}

pub(super) fn unread<E: Told>(error: IssueError) -> Refused<E> {
    refused(error_code(&error))
}

pub(super) fn unchanged<E: Told>(error: IssueError) -> Refused<E> {
    match error {
        IssueError::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        IssueError::NotFound
        | IssueError::Stale
        | IssueError::Refused(_)
        | IssueError::NotPermitted { .. }
        | IssueError::PolicyUnavailable
        | IssueError::SourcedElsewhere
        | IssueError::ParentCycle
        | IssueError::ParentTooDeep
        | IssueError::ParentOtherProject => refused(error_code(&error)),
    }
}

macro_rules! told {
    ($($error:ident { $($code:ident)* })*) => {$(
        impl Told for $error {
            fn told(code: IssueErrorCode) -> Option<Reason<Self>> {
                match code {
                    IssueErrorCode::IssueNotFound => Some(reason!(Self, IssueNotFound)),
                    IssueErrorCode::NotAllowed => Some(reason!(Self, NotAllowed)),
                    IssueErrorCode::Unavailable => Some(reason!(Self, Unavailable)),
                    $(IssueErrorCode::$code => Some(reason!(Self, $code)),)*
                    _ => None,
                }
            }
        }
    )*};
}

told! {
    IssuesCreateError {
        IssueParentTooDeep IssueParentOtherProject ProjectIssuesExternal IssueLinkLimitReached
        SessionNotFound SessionNotStarted
    }
    IssuesGetError {}
    IssuesOpenSlotError { RevisionMoved IssueSlotClosed IssueSlotLimitReached IssueSourceUnreachable }
    IssuesCallSlotError { RevisionMoved IssueSlotClosed IssueSourceUnreachable }
    IssuesGetTextError {}
    IssuesListChildrenError {}
    IssuesGetGithubError {
        IssueSourceNotConnected IssueSourceUnauthorized
        IssueSourceUnreachable IssueSourceRateLimited
    }
    IssuesUpdateError {
        RevisionMoved IssueUnchanged IssueMirrorField IssueOwnParent IssueParentCycle
        IssueParentTooDeep IssueParentOtherProject ProjectIssuesExternal
    }
    IssuesSetStatusError {
        RevisionMoved IssueStatusMove
    }
    IssuesSetLeadError {
        RevisionMoved IssueClosed AlreadyLinked NotLinked
        SessionNotFound SessionNotStarted
    }
    IssuesSetHelperError {
        RevisionMoved IssueClosed AlreadyLinked NotLinked
        IssueHelperLimitReached SessionNotFound
    }
    IssuesAddCommentError {}
    IssuesSetExternalLinkError {
        RevisionMoved AlreadyLinked NotLinked IssueLinkLimitReached IssueMirrorField
    }
}

macro_rules! told_without_an_issue {
    ($($error:ident { $($code:ident)* })*) => {$(
        impl Told for $error {
            fn told(code: IssueErrorCode) -> Option<Reason<Self>> {
                match code {
                    IssueErrorCode::Unavailable => Some(reason!(Self, Unavailable)),
                    $(IssueErrorCode::$code => Some(reason!(Self, $code)),)*
                    _ => None,
                }
            }
        }
    )*};
}

told_without_an_issue! {
    IssuesListError { NotAllowed }
    IssuesGetSourceError { NotAllowed }
    IssuesSetSourceError {
        NotAllowed RevisionMoved IssueSourceNotConnected IssueSourceNotFound
        IssueSourceUnauthorized IssueSourceUnreachable
    }
    IssuesSyncSourceError {
        NotAllowed ProjectIssuesNotExternal IssueSourcePending RevisionMoved
    }
    IssueProvidersCloseIssueError { RevisionMoved }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_029_a_save_that_did_not_answer_may_have_happened() {
        assert_eq!(
            unchanged::<IssuesAddCommentError>(IssueError::Unavailable),
            Refused::UnknownShared(SharedRefusal::Unavailable)
        );
        for (error, told) in [
            (IssueError::PolicyUnavailable, SharedRefusal::Unavailable),
            (
                IssueError::Stale,
                SharedRefusal::RevisionMoved { revision: None },
            ),
        ] {
            assert_eq!(
                unchanged::<IssuesUpdateError>(error),
                Refused::Shared(told)
            );
        }
        for (error, told) in [
            (
                IssueError::SourcedElsewhere,
                IssuesUpdateError::ProjectIssuesExternal,
            ),
        ] {
            assert_eq!(unchanged(error), Refused::Because(told));
        }
        assert_eq!(
            unread::<IssuesGetTextError>(IssueError::Unavailable),
            Refused::Shared(SharedRefusal::Unavailable)
        );
    }
}
