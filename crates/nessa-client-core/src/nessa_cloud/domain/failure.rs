use nessa_cloud_client::{
    contract::Refusal, CallError, CallProblem, FinishSignInError, SignInPageProblem,
};
use std::{
    error::Error,
    fmt::{Display, Formatter, Result as FormatResult},
};

/// Why a Nessa Cloud call on the phone did not happen. Holds no token, no
/// key and no text from the service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloudFailure {
    /// What came back does not hold together: an answer for another sign-in,
    /// or one this client cannot read.
    InvalidAnswer,
    /// The person said no, or Nessa Cloud refused the request.
    Refused,
    /// Nobody is signed in on this phone, or its sign-in no longer counts
    /// because a newer one of the same person took its place.
    SignedOut,
    /// The service ended this phone's sign-in: it was removed from another
    /// device, or not used for 90 days.
    EndedElsewhere,
    /// The sign-in page's answer came too late; signing in again works.
    TooLate,
    /// Nessa Cloud could not be reached.
    Unreachable,
    /// Nessa Cloud asked this phone to slow down.
    RateLimited,
    /// This phone's clock is wrong, also after correcting it once.
    ClockOff,
    /// The keychain could not keep or read the account.
    Store,
    /// The person closed the sign-in page without finishing.
    NotFinished,
    /// A sign-out or a later sign-in took over meanwhile.
    Superseded,
    /// Nessa Cloud cannot answer now; trying later may work.
    Unavailable,
}

impl From<CallError> for CloudFailure {
    fn from(error: CallError) -> Self {
        match error.problem() {
            CallProblem::SignInRequired => Self::EndedElsewhere,
            CallProblem::SignInEnded => Self::Superseded,
            CallProblem::SlowDown { .. } => Self::RateLimited,
            CallProblem::ClockOff => Self::ClockOff,
            CallProblem::NotReached | CallProblem::NoAnswer => Self::Unreachable,
            CallProblem::Unavailable => Self::Unavailable,
            CallProblem::KeyUnavailable => Self::Store,
            CallProblem::Refused(_) | CallProblem::RefusedWithUnknownCode(_) => Self::Refused,
            _ => Self::InvalidAnswer,
        }
    }
}

impl From<FinishSignInError> for CloudFailure {
    fn from(error: FinishSignInError) -> Self {
        match error {
            FinishSignInError::AnswerIsForAnother => Self::InvalidAnswer,
            FinishSignInError::Call(error) => match error.refusal() {
                Some(Refusal::NotFound { .. }) => Self::TooLate,
                _ => error.into(),
            },
        }
    }
}

impl From<SignInPageProblem> for CloudFailure {
    fn from(problem: SignInPageProblem) -> Self {
        match problem {
            SignInPageProblem::NoRandomness => Self::Unavailable,
            SignInPageProblem::AnotherSignIn | SignInPageProblem::CannotOpen => Self::InvalidAnswer,
        }
    }
}

impl Display for CloudFailure {
    fn fmt(&self, output: &mut Formatter<'_>) -> FormatResult {
        output.write_str(match self {
            Self::InvalidAnswer => {
                "Nessa Cloud answered with something that does not hold together"
            }
            Self::Refused => "Nessa Cloud refused this phone",
            Self::SignedOut => "this phone is not signed in to Nessa Cloud",
            Self::EndedElsewhere => "this phone was signed out of Nessa Cloud from elsewhere",
            Self::TooLate => "the Nessa Cloud sign-in took too long",
            Self::Unreachable => "Nessa Cloud could not be reached",
            Self::RateLimited => "Nessa Cloud asked this phone to try again later",
            Self::ClockOff => "Nessa Cloud and this phone disagree about the time",
            Self::Store => "the Nessa Cloud account could not be kept on this phone",
            Self::NotFinished => "the Nessa Cloud sign-in was not finished",
            Self::Superseded => "a sign-out or a later sign-in took over",
            Self::Unavailable => "Nessa Cloud cannot answer now",
        })
    }
}

impl Error for CloudFailure {}
