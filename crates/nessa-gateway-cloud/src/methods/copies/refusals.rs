use nessa_contract_cloud::shapes::CopiesErrorCode;
use nessa_copies::application::{ChangeProblem, ReadProblem, StatusProblem};

use crate::methods::refusal::Refusal;

pub(super) fn own(code: CopiesErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

pub(super) fn unknown(problem: StatusProblem) -> Refusal {
    own(match problem {
        StatusProblem::VaultLocked => CopiesErrorCode::VaultLocked,
        StatusProblem::StorageUnavailable => CopiesErrorCode::Unavailable,
    })
}

pub(super) fn not_changed(problem: ChangeProblem) -> Refusal {
    use CopiesErrorCode as Code;
    own(match problem {
        ChangeProblem::VaultLocked => Code::VaultLocked,
        ChangeProblem::NotConnected => Code::CloudNotConnected,
        ChangeProblem::AccountKeyMissing => Code::AccountKeyMissing,
        ChangeProblem::CloudUnavailable => Code::CloudUnreachable,
        ChangeProblem::ArtifactNotFound => Code::ArtifactNotFound,
        ChangeProblem::NotCopyable => Code::NotCopyable,
        ChangeProblem::RequestReused => Code::RequestReused,
        ChangeProblem::StorageUnavailable => Code::Unavailable,
    })
}

pub(super) fn unread(problem: ReadProblem) -> Refusal {
    use CopiesErrorCode as Code;
    own(match problem {
        ReadProblem::VaultLocked => Code::VaultLocked,
        ReadProblem::NotConnected => Code::CloudNotConnected,
        ReadProblem::AccountKeyMissing => Code::AccountKeyMissing,
        ReadProblem::CloudUnavailable => Code::CloudUnreachable,
        ReadProblem::ComputerNotFound => Code::ComputerNotFound,
        ReadProblem::CopyNotFound => Code::CopyNotFound,
        ReadProblem::Unreadable => Code::CopyUnreadable,
        ReadProblem::InvalidRequest => return Refusal::INVALID,
        ReadProblem::StorageUnavailable => Code::Unavailable,
    })
}
