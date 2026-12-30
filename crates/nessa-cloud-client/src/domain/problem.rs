use std::{fmt, time::Duration};

use nessa_cloud_client_core::Applied;
use nessa_cloud_contract::Refusal;

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallProblem {
    Refused(Box<Refusal>),
    RefusedWithUnknownCode(String),
    SignInRequired,
    SignInEnded,
    SlowDown { retry_after: Duration },
    ClockOff,
    NotReached,
    NoAnswer,
    Unavailable,
    AnswerTooLarge,
    AnswerNotUnderstood,
    KeyUnavailable,
    CannotBeSent,
}

impl CallProblem {
    #[must_use]
    pub fn needs_sign_in(&self) -> bool {
        matches!(self, Self::SignInRequired | Self::SignInEnded)
    }

    #[must_use]
    pub fn is_malformed_answer(&self) -> bool {
        matches!(self, Self::AnswerNotUnderstood | Self::AnswerTooLarge)
    }

    #[must_use]
    pub fn retry_after_secs(&self) -> Option<u32> {
        match self {
            Self::SlowDown { retry_after } => {
                Some(u32::try_from(retry_after.as_millis().div_ceil(1_000)).unwrap_or(u32::MAX))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallError {
    problem: CallProblem,
    applied: Applied,
}

impl CallError {
    pub fn new(problem: CallProblem, applied: Applied) -> Self {
        Self { problem, applied }
    }

    pub fn problem(&self) -> &CallProblem {
        &self.problem
    }

    pub fn into_problem(self) -> CallProblem {
        self.problem
    }

    pub fn refusal(&self) -> Option<&Refusal> {
        match &self.problem {
            CallProblem::Refused(refusal) => Some(refusal),
            _ => None,
        }
    }

    pub fn applied(&self) -> Applied {
        self.applied
    }

    #[must_use]
    pub fn maybe_applied(&self) -> bool {
        self.applied == Applied::Unknown
    }
}

impl fmt::Display for CallError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match &self.problem {
            CallProblem::Refused(_) | CallProblem::RefusedWithUnknownCode(_) => {
                "Nessa Cloud refused the request"
            }
            CallProblem::SignInRequired => "Nessa Cloud doesn't know this sign-in any more",
            CallProblem::SignInEnded => "the sign-in ended during the call",
            CallProblem::SlowDown { .. } => "Nessa Cloud asked to wait longer than this call can",
            CallProblem::ClockOff => "Nessa Cloud and this device disagree about the time",
            CallProblem::NotReached => "Nessa Cloud was not reached",
            CallProblem::NoAnswer => "Nessa Cloud gave no answer",
            CallProblem::Unavailable => "Nessa Cloud could not finish the request",
            CallProblem::AnswerTooLarge => "the answer was larger than asked for",
            CallProblem::AnswerNotUnderstood => "the answer is not one the contract knows",
            CallProblem::KeyUnavailable => "the device's key can't be used now",
            CallProblem::CannotBeSent => "the request can't be written in the contract's form",
        })?;
        if self.applied == Applied::Unknown {
            out.write_str("; the change may have been made")?;
        }
        Ok(())
    }
}

impl std::error::Error for CallError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_helpers_classify_shared_cases() {
        assert!(CallProblem::SignInRequired.needs_sign_in());
        assert!(CallProblem::SignInEnded.needs_sign_in());
        assert!(!CallProblem::Unavailable.needs_sign_in());

        assert!(CallProblem::AnswerNotUnderstood.is_malformed_answer());
        assert!(CallProblem::AnswerTooLarge.is_malformed_answer());
        assert!(!CallProblem::CannotBeSent.is_malformed_answer());

        assert_eq!(
            CallProblem::SlowDown {
                retry_after: Duration::from_millis(1_001)
            }
            .retry_after_secs(),
            Some(2)
        );
        assert_eq!(CallProblem::Unavailable.retry_after_secs(), None);

        assert!(CallError::new(CallProblem::NoAnswer, Applied::Unknown).maybe_applied());
        assert!(!CallError::new(CallProblem::NotReached, Applied::No).maybe_applied());
    }
}
