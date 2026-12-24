use nessa_product_values::ErrorCode;
use workspace_sdk::domain::machines::{Need, Refused as Rejected};

use super::*;

fn rejected(cause: RefusalCause) -> CloudBoxError {
    let detail = "wrong_image";
    CloudBoxError::Machine(MachineError::AdmissionRejected(Rejected { cause, detail }))
}

fn told<E: ErrorCode>(refused: &Refused<E>) -> (&'static str, bool) {
    match refused {
        Refused::Because(code) => (code.code(), true),
        Refused::Shared(code) => (code.code(), true),
        Refused::Unknown(code) => (code.code(), false),
        Refused::UnknownShared(code) => (code.code(), false),
    }
}

type Told = (&'static str, bool);

fn every_error() -> Vec<(CloudBoxError, Told)> {
    let machine = CloudBoxError::Machine;
    vec![
        (CloudBoxError::InvalidName, ("invalid_request", true)),
        (CloudBoxError::InvalidId, ("invalid_request", true)),
        (CloudBoxError::InvalidUrl, ("invalid_request", false)),
        (
            CloudBoxError::AlreadyExists,
            ("cloud_box_already_exists", true),
        ),
        (CloudBoxError::NotFound, ("cloud_box_not_found", true)),
        (CloudBoxError::NotActive, ("cloud_box_not_active", false)),
        (
            CloudBoxError::BeingRemoved,
            ("cloud_box_being_removed", false),
        ),
        (
            CloudBoxError::ActiveWorkInFlight,
            ("cloud_box_active_work", false),
        ),
        (CloudBoxError::StopUnsettled, ("cloud_box_stopping", false)),
        (
            CloudBoxError::StillRunning,
            ("cloud_box_still_running", false),
        ),
        (CloudBoxError::InUse, ("cloud_box_in_use", true)),
        (
            CloudBoxError::AccountDisconnected,
            ("cloud_not_configured", true),
        ),
        (
            CloudBoxError::OnAnotherAccount,
            ("cloud_box_on_another_account", true),
        ),
        (
            CloudBoxError::OnThisAccount,
            ("cloud_box_on_this_account", true),
        ),
        (CloudBoxError::VaultLocked, ("vault_locked", true)),
        (
            CloudBoxError::ImageMissing,
            ("cloud_box_image_missing", false),
        ),
        (
            CloudBoxError::MachineGone,
            ("cloud_box_machine_gone", false),
        ),
        (
            CloudBoxError::AnotherMachine,
            ("cloud_box_another_machine", false),
        ),
        (
            CloudBoxError::LostItsLabel,
            ("cloud_box_lost_its_label", false),
        ),
        (
            CloudBoxError::SetupFailed("x".into()),
            ("cloud_box_bootstrap_failed", false),
        ),
        (
            CloudBoxError::RecordUnavailable("x".into()),
            ("cloud_box_storage_unavailable", false),
        ),
        (
            CloudBoxError::AuditDeliveryFailed {
                operation: Some(Box::new(CloudBoxError::InUse)),
                audit: "disk full".into(),
            },
            ("cloud_box_storage_unavailable", false),
        ),
        (
            machine(MachineError::InvalidInput),
            ("cloud_box_not_offered", true),
        ),
        (
            machine(MachineError::NotOffered(Need::Connections)),
            ("cloud_box_not_offered", true),
        ),
        (
            machine(MachineError::NotRunning),
            ("cloud_box_not_running", false),
        ),
        (machine(MachineError::Held), ("cloud_box_held", false)),
        (machine(MachineError::MoveEnded), ("cloud_box_held", false)),
        (
            machine(MachineError::Unauthorized),
            ("cloud_box_sign_in_refused", false),
        ),
        (machine(MachineError::Funds), ("cloud_box_no_funds", false)),
        (
            machine(MachineError::EnvironmentUnavailable),
            ("cloud_box_account_not_ready", false),
        ),
        (
            machine(MachineError::Ambiguous),
            ("cloud_box_several_machines", false),
        ),
        (
            rejected(RefusalCause::Pending),
            ("cloud_box_still_being_set_up", false),
        ),
        (
            rejected(RefusalCause::WrongImage),
            ("cloud_box_admission_refused", false),
        ),
        (
            machine(MachineError::Missing),
            ("cloud_box_machine_gone", false),
        ),
        (
            machine(MachineError::KeyRetired),
            ("cloud_box_being_removed", false),
        ),
        (
            machine(MachineError::Records),
            ("cloud_box_storage_unavailable", false),
        ),
        (
            machine(MachineError::ProvisioningUncertain),
            ("cloud_box_no_clear_answer", false),
        ),
        (
            machine(MachineError::Timeout),
            ("cloud_box_no_clear_answer", false),
        ),
        (
            machine(MachineError::Provider),
            ("cloud_box_no_clear_answer", false),
        ),
        (
            machine(MachineError::KeyTaken),
            ("cloud_box_no_clear_answer", false),
        ),
        (
            machine(MachineError::TooLarge),
            ("cloud_box_no_clear_answer", false),
        ),
    ]
}

fn told_by<E: ErrorCode>() -> Vec<&'static str>
where
    Refused<E>: From<CloudBoxError>,
{
    let mut codes = Vec::new();
    for (error, expected) in every_error() {
        let answered = told(&Refused::<E>::from(error.clone()));
        if answered == ("temporarily_unavailable", false) {
            continue;
        }
        assert_eq!(answered, expected, "{error:?}");
        if answered.0 != "invalid_request" {
            codes.push(answered.0);
        }
    }
    codes.sort_unstable();
    codes.dedup();
    codes
}

#[test]
fn spec_boxmachine_009_each_answer_of_a_cloud_has_a_code_and_says_what_changed() {
    for (error, expected) in every_error() {
        assert_eq!(code(&error).as_str(), expected.0, "{error:?}");
        assert_eq!(error.changed_nothing(), expected.1, "{error:?}");
    }
}

#[test]
fn spec_boxmachine_009_each_method_tells_the_codes_it_can_meet() {
    let methods: [(Vec<&str>, &[&str]); 8] = [
        (
            told_by::<CloudBoxesListError>(),
            &["cloud_box_storage_unavailable"],
        ),
        (
            told_by::<CloudBoxesCreateError>(),
            &[
                "cloud_box_account_not_ready",
                "cloud_box_admission_refused",
                "cloud_box_already_exists",
                "cloud_box_another_machine",
                "cloud_box_being_removed",
                "cloud_box_bootstrap_failed",
                "cloud_box_held",
                "cloud_box_image_missing",
                "cloud_box_lost_its_label",
                "cloud_box_machine_gone",
                "cloud_box_no_clear_answer",
                "cloud_box_no_funds",
                "cloud_box_not_active",
                "cloud_box_not_found",
                "cloud_box_not_offered",
                "cloud_box_not_running",
                "cloud_box_on_another_account",
                "cloud_box_several_machines",
                "cloud_box_sign_in_refused",
                "cloud_box_still_being_set_up",
                "cloud_box_stopping",
                "cloud_box_storage_unavailable",
                "cloud_not_configured",
                "vault_locked",
            ],
        ),
        (
            told_by::<CloudBoxesEnsureError>(),
            &[
                "cloud_box_account_not_ready",
                "cloud_box_admission_refused",
                "cloud_box_another_machine",
                "cloud_box_being_removed",
                "cloud_box_bootstrap_failed",
                "cloud_box_held",
                "cloud_box_image_missing",
                "cloud_box_lost_its_label",
                "cloud_box_machine_gone",
                "cloud_box_no_clear_answer",
                "cloud_box_no_funds",
                "cloud_box_not_active",
                "cloud_box_not_offered",
                "cloud_box_not_running",
                "cloud_box_on_another_account",
                "cloud_box_several_machines",
                "cloud_box_sign_in_refused",
                "cloud_box_still_being_set_up",
                "cloud_box_stopping",
                "cloud_box_storage_unavailable",
                "cloud_not_configured",
                "vault_locked",
            ],
        ),
        (
            told_by::<CloudBoxesWakeError>(),
            &[
                "cloud_box_account_not_ready",
                "cloud_box_admission_refused",
                "cloud_box_another_machine",
                "cloud_box_being_removed",
                "cloud_box_bootstrap_failed",
                "cloud_box_held",
                "cloud_box_lost_its_label",
                "cloud_box_machine_gone",
                "cloud_box_no_clear_answer",
                "cloud_box_no_funds",
                "cloud_box_not_active",
                "cloud_box_not_found",
                "cloud_box_not_offered",
                "cloud_box_not_running",
                "cloud_box_on_another_account",
                "cloud_box_several_machines",
                "cloud_box_sign_in_refused",
                "cloud_box_still_being_set_up",
                "cloud_box_stopping",
                "cloud_box_storage_unavailable",
                "cloud_not_configured",
                "vault_locked",
            ],
        ),
        (
            told_by::<CloudBoxesSleepError>(),
            &[
                "cloud_box_account_not_ready",
                "cloud_box_active_work",
                "cloud_box_being_removed",
                "cloud_box_bootstrap_failed",
                "cloud_box_held",
                "cloud_box_machine_gone",
                "cloud_box_no_clear_answer",
                "cloud_box_no_funds",
                "cloud_box_not_active",
                "cloud_box_not_found",
                "cloud_box_not_offered",
                "cloud_box_not_running",
                "cloud_box_on_another_account",
                "cloud_box_several_machines",
                "cloud_box_sign_in_refused",
                "cloud_box_still_running",
                "cloud_box_stopping",
                "cloud_box_storage_unavailable",
                "cloud_not_configured",
                "vault_locked",
            ],
        ),
        (
            told_by::<CloudBoxesRenameError>(),
            &[
                "cloud_box_being_removed",
                "cloud_box_not_found",
                "cloud_box_storage_unavailable",
            ],
        ),
        (
            told_by::<CloudBoxesDeleteError>(),
            &[
                "cloud_box_account_not_ready",
                "cloud_box_being_removed",
                "cloud_box_held",
                "cloud_box_in_use",
                "cloud_box_machine_gone",
                "cloud_box_no_clear_answer",
                "cloud_box_no_funds",
                "cloud_box_not_active",
                "cloud_box_not_found",
                "cloud_box_not_offered",
                "cloud_box_on_another_account",
                "cloud_box_several_machines",
                "cloud_box_sign_in_refused",
                "cloud_box_storage_unavailable",
                "cloud_not_configured",
                "vault_locked",
            ],
        ),
        (
            told_by::<CloudBoxesRemoveError>(),
            &[
                "cloud_box_account_not_ready",
                "cloud_box_held",
                "cloud_box_in_use",
                "cloud_box_no_clear_answer",
                "cloud_box_no_funds",
                "cloud_box_not_active",
                "cloud_box_not_found",
                "cloud_box_not_offered",
                "cloud_box_on_this_account",
                "cloud_box_sign_in_refused",
                "cloud_box_storage_unavailable",
                "vault_locked",
            ],
        ),
    ];
    for (answered, listed) in methods {
        assert_eq!(answered, listed);
    }
}
