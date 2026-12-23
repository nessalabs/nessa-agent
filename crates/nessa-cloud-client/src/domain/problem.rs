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
