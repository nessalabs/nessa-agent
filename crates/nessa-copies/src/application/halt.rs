use super::opening::OpenProblem;
use crate::domain::{CloudProblem, KeyProblem, SourceProblem, StoreProblem};
use nessa_cloud_sealing::SealingProblem;
use std::time::Duration;

const LONGEST_SLOW_DOWN: Duration = Duration::from_secs(3600);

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
    Leaving,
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

    fn slow_down(seconds: u32) -> Self {
        Self::Wait {
            on: Waiting::Cloud,
            at_least: Duration::from_secs(seconds.into()).min(LONGEST_SLOW_DOWN),
        }
    }

    pub(super) fn may_be_one_artifact(self) -> bool {
        matches!(self, Self::Wait { on: Waiting::Cloud | Waiting::Storage, at_least } if at_least.is_zero())
    }

    pub(super) fn cause(self) -> &'static str {
        match self {
            Self::Interrupted | Self::Leaving => "interrupted",
            Self::Moved | Self::Again => "try_again",
            Self::CopiesStopped => "copies_stopped",
            Self::Full => "limit_reached",
            Self::Artifact(cause) => cause,
            Self::Wait { on, .. } => match on {
                Waiting::Cloud => "cloud_unavailable",
                Waiting::SignIn => "sign_in_required",
                Waiting::VaultLocked => "vault_locked",
                Waiting::KeyMissing => "account_key_missing",
                Waiting::Storage => "storage_unavailable",
            },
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
            CloudProblem::SlowDown { seconds } => Self::slow_down(seconds),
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
            KeyProblem::SlowDown { seconds } => Self::slow_down(seconds),
            KeyProblem::StorageUnavailable => Self::wait(Waiting::Storage),
            KeyProblem::NotFound => Self::Artifact("key_not_found"),
            KeyProblem::NotTrusted => Self::Artifact("key_not_trusted"),
        }
    }
}

pub(super) fn storage_failed(detail: &str) {
    tracing::warn!(%detail, "cloud copies: storage failed");
}

pub(super) fn artifacts_failed(detail: &str) {
    tracing::warn!(%detail, "cloud copies: an artifact could not be read");
}

impl From<StoreProblem> for Halt {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::Moved => Self::Moved,
            StoreProblem::RequestReused => Self::Again,
            StoreProblem::Unavailable(detail) | StoreProblem::Corrupt(detail) => {
                storage_failed(&detail);
                Self::wait(Waiting::Storage)
            }
        }
    }
}

impl From<OpenProblem> for Halt {
    fn from(problem: OpenProblem) -> Self {
        match problem {
            OpenProblem::Key(problem) => problem.into(),
            OpenProblem::Store(problem) => problem.into(),
        }
    }
}

impl From<SourceProblem> for Halt {
    fn from(problem: SourceProblem) -> Self {
        match problem {
            SourceProblem::Gone => Self::Again,
            SourceProblem::Unavailable(detail) => {
                artifacts_failed(&detail);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_down_is_kept_but_never_longer_than_an_hour() {
        for (seconds, waits) in [(30, 30), (3_600, 3_600), (u32::MAX, 3_600)] {
            let expected = Halt::Wait {
                on: Waiting::Cloud,
                at_least: Duration::from_secs(waits),
            };
            for halt in [
                Halt::from(CloudProblem::SlowDown { seconds }),
                Halt::from(KeyProblem::SlowDown { seconds }),
            ] {
                assert_eq!(halt, expected);
                assert!(!halt.may_be_one_artifact());
            }
        }
    }
}
