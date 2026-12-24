//! Product WebSocket dispatcher for persistent cloud gateway VM orchestration

#[cfg(unix)]
use super::socket::{bounded_success, success};
use super::{socket::failure, state::ProductRouteState};
use nessa_auth::application::session::AuthenticatedSession;
#[cfg(unix)]
use nessa_contract_machines::shapes::{
    Cloud as WireCloud, CloudBoxCreateParams, CloudBoxCreateResult, CloudBoxDeleteResult,
    CloudBoxEnsureParams, CloudBoxIdParams, CloudBoxRenameParams, CloudBoxResult,
    CloudBoxState as WireCloudBoxState, CloudBoxSummary as WireCloudBoxSummary, CloudBoxWakeResult,
    CloudBoxesListResult,
};
use nessa_contract_machines::shapes::{
    CloudBoxRefusedFor, CloudBoxRemoveParams, CloudBoxRemoveResult, CloudMachine,
};
#[cfg(unix)]
use nessa_gateway_machines::workspaces::domain::{
    Cloud, CloudBoxEnrollment, CloudBoxError, CloudBoxId, CloudBoxList, CloudBoxName,
    CloudBoxState, CloudBoxSummary, RefusedFor,
};
#[cfg(unix)]
use nessa_product_values::Applied;
#[cfg(unix)]
use nessa_protocol::protocol::ResponseFrame;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
#[cfg(unix)]
use workspace_sdk::domain::machines::{MachineError, RefusalCause};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    #[cfg(not(unix))]
    {
        let _ = (state, session);
        failure(&frame.id, "cloud_not_configured")
    }
    #[cfg(unix)]
    {
        let Some(service) = &state.machines.cloud_boxes else {
            return failure(&frame.id, "cloud_not_configured");
        };
        let initiator = session.context().principal_id().as_str().to_owned();
        let empty = frame.params.is_null() || frame.params == serde_json::json!({});

        match frame.method.as_str() {
            "cloud.boxes.list" if empty => match service.list().await {
                Ok(list) => bounded_success(&frame.id, &wire_list(list)),
                Err(error) => refused(&frame.id, &error),
            },
            "cloud.boxes.create" => {
                let Ok(params) = serde_json::from_value::<CloudBoxCreateParams>(frame.params)
                else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(name) = CloudBoxName::new(params.name) else {
                    return failure(&frame.id, "invalid_request");
                };
                // The caller names the box, so asking again after a lost
                // answer resumes the same creation instead of making a second VM.
                let Ok(box_id) = CloudBoxId::parse(&params.box_id) else {
                    return failure(&frame.id, "invalid_request");
                };
                let cloud = from_wire_cloud(params.cloud);
                match service.create(box_id, name, cloud, &initiator).await {
                    Ok(enrolled) => success(&frame.id, &wire_enrollment(enrolled)),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            "cloud.boxes.ensure" => {
                let Ok(params) = serde_json::from_value::<CloudBoxEnsureParams>(frame.params)
                else {
                    return failure(&frame.id, "invalid_request");
                };
                match service
                    .ensure(from_wire_cloud(params.cloud), &initiator)
                    .await
                {
                    Ok(enrolled) => success(&frame.id, &wire_enrollment(enrolled)),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            "cloud.boxes.wake" => {
                let Ok(params) = serde_json::from_value::<CloudBoxIdParams>(frame.params) else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(box_id) = CloudBoxId::parse(&params.box_id) else {
                    return failure(&frame.id, "invalid_request");
                };
                match service.wake(&box_id, &initiator).await {
                    Ok(endpoint) => success(
                        &frame.id,
                        &CloudBoxWakeResult {
                            box_id: box_id.as_str().to_owned(),
                            url: endpoint.url.as_str().to_owned(),
                        },
                    ),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            "cloud.boxes.sleep" => {
                let Ok(params) = serde_json::from_value::<CloudBoxIdParams>(frame.params) else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(box_id) = CloudBoxId::parse(&params.box_id) else {
                    return failure(&frame.id, "invalid_request");
                };
                match service.sleep(&box_id, &initiator).await {
                    Ok(summary) => success(
                        &frame.id,
                        &CloudBoxResult {
                            cloud_box: wire_summary(summary),
                        },
                    ),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            "cloud.boxes.rename" => {
                let Ok(params) = serde_json::from_value::<CloudBoxRenameParams>(frame.params)
                else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(box_id) = CloudBoxId::parse(&params.box_id) else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(name) = CloudBoxName::new(params.name) else {
                    return failure(&frame.id, "invalid_request");
                };
                match service.rename(&box_id, name, &initiator).await {
                    Ok(summary) => success(
                        &frame.id,
                        &CloudBoxResult {
                            cloud_box: wire_summary(summary),
                        },
                    ),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            "cloud.boxes.delete" => {
                let Ok(params) = serde_json::from_value::<CloudBoxIdParams>(frame.params) else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(box_id) = CloudBoxId::parse(&params.box_id) else {
                    return failure(&frame.id, "invalid_request");
                };
                match service.delete(&box_id, &initiator).await {
                    Ok(deleted) => success(
                        &frame.id,
                        &CloudBoxDeleteResult {
                            box_id: box_id.as_str().to_owned(),
                            deleted,
                        },
                    ),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            "cloud.boxes.remove" => {
                let Ok(params) = serde_json::from_value::<CloudBoxRemoveParams>(frame.params)
                else {
                    return failure(&frame.id, "invalid_request");
                };
                let Ok(box_id) = CloudBoxId::parse(&params.box_id) else {
                    return failure(&frame.id, "invalid_request");
                };
                match service
                    .take_off_the_list(&box_id, &params.request_id, &initiator)
                    .await
                {
                    Ok(()) => success(
                        &frame.id,
                        &CloudBoxRemoveResult {
                            request_id: params.request_id,
                            box_id: box_id.as_str().to_owned(),
                        },
                    ),
                    Err(error) => refused(&frame.id, &error),
                }
            }
            _ => failure(&frame.id, "invalid_request"),
        }
    }
}

#[cfg(unix)]
fn from_wire_cloud(cloud: WireCloud) -> Cloud {
    match cloud {
        WireCloud::Boat => Cloud::Boat,
        WireCloud::Agent37 => Cloud::Agent37,
    }
}

#[cfg(unix)]
fn to_wire_cloud(cloud: Cloud) -> WireCloud {
    match cloud {
        Cloud::Boat => WireCloud::Boat,
        Cloud::Agent37 => WireCloud::Agent37,
    }
}

#[cfg(unix)]
fn to_wire_state(state: CloudBoxState) -> WireCloudBoxState {
    match state {
        CloudBoxState::Asking => WireCloudBoxState::Asking,
        CloudBoxState::SettingUp => WireCloudBoxState::SettingUp,
        CloudBoxState::Running => WireCloudBoxState::Running,
        CloudBoxState::Stopping => WireCloudBoxState::Stopping,
        CloudBoxState::Sleeping => WireCloudBoxState::Sleeping,
        CloudBoxState::Refused => WireCloudBoxState::Refused,
        CloudBoxState::Removing | CloudBoxState::Removed => WireCloudBoxState::Removing,
        CloudBoxState::Failed => WireCloudBoxState::Failed,
    }
}

#[cfg(unix)]
fn wire_list(list: CloudBoxList) -> CloudBoxesListResult {
    let clouds = |clouds: Vec<Cloud>| clouds.into_iter().map(to_wire_cloud).collect();
    CloudBoxesListResult {
        complete: true,
        boxes: list.boxes.into_iter().map(wire_summary).collect(),
        other_machines: list
            .others
            .into_iter()
            .map(|other| CloudMachine {
                cloud: to_wire_cloud(other.cloud),
                id: other.id,
            })
            .collect(),
        unread: clouds(list.unread),
    }
}

#[cfg(unix)]
fn wire_enrollment(enrolled: CloudBoxEnrollment) -> CloudBoxCreateResult {
    CloudBoxCreateResult {
        cloud_box: wire_summary(enrolled.summary),
        credential: enrolled.credential.as_str().to_owned(),
    }
}

#[cfg(unix)]
fn wire_summary(summary: CloudBoxSummary) -> WireCloudBoxSummary {
    WireCloudBoxSummary {
        box_id: summary.box_id.as_str().to_owned(),
        name: summary.name.as_str().to_owned(),
        cloud: to_wire_cloud(summary.cloud),
        machine: summary.machine,
        url: summary.url.map(|url| url.as_str().to_owned()),
        state: to_wire_state(summary.state),
        may_run: summary.may_run,
        refused_for: summary.refused_for.map(|why| match why {
            RefusedFor::Gone => CloudBoxRefusedFor::Gone,
            RefusedFor::AnotherMachine => CloudBoxRefusedFor::AnotherMachine,
            RefusedFor::NotAsAgreed => CloudBoxRefusedFor::NotAsAgreed,
            RefusedFor::LostItsLabel => CloudBoxRefusedFor::LostItsLabel,
        }),
        extra_machines: summary.extra_machines,
        lost_its_label: summary.lost_its_label,
        on_another_account: summary.on_another_account,
        created_at_ms: summary.created_at_ms,
        updated_at_ms: summary.updated_at_ms,
    }
}

#[cfg(unix)]
fn refused(request_id: &str, error: &CloudBoxError) -> OutgoingMessage {
    let applied = if error.changed_nothing() {
        Applied::No
    } else {
        Applied::Unknown
    };
    let code = code(error);
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, code).applied(applied))
}

#[cfg(unix)]
fn code(error: &CloudBoxError) -> &'static str {
    match error {
        CloudBoxError::InvalidName | CloudBoxError::InvalidId | CloudBoxError::InvalidUrl => {
            "invalid_request"
        }
        CloudBoxError::VaultLocked => "vault_locked",
        CloudBoxError::AccountDisconnected => "cloud_not_configured",
        CloudBoxError::OnAnotherAccount => "cloud_box_on_another_account",
        CloudBoxError::OnThisAccount => "cloud_box_on_this_account",
        CloudBoxError::NotFound => "cloud_box_not_found",
        CloudBoxError::AlreadyExists => "cloud_box_already_exists",
        CloudBoxError::NotActive => "cloud_box_not_active",
        CloudBoxError::BeingRemoved => "cloud_box_being_removed",
        CloudBoxError::ActiveWorkInFlight => "cloud_box_active_work",
        CloudBoxError::InUse => "cloud_box_in_use",
        CloudBoxError::StopUnsettled => "cloud_box_stopping",
        CloudBoxError::StillRunning => "cloud_box_still_running",
        CloudBoxError::ImageMissing => "cloud_box_image_missing",
        CloudBoxError::MachineGone => "cloud_box_machine_gone",
        CloudBoxError::AnotherMachine => "cloud_box_another_machine",
        CloudBoxError::LostItsLabel => "cloud_box_lost_its_label",
        CloudBoxError::Machine(error) => machine_code(error),
        CloudBoxError::SetupFailed(_) => "cloud_box_bootstrap_failed",
        CloudBoxError::RecordUnavailable(_) | CloudBoxError::AuditDeliveryFailed { .. } => {
            "cloud_box_storage_unavailable"
        }
    }
}

#[cfg(unix)]
fn machine_code(error: &MachineError) -> &'static str {
    match error {
        MachineError::InvalidInput | MachineError::NotOffered(_) => "cloud_box_not_offered",
        MachineError::NotRunning => "cloud_box_not_running",
        MachineError::Held | MachineError::MoveEnded => "cloud_box_held",
        MachineError::Unauthorized => "cloud_box_sign_in_refused",
        MachineError::Funds => "cloud_box_no_funds",
        MachineError::EnvironmentUnavailable => "cloud_box_account_not_ready",
        MachineError::Ambiguous => "cloud_box_several_machines",
        MachineError::AdmissionRejected(refused) if refused.cause == RefusalCause::Pending => {
            "cloud_box_still_being_set_up"
        }
        MachineError::AdmissionRejected(_) => "cloud_box_admission_refused",
        MachineError::Missing => "cloud_box_machine_gone",
        MachineError::KeyRetired => "cloud_box_being_removed",
        MachineError::Records => "cloud_box_storage_unavailable",
        _ => "cloud_box_no_clear_answer",
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use nessa_contract_machines::shapes::CloudBoxErrorCode;
    use workspace_sdk::domain::machines::{Need, Refused};

    fn rejected(cause: RefusalCause) -> CloudBoxError {
        let detail = "wrong_image";
        CloudBoxError::Machine(MachineError::AdmissionRejected(Refused { cause, detail }))
    }

    fn told(error: &CloudBoxError) -> (&'static str, bool) {
        let OutgoingMessage::Response(answer) = refused("1", error) else {
            panic!("response expected")
        };
        (code(error), answer.error.unwrap().applied == Applied::No)
    }

    #[test]
    fn spec_boxmachine_009_each_answer_of_a_cloud_has_a_code_and_says_what_changed() {
        let machine = CloudBoxError::Machine;
        for (error, expected) in [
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
        ] {
            assert_eq!(told(&error), expected, "{error:?}");
            let named = serde_json::from_value::<CloudBoxErrorCode>(serde_json::json!(expected.0));
            assert!(
                named.is_ok(),
                "{error:?}: the schema does not name {}",
                expected.0
            );
        }
    }
}
