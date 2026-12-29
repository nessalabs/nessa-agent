use nessa_account_key::application::ChangeProblem;
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_client::{CallError, CallProblem};
use nessa_contract_cloud::shapes::AccountKeyErrorCode;
use nessa_product_values::SharedRefusal;

use crate::methods::its_person::NotAdmitted;
use crate::methods::refusal::Refusal;

pub(super) fn own(code: AccountKeyErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

pub(super) fn refused(problem: AccountKeyProblem) -> Refusal {
    own(code_of(&problem))
}

pub(super) fn not_changed(problem: ChangeProblem) -> Refusal {
    let refusal = match problem {
        ChangeProblem::NotConfirmed => own(AccountKeyErrorCode::NotConfirmed),
        ChangeProblem::RequestReused => own(AccountKeyErrorCode::RequestReused),
        ChangeProblem::Key(problem) => refused(problem),
    };
    refusal.perhaps_done()
}

pub(super) fn not_its_person(why: NotAdmitted) -> (&'static str, Refusal) {
    let problem = match why {
        NotAdmitted::VaultLocked => AccountKeyProblem::VaultLocked,
        NotAdmitted::StorageUnavailable => AccountKeyProblem::StorageUnavailable,
        NotAdmitted::NobodySignedIn | NotAdmitted::SigningOut => AccountKeyProblem::NotConnected,
        NotAdmitted::SomebodyElses => {
            return ("not_allowed", Refusal::shared(SharedRefusal::NotAllowed));
        }
    };
    (problem.cause(), refused(problem))
}

pub(super) fn not_answered(error: &CallError) -> Refusal {
    own(match error.problem() {
        CallProblem::SignInRequired | CallProblem::SignInEnded => {
            AccountKeyErrorCode::CloudNotConnected
        }
        _ => AccountKeyErrorCode::CloudUnreachable,
    })
}

fn code_of(problem: &AccountKeyProblem) -> AccountKeyErrorCode {
    use AccountKeyErrorCode as Code;
    use AccountKeyProblem as Problem;
    match problem {
        Problem::VaultLocked | Problem::NeedsUnlock => Code::VaultLocked,
        Problem::StorageUnavailable | Problem::NoRandomness => Code::Unavailable,
        Problem::AuditUnavailable => Code::AuditUnavailable,
        Problem::NotConnected | Problem::Service(KeyServiceProblem::SignInRequired) => {
            Code::CloudNotConnected
        }
        Problem::AlreadyExists => Code::AccountKeyExists,
        Problem::Missing => Code::AccountKeyMissing,
        Problem::Replaced { .. } => Code::AccountKeyReplaced,
        Problem::RecoveryCodeNeeded => Code::RecoveryCodeNeeded,
        Problem::RecoveryCodeMissing => Code::RecoveryCodeMissing,
        Problem::RecoveryCodeWrong => Code::RecoveryCodeWrong,
        Problem::ApprovalNotFound => Code::ApprovalNotFound,
        Problem::ApprovalNumberWrong => Code::ApprovalNumberWrong,
        Problem::DeviceNotFound => Code::DeviceNotFound,
        Problem::LastDevice => Code::LastDevice,
        Problem::NessaCannotHelp => Code::NessaCannotHelp,
        Problem::Service(_)
        | Problem::KeyChanging
        | Problem::NotTrusted
        | Problem::PersonChanged { .. }
        | Problem::PersonNotFound
        | Problem::TooManyPeople
        | Problem::KeyNotFound
        | Problem::NotAllowed => Code::CloudUnreachable,
    }
}
