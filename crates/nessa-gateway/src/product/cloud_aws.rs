use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_aws_setup::application::{
    Change, ChangeAction, Desk, DeskError, DeskView, Form, Press, StackError,
};
use nessa_aws_setup::domain::{Failure, Offer, Profile, ProfileKind, Step};
use nessa_contract_machines::methods::CloudAwsClose;
use nessa_contract_machines::shapes::{
    AwsChange, AwsChangeAction, AwsProfile, AwsProfileKind, AwsProfilesResult, AwsSetupBeginParams,
    AwsSetupCloseParams, AwsSetupErrorCode, AwsSetupGatewayParams, AwsSetupGatewayResult,
    AwsSetupOffer, AwsSetupPlanParams, AwsSetupPressParams, AwsSetupReadResult, AwsSetupResult,
    AwsSetupStep, AwsSetupTrouble, AwsSetupView,
};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::Method;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;

const LISTED_PROFILES: usize = 64;
const LISTED_CHANGES: usize = 256;

fn code(error: &DeskError) -> AwsSetupErrorCode {
    match error {
        DeskError::NoSetup => AwsSetupErrorCode::AwsSetupNotOpen,
        DeskError::Stale => AwsSetupErrorCode::AwsSetupMovedOn,
        DeskError::UnknownProfile => AwsSetupErrorCode::AwsProfileUnknown,
        DeskError::NoRegion => AwsSetupErrorCode::AwsRegionNeeded,
        DeskError::Trouble(StackError::Denied(_)) => AwsSetupErrorCode::AwsDenied,
        DeskError::Trouble(StackError::Unavailable(_)) => AwsSetupErrorCode::AwsUnavailable,
        DeskError::Trouble(StackError::Stuck(_)) => AwsSetupErrorCode::AwsStackStuck,
        DeskError::Unrecorded(_) => AwsSetupErrorCode::AwsAuditUnavailable,
    }
}

fn trouble(error: &StackError) -> AwsSetupTrouble {
    let (code, message) = match error {
        StackError::Denied(message) => (AwsSetupErrorCode::AwsDenied, message),
        StackError::Unavailable(message) => (AwsSetupErrorCode::AwsUnavailable, message),
        StackError::Stuck(message) => (AwsSetupErrorCode::AwsStackStuck, message),
    };
    AwsSetupTrouble {
        code: code.as_str().to_owned(),
        message: message.clone(),
    }
}

fn offer(offer: Offer) -> AwsSetupOffer {
    match offer {
        Offer::Create => AwsSetupOffer::Create,
        Offer::Update => AwsSetupOffer::Update,
    }
}

fn step(step: &Step) -> (AwsSetupStep, Option<AwsSetupOffer>) {
    match step {
        Step::Looking => (AwsSetupStep::Looking, None),
        Step::Refused => (AwsSetupStep::Foreign, None),
        Step::Offering(offered) => (AwsSetupStep::Offering, Some(offer(*offered))),
        Step::Planning(offered) => (AwsSetupStep::Planning, Some(offer(*offered))),
        Step::Shown { offer: offered, .. } => (AwsSetupStep::Shown, Some(offer(*offered))),
        Step::Executing { .. } => (AwsSetupStep::Executing, None),
        Step::Following { .. } => (AwsSetupStep::Following, None),
        Step::Protecting | Step::Repairing { .. } => (AwsSetupStep::Protecting, None),
        Step::Verifying => (AwsSetupStep::Verifying, None),
        Step::Removable => (AwsSetupStep::Removable, None),
        Step::Removing => (AwsSetupStep::Removing, None),
        Step::Ready => (AwsSetupStep::Ready, None),
        Step::Failed(Failure::Undone) => (AwsSetupStep::Undone, None),
        Step::Failed(Failure::NotServing) => (AwsSetupStep::NotServing, None),
    }
}

fn change(change: Change) -> AwsChange {
    AwsChange {
        action: match change.action {
            ChangeAction::Add => AwsChangeAction::Add,
            ChangeAction::Modify => AwsChangeAction::Modify,
            ChangeAction::Remove => AwsChangeAction::Remove,
        },
        logical_id: change.logical_id,
        kind: change.kind,
        replaces: change.replaces,
    }
}

fn view(desk: DeskView) -> AwsSetupView {
    let (step, offer) = step(&desk.view.step);
    AwsSetupView {
        setup: desk.setup,
        run: desk.view.run.get(),
        profile: desk.profile,
        region: desk.region,
        release: desk.release,
        step,
        offer,
        truncated: desk.view.changes.len() > LISTED_CHANGES,
        changes: desk
            .view
            .changes
            .into_iter()
            .take(LISTED_CHANGES)
            .map(change)
            .collect(),
        trouble: desk
            .view
            .unrecorded
            .map(|message| AwsSetupTrouble {
                code: AwsSetupErrorCode::AwsAuditUnavailable.as_str().to_owned(),
                message,
            })
            .or_else(|| desk.view.trouble.as_ref().map(trouble)),
    }
}

fn profile(profile: Profile) -> AwsProfile {
    AwsProfile {
        name: profile.name,
        region: profile.region,
        kind: match profile.kind {
            ProfileKind::Keys => AwsProfileKind::Keys,
            ProfileKind::SingleSignOn => AwsProfileKind::SingleSignOn,
            ProfileKind::AssumedRole => AwsProfileKind::AssumedRole,
            ProfileKind::Process => AwsProfileKind::Process,
            ProfileKind::Other => AwsProfileKind::Other,
        },
    }
}

fn answer(id: &str, result: Result<DeskView, DeskError>) -> OutgoingMessage {
    match result {
        Ok(desk) => success(id, &AwsSetupResult { setup: view(desk) }),
        Err(error) => failure(id, code(&error).as_str()),
    }
}

fn read<T: DeserializeOwned>(frame: &RequestFrame) -> Option<T> {
    serde_json::from_value(frame.params.clone()).ok()
}

fn pressed(desk: &Desk, frame: &RequestFrame, press: Press, by: &str) -> OutgoingMessage {
    match read::<AwsSetupPressParams>(frame) {
        Some(params) => answer(&frame.id, desk.press(params.setup, params.run, press, by)),
        None => failure(&frame.id, AwsSetupErrorCode::InvalidRequest.as_str()),
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(desk) = &state.machines.cloud_aws else {
        return failure(&frame.id, AwsSetupErrorCode::AwsSetupUnavailable.as_str());
    };
    let by = session.context().principal_id().as_str();
    let invalid = || failure(&frame.id, AwsSetupErrorCode::InvalidRequest.as_str());
    let empty = frame.params.is_null() || frame.params == serde_json::json!({});
    match frame.method.as_str() {
        "cloud.aws.profiles" if empty => {
            let found = desk.profiles().await;
            success(
                &frame.id,
                &AwsProfilesResult {
                    truncated: found.len() > LISTED_PROFILES,
                    profiles: found
                        .into_iter()
                        .take(LISTED_PROFILES)
                        .map(profile)
                        .collect(),
                },
            )
        }
        "cloud.aws.read" if empty => success(
            &frame.id,
            &AwsSetupReadResult {
                setup: desk.read().map(view),
            },
        ),
        "cloud.aws.begin" => match read::<AwsSetupBeginParams>(&frame) {
            Some(params) => answer(
                &frame.id,
                desk.begin(&params.profile, params.region.as_deref(), by)
                    .await,
            ),
            None => invalid(),
        },
        "cloud.aws.plan" => match read::<AwsSetupPlanParams>(&frame) {
            Some(params) => {
                let form = params.form.map(|form| Form {
                    gateway_address: form.gateway_address,
                    admin_email: form.admin_email,
                });
                answer(
                    &frame.id,
                    desk.press(params.setup, params.run, Press::Plan(form), by),
                )
            }
            None => invalid(),
        },
        "cloud.aws.back" => pressed(desk, &frame, Press::Back, by),
        "cloud.aws.approve" => pressed(desk, &frame, Press::Approve, by),
        "cloud.aws.remove" => pressed(desk, &frame, Press::Remove, by),
        "cloud.aws.again" => pressed(desk, &frame, Press::Again, by),
        "cloud.aws.close" => match read::<AwsSetupCloseParams>(&frame) {
            Some(params) => match desk.close(params.setup, by) {
                Ok(()) => {
                    let closed: <CloudAwsClose as Method>::Answer = EmptyResult {};
                    success(&frame.id, &closed)
                }
                Err(error) => failure(&frame.id, code(&error).as_str()),
            },
            None => invalid(),
        },
        "cloud.aws.gateway" => match read::<AwsSetupGatewayParams>(&frame) {
            Some(params) => match desk.served(params.setup).await {
                Ok(served) => success(
                    &frame.id,
                    &AwsSetupGatewayResult {
                        recorded: served.as_ref().is_some_and(|served| served.recorded),
                        point_at: served.as_ref().and_then(|served| served.address.clone()),
                        origin: served.map(|served| served.origin),
                    },
                ),
                Err(error) => failure(&frame.id, code(&error).as_str()),
            },
            None => invalid(),
        },
        _ => invalid(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_is_a_code_the_protocol_names() {
        let because = || "why".to_owned();
        for error in [
            DeskError::NoSetup,
            DeskError::Stale,
            DeskError::UnknownProfile,
            DeskError::NoRegion,
            DeskError::Trouble(StackError::Denied(because())),
            DeskError::Trouble(StackError::Unavailable(because())),
            DeskError::Trouble(StackError::Stuck(because())),
            DeskError::Unrecorded(because()),
        ] {
            assert_eq!(code(&error).as_str(), error.code(), "{error:?}");
            if let DeskError::Trouble(stack) = &error {
                assert_eq!(trouble(stack).code, stack.code());
            }
        }
    }
}
