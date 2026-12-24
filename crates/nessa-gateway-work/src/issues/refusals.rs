use nessa_contract_work::methods::{
    IssueChildrenError, IssueCommentError, IssueCreateError, IssueHandOffError,
    IssueLinkExternalError, IssueListError, IssueReadError, IssueReadGithubError,
    IssueReadSourceError, IssueReadTextError, IssueSetHelperError, IssueSetSourceError,
    IssueSetStatusError, IssueSlotCallError, IssueSlotError, IssueSyncError, IssueUpdateError,
    ProvidersCloseIssueError,
};
use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::Refused;
use nessa_issues::application::IssueError;
use nessa_issues_wire::{error_code, Malformed};
use nessa_product_values::{ErrorCode, SharedRefusal};

pub(super) trait Told: ErrorCode + Sized {
    const UNAVAILABLE: Self;

    fn told(code: IssueErrorCode) -> Option<Self>;
}

pub(super) fn malformed<E>(_: Malformed) -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

pub(super) fn refused<E: Told>(code: IssueErrorCode) -> Refused<E> {
    if code == IssueErrorCode::InvalidRequest {
        return malformed(Malformed);
    }
    Refused::Because(E::told(code).unwrap_or_else(|| {
        tracing::warn!(
            code = code.as_str(),
            "an issue method refused with a code it does not list"
        );
        E::UNAVAILABLE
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
        IssueError::Unavailable => Refused::Unknown(E::UNAVAILABLE),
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
            const UNAVAILABLE: Self = Self::IssuesUnavailable;

            fn told(code: IssueErrorCode) -> Option<Self> {
                match code {
                    IssueErrorCode::IssueNotFound => Some(Self::IssueNotFound),
                    IssueErrorCode::IssueNotPermitted => Some(Self::IssueNotPermitted),
                    IssueErrorCode::IssuesUnavailable => Some(Self::IssuesUnavailable),
                    $(IssueErrorCode::$code => Some(Self::$code),)*
                    _ => None,
                }
            }
        }
    )*};
}

told! {
    IssueCreateError {
        IssueParentTooDeep IssueParentOtherProject IssueProjectExternal IssueTooManyLinks
        IssueThreadNotFound IssueThreadNotStarted
    }
    IssueReadError {}
    IssueSlotError { IssueStale IssueSlotClosed IssueSlotCapacity IssueSourceUnreachable }
    IssueSlotCallError { IssueStale IssueSlotClosed IssueSourceUnreachable }
    IssueReadTextError {}
    IssueChildrenError {}
    IssueReadGithubError {
        IssueSourceNotConnected IssueSourceUnauthorized
        IssueSourceUnreachable IssueSourceRateLimited
    }
    IssueUpdateError {
        IssueStale IssueUnchanged IssueMirrorField IssueOwnParent IssueParentCycle
        IssueParentTooDeep IssueParentOtherProject IssueProjectExternal
    }
    IssueSetStatusError {
        IssueStale IssueStatusMove
    }
    IssueHandOffError {
        IssueStale IssueClosed IssueAlreadyThere IssueNotThere
        IssueThreadNotFound IssueThreadNotStarted
    }
    IssueSetHelperError {
        IssueStale IssueClosed IssueAlreadyThere IssueNotThere
        IssueTooManyHelpers IssueThreadNotFound
    }
    IssueCommentError {}
    IssueLinkExternalError {
        IssueStale IssueAlreadyThere IssueNotThere IssueTooManyLinks IssueMirrorField
    }
}

macro_rules! told_without_an_issue {
    ($($error:ident { $($code:ident)* })*) => {$(
        impl Told for $error {
            const UNAVAILABLE: Self = Self::IssuesUnavailable;

            fn told(code: IssueErrorCode) -> Option<Self> {
                match code {
                    IssueErrorCode::IssuesUnavailable => Some(Self::IssuesUnavailable),
                    $(IssueErrorCode::$code => Some(Self::$code),)*
                    _ => None,
                }
            }
        }
    )*};
}

told_without_an_issue! {
    IssueListError { IssueNotPermitted }
    IssueReadSourceError { IssueNotPermitted }
    IssueSetSourceError {
        IssueNotPermitted IssueSourceStale IssueSourceNotConnected IssueSourceNotFound
        IssueSourceUnauthorized IssueSourceUnreachable
    }
    IssueSyncError {
        IssueNotPermitted IssueProjectNotExternal IssueSourcePending IssueSourceStale
    }
    ProvidersCloseIssueError { IssueSourceStale }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_029_a_save_that_did_not_answer_may_have_happened() {
        assert_eq!(
            unchanged::<IssueCommentError>(IssueError::Unavailable),
            Refused::Unknown(IssueCommentError::IssuesUnavailable)
        );
        for (error, told) in [
            (
                IssueError::PolicyUnavailable,
                IssueUpdateError::IssuesUnavailable,
            ),
            (IssueError::Stale, IssueUpdateError::IssueStale),
            (
                IssueError::SourcedElsewhere,
                IssueUpdateError::IssueProjectExternal,
            ),
        ] {
            assert_eq!(unchanged(error), Refused::Because(told));
        }
        assert_eq!(
            unread::<IssueReadTextError>(IssueError::Unavailable),
            Refused::Because(IssueReadTextError::IssuesUnavailable)
        );
    }
}
