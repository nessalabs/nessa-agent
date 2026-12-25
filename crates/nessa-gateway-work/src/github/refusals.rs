use nessa_contract_work::methods::{
    GithubAddCommentError, GithubAddReactionError, GithubCancelConnectError, GithubConnectError,
    GithubDisconnectError, GithubGetDescriptionError, GithubGetFeedError, GithubGetStatusError,
    GithubListCommentsError, GithubListIssuesError, GithubListRepositoriesError,
    GithubRemoveReactionError, GithubSetLiveEventsError,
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

pub(super) fn unread<E: FromGithub>(error: GithubReadError) -> Refused<E> {
    Refused::Because(because(&error))
}

pub(super) fn unwritten<E: FromGithub>(error: GithubReadError) -> Refused<E> {
    let may_have_landed = match error {
        GithubReadError::NotConnected => false,
        GithubReadError::Cancelled => true,
        GithubReadError::Api(failure) => match failure {
            GithubReadFailure::NotFound
            | GithubReadFailure::Unauthorized
            | GithubReadFailure::Forbidden
            | GithubReadFailure::RateLimited
            | GithubReadFailure::Moved => false,
            GithubReadFailure::Unreachable
            | GithubReadFailure::TooLarge
            | GithubReadFailure::InvalidAnswer => true,
        },
    };
    let why = because(&error);
    if may_have_landed {
        Refused::Unknown(why)
    } else {
        Refused::Because(why)
    }
}
