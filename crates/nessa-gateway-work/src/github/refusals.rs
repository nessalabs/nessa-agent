use nessa_contract_work::methods::{
    GithubAddCommentError, GithubAddReactionError, GithubCancelConnectError, GithubConnectError,
    GithubCreateIssueError, GithubDisconnectError, GithubFindPullError, GithubGetDescriptionError,
    GithubGetFeedError, GithubGetPullError, GithubGetStatusError, GithubListCommentsError,
    GithubListIssuesError, GithubListPullFilesError, GithubListRepositoriesError,
    GithubMergePullError, GithubRemoveReactionError, GithubSetLiveEventsError,
};
use nessa_gateway_frame::Refused;
use nessa_github::application::GithubReadFailure;
use nessa_github::domain::GithubRepository;
use nessa_github_access::GithubReadError;
use nessa_product_values::{ErrorCode, SharedRefusal};

pub(super) trait Everywhere: ErrorCode {
    const VAULT_LOCKED: Self;
}

pub(super) trait AboutTheSignIn: Everywhere {
    const LIVE_UNAVAILABLE: Self;
}

pub(super) trait FromGithub: Everywhere {
    const NOT_CONNECTED: Self;
    const UNREACHABLE: Self;
}

pub(super) trait AboutOne: FromGithub {
    const NOT_FOUND: Self;
    const REJECTED: Self;
}

pub(super) trait AboutAChange: AboutOne {
    const AUDIT_UNAVAILABLE: Self;
    const HEAD_MOVED: Self;
    const NOT_MERGEABLE: Self;
}

macro_rules! everywhere {
    ($($error:ident)*) => {$(
        impl Everywhere for $error {
            const VAULT_LOCKED: Self = Self::VaultLocked;
        }
    )*};
}

macro_rules! about_the_sign_in {
    ($($error:ident)*) => {
        everywhere! { $($error)* }
        $(impl AboutTheSignIn for $error {
            const LIVE_UNAVAILABLE: Self = Self::GithubLiveUnavailable;
        })*
    };
}

macro_rules! from_github {
    ($($error:ident)*) => {
        everywhere! { $($error)* }
        $(impl FromGithub for $error {
            const NOT_CONNECTED: Self = Self::GithubNotConnected;
            const UNREACHABLE: Self = Self::GithubUnreachable;
        })*
    };
}

macro_rules! about_one {
    ($($error:ident)*) => {
        from_github! { $($error)* }
        $(impl AboutOne for $error {
            const NOT_FOUND: Self = Self::GithubNotFound;
            const REJECTED: Self = Self::GithubRejected;
        })*
    };
}

about_one! {
    GithubFindPullError GithubGetPullError GithubListPullFilesError GithubMergePullError GithubCreateIssueError
}

impl AboutAChange for GithubMergePullError {
    const AUDIT_UNAVAILABLE: Self = Self::AuditUnavailable;
    const HEAD_MOVED: Self = Self::GithubHeadMoved;
    const NOT_MERGEABLE: Self = Self::GithubNotMergeable;
}

impl AboutAChange for GithubCreateIssueError {
    const AUDIT_UNAVAILABLE: Self = Self::AuditUnavailable;
    const HEAD_MOVED: Self = Self::GithubRejected;
    const NOT_MERGEABLE: Self = Self::GithubRejected;
}

about_the_sign_in! {
    GithubGetStatusError GithubSetLiveEventsError GithubConnectError GithubCancelConnectError
    GithubDisconnectError
}

from_github! {
    GithubListRepositoriesError GithubGetFeedError GithubListIssuesError GithubGetDescriptionError
    GithubListCommentsError GithubAddCommentError
    GithubAddReactionError GithubRemoveReactionError
}

pub(super) fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

pub(super) fn repository_named<E>(full_name: &str) -> Result<GithubRepository, Refused<E>> {
    let (owner, name) = full_name.split_once('/').ok_or_else(malformed)?;
    GithubRepository::new(owner, name).map_err(|_| malformed())
}

pub(super) fn is_auth_error(error: &GithubReadError) -> bool {
    matches!(
        error,
        GithubReadError::NotConnected | GithubReadError::Api(GithubReadFailure::Unauthorized)
    )
}

fn because<E: FromGithub>(error: &GithubReadError) -> E {
    if is_auth_error(error) {
        E::NOT_CONNECTED
    } else {
        E::UNREACHABLE
    }
}

pub(super) fn about_it<E: AboutOne>(error: &GithubReadError) -> E {
    match error {
        GithubReadError::Api(GithubReadFailure::NotFound | GithubReadFailure::Moved) => {
            E::NOT_FOUND
        }
        GithubReadError::Api(GithubReadFailure::Forbidden | GithubReadFailure::NotWritten(_)) => {
            E::REJECTED
        }
        _ => because(error),
    }
}

pub(super) fn unopened<E: AboutOne>(error: GithubReadError) -> Refused<E> {
    Refused::Because(about_it(&error))
}

pub(super) fn unread<E: FromGithub>(error: GithubReadError) -> Refused<E> {
    Refused::Because(because(&error))
}

pub(super) fn unwritten<E: FromGithub>(error: GithubReadError) -> Refused<E> {
    let why = because(&error);
    if error.may_have_landed() {
        Refused::Unknown(why)
    } else {
        Refused::Because(why)
    }
}
