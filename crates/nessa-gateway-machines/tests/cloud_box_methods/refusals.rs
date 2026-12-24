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
        (CloudBoxError::AlreadyExists, ("box_exists", true)),
        (CloudBoxError::NotFound, ("box_not_found", true)),
        (CloudBoxError::NotActive, ("box_not_active", false)),
        (CloudBoxError::BeingRemoved, ("box_being_removed", false)),
        (
            CloudBoxError::ActiveWorkInFlight,
            ("box_active_work", false),
        ),
        (CloudBoxError::StopUnsettled, ("box_stopping", false)),
        (CloudBoxError::StillRunning, ("box_still_running", false)),
        (CloudBoxError::InUse, ("box_in_use", true)),
        (
            CloudBoxError::AccountDisconnected,
            ("box_provider_not_connected", true),
        ),
        (
            CloudBoxError::OnAnotherAccount,
            ("box_on_another_account", true),
        ),
        (CloudBoxError::OnThisAccount, ("box_on_this_account", true)),
        (CloudBoxError::VaultLocked, ("vault_locked", true)),
        (CloudBoxError::ImageMissing, ("box_image_missing", false)),
        (CloudBoxError::MachineGone, ("box_machine_gone", false)),
        (
            CloudBoxError::AnotherMachine,
            ("box_another_machine", false),
        ),
        (CloudBoxError::LostItsLabel, ("box_lost_its_label", false)),
        (
            CloudBoxError::SetupFailed("x".into()),
            ("box_bootstrap_failed", false),
        ),
        (
            CloudBoxError::RecordUnavailable("x".into()),
            ("unavailable", false),
        ),
        (
            CloudBoxError::AuditDeliveryFailed {
                operation: Some(Box::new(CloudBoxError::InUse)),
                audit: "disk full".into(),
            },
            ("unavailable", false),
        ),
        (
            machine(MachineError::InvalidInput),
            ("box_not_offered", true),
        ),
        (
            machine(MachineError::NotOffered(Need::Connections)),
            ("box_not_offered", true),
        ),
        (
            machine(MachineError::NotRunning),
            ("box_not_running", false),
        ),
        (machine(MachineError::Held), ("box_held", false)),
        (machine(MachineError::MoveEnded), ("box_held", false)),
        (
            machine(MachineError::Unauthorized),
            ("box_sign_in_refused", false),
        ),
        (machine(MachineError::Funds), ("box_no_funds", false)),
        (
            machine(MachineError::EnvironmentUnavailable),
            ("box_account_not_ready", false),
        ),
        (
            machine(MachineError::Ambiguous),
            ("box_several_machines", false),
        ),
        (
            rejected(RefusalCause::Pending),
            ("box_still_being_set_up", false),
        ),
        (
            rejected(RefusalCause::WrongImage),
            ("box_admission_refused", false),
        ),
        (machine(MachineError::Missing), ("box_machine_gone", false)),
        (
            machine(MachineError::KeyRetired),
            ("box_being_removed", false),
        ),
        (machine(MachineError::Records), ("unavailable", false)),
        (
            machine(MachineError::ProvisioningUncertain),
            ("box_no_clear_answer", false),
        ),
        (
            machine(MachineError::Timeout),
            ("box_no_clear_answer", false),
        ),
        (
            machine(MachineError::Provider),
            ("box_no_clear_answer", false),
        ),
        (
            machine(MachineError::KeyTaken),
            ("box_no_clear_answer", false),
        ),
        (
            machine(MachineError::TooLarge),
            ("box_no_clear_answer", false),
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
        if answered == ("busy", false) {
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
        (told_by::<BoxesListError>(), &["unavailable"]),
        (
            told_by::<BoxesCreateError>(),
            &[
                "box_account_not_ready",
                "box_admission_refused",
                "box_exists",
                "box_another_machine",
                "box_being_removed",
                "box_bootstrap_failed",
                "box_held",
                "box_image_missing",
                "box_lost_its_label",
                "box_machine_gone",
                "box_no_clear_answer",
                "box_no_funds",
                "box_not_active",
                "box_not_found",
                "box_not_offered",
                "box_not_running",
                "box_on_another_account",
                "box_several_machines",
                "box_sign_in_refused",
                "box_still_being_set_up",
                "box_stopping",
                "unavailable",
                "box_provider_not_connected",
                "vault_locked",
            ],
        ),
        (
            told_by::<BoxesEnsureError>(),
            &[
                "box_account_not_ready",
                "box_admission_refused",
                "box_another_machine",
                "box_being_removed",
                "box_bootstrap_failed",
                "box_held",
                "box_image_missing",
                "box_lost_its_label",
                "box_machine_gone",
                "box_no_clear_answer",
                "box_no_funds",
                "box_not_active",
                "box_not_offered",
                "box_not_running",
                "box_on_another_account",
                "box_several_machines",
                "box_sign_in_refused",
                "box_still_being_set_up",
                "box_stopping",
                "unavailable",
                "box_provider_not_connected",
                "vault_locked",
            ],
        ),
        (
            told_by::<BoxesWakeError>(),
            &[
                "box_account_not_ready",
                "box_admission_refused",
                "box_another_machine",
                "box_being_removed",
                "box_bootstrap_failed",
                "box_held",
                "box_lost_its_label",
                "box_machine_gone",
                "box_no_clear_answer",
                "box_no_funds",
                "box_not_active",
                "box_not_found",
                "box_not_offered",
                "box_not_running",
                "box_on_another_account",
                "box_several_machines",
                "box_sign_in_refused",
                "box_still_being_set_up",
                "box_stopping",
                "unavailable",
                "box_provider_not_connected",
                "vault_locked",
            ],
        ),
        (
            told_by::<BoxesSleepError>(),
            &[
                "box_account_not_ready",
                "box_active_work",
                "box_being_removed",
                "box_bootstrap_failed",
                "box_held",
                "box_machine_gone",
                "box_no_clear_answer",
                "box_no_funds",
                "box_not_active",
                "box_not_found",
                "box_not_offered",
                "box_not_running",
                "box_on_another_account",
                "box_several_machines",
                "box_sign_in_refused",
                "box_still_running",
                "box_stopping",
                "unavailable",
                "box_provider_not_connected",
                "vault_locked",
            ],
        ),
        (
            told_by::<BoxesRenameError>(),
            &["box_being_removed", "box_not_found", "unavailable"],
        ),
        (
            told_by::<BoxesDeleteError>(),
            &[
                "box_account_not_ready",
                "box_being_removed",
                "box_held",
                "box_in_use",
                "box_machine_gone",
                "box_no_clear_answer",
                "box_no_funds",
                "box_not_active",
                "box_not_found",
                "box_not_offered",
                "box_on_another_account",
                "box_several_machines",
                "box_sign_in_refused",
                "unavailable",
                "box_provider_not_connected",
                "vault_locked",
            ],
        ),
        (
            told_by::<BoxesRemoveError>(),
            &[
                "box_account_not_ready",
                "box_held",
                "box_in_use",
                "box_no_clear_answer",
                "box_no_funds",
                "box_not_active",
                "box_not_found",
                "box_not_offered",
                "box_on_this_account",
                "box_sign_in_refused",
                "unavailable",
                "vault_locked",
            ],
        ),
    ];
    for (answered, listed) in methods {
        assert_eq!(answered, listed);
    }
}
