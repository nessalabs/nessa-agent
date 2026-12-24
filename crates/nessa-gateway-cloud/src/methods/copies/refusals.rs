use nessa_contract_cloud::shapes::CopiesErrorCode;
use nessa_copies::application::{ChangeProblem, ReadProblem, StatusProblem};

use crate::methods::refusal::Refusal;

pub(super) fn own(code: CopiesErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

pub(super) fn may_be_done(problem: &ChangeProblem) -> bool {
    !matches!(
        problem,
        ChangeProblem::ArtifactNotFound | ChangeProblem::NotCopyable | ChangeProblem::RequestReused
    )
}

pub(super) fn unknown(problem: StatusProblem) -> Refusal {
    own(match problem {
        StatusProblem::VaultLocked => CopiesErrorCode::VaultLocked,
        StatusProblem::StorageUnavailable => CopiesErrorCode::CopiesStorageUnavailable,
    })
}

pub(super) fn not_changed(problem: ChangeProblem) -> Refusal {
    use CopiesErrorCode as Code;
    own(match problem {
        ChangeProblem::VaultLocked => Code::VaultLocked,
        ChangeProblem::NotConnected => Code::NessaCloudNotConnected,
        ChangeProblem::AccountKeyMissing => Code::AccountKeyMissing,
        ChangeProblem::CloudUnavailable => Code::NessaCloudUpstreamUnavailable,
        ChangeProblem::ArtifactNotFound => Code::ArtifactNotFound,
        ChangeProblem::NotCopyable => Code::NotCopyable,
        ChangeProblem::RequestReused => Code::RequestConflict,
        ChangeProblem::StorageUnavailable => Code::CopiesStorageUnavailable,
    })
}

pub(super) fn unread(problem: ReadProblem) -> Refusal {
    use CopiesErrorCode as Code;
    own(match problem {
        ReadProblem::VaultLocked => Code::VaultLocked,
        ReadProblem::NotConnected => Code::NessaCloudNotConnected,
        ReadProblem::AccountKeyMissing => Code::AccountKeyMissing,
        ReadProblem::CloudUnavailable => Code::NessaCloudUpstreamUnavailable,
        ReadProblem::ComputerNotFound => Code::ComputerNotFound,
        ReadProblem::CopyNotFound => Code::CopyNotFound,
        ReadProblem::Unreadable => Code::CopyUnreadable,
        ReadProblem::InvalidRequest => return Refusal::INVALID,
        ReadProblem::StorageUnavailable => Code::CopiesStorageUnavailable,
    })
}

#[cfg(test)]
#[path = "../../../tests/methods/refusals/copies.rs"]
mod tests;
