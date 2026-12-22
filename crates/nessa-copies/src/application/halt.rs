use crate::domain::{CloudProblem, KeyProblem, SourceProblem, StoreProblem};
use nessa_cloud_sealing::SealingProblem;
use std::time::Duration;

pub(super) const KEY_NOT_FOUND: &str = "key_not_found";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Waiting {
    Cloud,
    SignIn,
    VaultLocked,
    KeyMissing,
    Storage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Halt {
    Interrupted,
    Moved,
    CopiesStopped,
    Again,
    Full,
    Artifact(&'static str),
    Wait { on: Waiting, at_least: Duration },
}

impl Halt {
    pub(super) fn wait(on: Waiting) -> Self {
        Self::Wait {
            on,
            at_least: Duration::ZERO,
        }
    }

    pub(super) fn whole_computer(self) -> Self {
        match self {
            Self::Artifact(_) | Self::Full => Self::wait(Waiting::Cloud),
            other => other,
        }
    }
}

impl From<CloudProblem> for Halt {
    fn from(problem: CloudProblem) -> Self {
        match problem {
            CloudProblem::Unavailable | CloudProblem::Malformed | CloudProblem::Paused => {
                Self::wait(Waiting::Cloud)
            }
            CloudProblem::SlowDown { seconds } => Self::Wait {
                on: Waiting::Cloud,
                at_least: Duration::from_secs(seconds.into()),
            },
            CloudProblem::SignInRequired => Self::wait(Waiting::SignIn),
            CloudProblem::CopiesStopped => Self::CopiesStopped,
            CloudProblem::AttemptReplaced
            | CloudProblem::Changed
            | CloudProblem::KeyReplaced
            | CloudProblem::AccountKeyReplaced
            | CloudProblem::PartsMissing
            | CloudProblem::CursorExpired => Self::Again,
            CloudProblem::LimitReached => Self::Full,
            CloudProblem::NotFound | CloudProblem::Refused { .. } => {
                Self::Artifact(problem.cause())
            }
        }
    }
}

impl From<KeyProblem> for Halt {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::VaultLocked => Self::wait(Waiting::VaultLocked),
            KeyProblem::Missing => Self::wait(Waiting::KeyMissing),
            KeyProblem::NotSignedIn => Self::wait(Waiting::SignIn),
            KeyProblem::Changing | KeyProblem::Unavailable => Self::wait(Waiting::Cloud),
            KeyProblem::NotFound => Self::Artifact(KEY_NOT_FOUND),
            KeyProblem::NotTrusted => Self::Artifact("key_not_trusted"),
        }
    }
}

impl From<StoreProblem> for Halt {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::Moved => Self::Moved,
            StoreProblem::RequestReused => Self::Again,
            StoreProblem::Unavailable(detail) | StoreProblem::Corrupt(detail) => {
                tracing::warn!(%detail, "cloud copies: storage failed");
                Self::wait(Waiting::Storage)
            }
        }
    }
}

impl From<SourceProblem> for Halt {
    fn from(problem: SourceProblem) -> Self {
        match problem {
            SourceProblem::Gone => Self::Again,
            SourceProblem::Unavailable(detail) => {
                tracing::warn!(%detail, "cloud copies: an artifact could not be read");
                Self::wait(Waiting::Storage)
            }
        }
    }
}

impl From<SealingProblem> for Halt {
    fn from(problem: SealingProblem) -> Self {
        match problem {
            SealingProblem::NoRandomness => Self::wait(Waiting::Storage),
            SealingProblem::Malformed
            | SealingProblem::CannotOpen
            | SealingProblem::UnusableKey => Self::Artifact("cannot_be_sealed"),
        }
    }
}
