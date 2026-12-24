use std::sync::Arc;

use async_trait::async_trait;
use nessa_aws_setup::application::{
    Change, ChangeAction, Desk, DeskError, DeskView, Form, Press, StackError,
};
use nessa_aws_setup::domain::{Failure, Offer, Profile, ProfileKind, Step};
use nessa_contract_machines::methods::{
    CloudAwsAgain, CloudAwsApprove, CloudAwsBack, CloudAwsBegin, CloudAwsClose, CloudAwsGateway,
    CloudAwsPlan, CloudAwsProfiles, CloudAwsRead, CloudAwsRemove,
};
use nessa_contract_machines::methods::{
    CloudAwsAgainError, CloudAwsApproveError, CloudAwsBackError, CloudAwsBeginError,
    CloudAwsCloseError, CloudAwsGatewayError, CloudAwsPlanError, CloudAwsProfilesError,
    CloudAwsReadError, CloudAwsRemoveError,
};
use nessa_contract_machines::shapes::{
    AwsChange, AwsChangeAction, AwsProfile, AwsProfileKind, AwsProfilesResult, AwsSetupBeginParams,
    AwsSetupCloseParams, AwsSetupErrorCode, AwsSetupGatewayParams, AwsSetupGatewayResult,
    AwsSetupOffer, AwsSetupPlanParams, AwsSetupPressParams, AwsSetupReadResult, AwsSetupResult,
    AwsSetupStep, AwsSetupTrouble, AwsSetupView,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};

const LISTED_PROFILES: usize = 64;
const LISTED_CHANGES: usize = 256;

pub struct TeamSetupArea {
    pub desk: Option<Arc<Desk>>,
}

impl TeamSetupArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<CloudAwsProfiles, _>(&area)
            .on::<CloudAwsBegin, _>(&area)
            .on::<CloudAwsRead, _>(&area)
            .on::<CloudAwsPlan, _>(&area)
            .on::<CloudAwsBack, _>(&area)
            .on::<CloudAwsApprove, _>(&area)
            .on::<CloudAwsRemove, _>(&area)
            .on::<CloudAwsAgain, _>(&area)
            .on::<CloudAwsClose, _>(&area)
            .on::<CloudAwsGateway, _>(&area)
    }

    fn desk(&self) -> Result<&Desk, NotOffered> {
        self.desk.as_deref().ok_or(NotOffered)
    }
}

struct NotOffered;

macro_rules! not_offered {
    ($($error:ident)*) => {$(
        impl From<NotOffered> for Refused<$error> {
            fn from(_: NotOffered) -> Self {
                Self::Because($error::AwsSetupUnavailable)
            }
        }
    )*};
}

not_offered! {
    CloudAwsProfilesError CloudAwsBeginError CloudAwsReadError CloudAwsPlanError CloudAwsBackError
    CloudAwsApproveError CloudAwsRemoveError CloudAwsAgainError CloudAwsCloseError
    CloudAwsGatewayError
}

fn never<E>() -> Refused<E> {
    Refused::UnknownShared(SharedRefusal::Unavailable)
}

fn not_begun(error: DeskError) -> Refused<CloudAwsBeginError> {
    match error {
        DeskError::UnknownProfile => Refused::Because(CloudAwsBeginError::AwsProfileUnknown),
        DeskError::NoRegion => Refused::Because(CloudAwsBeginError::AwsRegionNeeded),
        DeskError::Trouble(StackError::Denied(_)) => {
            Refused::Because(CloudAwsBeginError::AwsDenied)
        }
        DeskError::Trouble(StackError::Unavailable(_)) => {
            Refused::Because(CloudAwsBeginError::AwsUnavailable)
        }
        DeskError::Trouble(StackError::Stuck(_)) => {
            Refused::Because(CloudAwsBeginError::AwsStackStuck)
        }
        DeskError::Unrecorded(_) => Refused::Unknown(CloudAwsBeginError::AwsAuditUnavailable),
        DeskError::NoSetup | DeskError::Stale => never(),
    }
}

fn not_closed(error: DeskError) -> Refused<CloudAwsCloseError> {
    match error {
        DeskError::Unrecorded(_) => Refused::Unknown(CloudAwsCloseError::AwsAuditUnavailable),
        DeskError::UnknownProfile
        | DeskError::NoRegion
        | DeskError::NoSetup
        | DeskError::Stale
        | DeskError::Trouble(_) => never(),
    }
}

fn not_told(error: DeskError) -> Refused<CloudAwsGatewayError> {
    match error {
        DeskError::NoSetup => Refused::Because(CloudAwsGatewayError::AwsSetupNotOpen),
        DeskError::Stale => Refused::Because(CloudAwsGatewayError::AwsSetupMovedOn),
        DeskError::Trouble(StackError::Denied(_)) => {
            Refused::Because(CloudAwsGatewayError::AwsDenied)
        }
        DeskError::Trouble(StackError::Unavailable(_)) => {
            Refused::Because(CloudAwsGatewayError::AwsUnavailable)
        }
        DeskError::Trouble(StackError::Stuck(_)) => {
            Refused::Because(CloudAwsGatewayError::AwsStackStuck)
        }
        DeskError::UnknownProfile | DeskError::NoRegion | DeskError::Unrecorded(_) => never(),
    }
}

macro_rules! not_pressed {
    ($error:ident) => {
        |error| match error {
            DeskError::NoSetup => Refused::Because($error::AwsSetupNotOpen),
            DeskError::Stale => Refused::Because($error::AwsSetupMovedOn),
            DeskError::UnknownProfile
            | DeskError::NoRegion
            | DeskError::Unrecorded(_)
            | DeskError::Trouble(_) => never(),
        }
    };
}

#[async_trait]
impl Handle<CloudAwsPlan> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPlanParams,
    ) -> Result<AwsSetupResult, Refused<CloudAwsPlanError>> {
        let form = params.form.map(|form| Form {
            gateway_address: form.gateway_address,
            admin_email: form.admin_email,
        });
        let seen = AwsSetupPressParams {
            setup: params.setup,
            run: params.run,
        };
        let pressed = pressed(self.desk()?, caller, &seen, Press::Plan(form));
        pressed.map_err(not_pressed!(CloudAwsPlanError))
    }
}

#[async_trait]
impl Handle<CloudAwsBack> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<CloudAwsBackError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Back);
        pressed.map_err(not_pressed!(CloudAwsBackError))
    }
}

#[async_trait]
impl Handle<CloudAwsApprove> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<CloudAwsApproveError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Approve);
        pressed.map_err(not_pressed!(CloudAwsApproveError))
    }
}

#[async_trait]
impl Handle<CloudAwsRemove> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<CloudAwsRemoveError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Remove);
        pressed.map_err(not_pressed!(CloudAwsRemoveError))
    }
}

#[async_trait]
impl Handle<CloudAwsAgain> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<CloudAwsAgainError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Again);
        pressed.map_err(not_pressed!(CloudAwsAgainError))
    }
}

#[async_trait]
impl Handle<CloudAwsProfiles> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AwsProfilesResult, Refused<CloudAwsProfilesError>> {
        let found = self.desk()?.profiles().await;
        Ok(AwsProfilesResult {
            truncated: found.len() > LISTED_PROFILES,
            profiles: found
                .into_iter()
                .take(LISTED_PROFILES)
                .map(profile)
                .collect(),
        })
    }
}

#[async_trait]
impl Handle<CloudAwsRead> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AwsSetupReadResult, Refused<CloudAwsReadError>> {
        Ok(AwsSetupReadResult {
            setup: self.desk()?.read().map(view),
        })
    }
}

#[async_trait]
impl Handle<CloudAwsBegin> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupBeginParams,
    ) -> Result<AwsSetupResult, Refused<CloudAwsBeginError>> {
        let by = caller.principal().as_str();
        let begun = self
            .desk()?
            .begin(&params.profile, params.region.as_deref(), by)
            .await;
        begun.map(result).map_err(not_begun)
    }
}

#[async_trait]
impl Handle<CloudAwsClose> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupCloseParams,
    ) -> Result<EmptyResult, Refused<CloudAwsCloseError>> {
        let closed = self
            .desk()?
            .close(params.setup, caller.principal().as_str());
        closed.map(|()| EmptyResult {}).map_err(not_closed)
    }
}

#[async_trait]
impl Handle<CloudAwsGateway> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        params: AwsSetupGatewayParams,
    ) -> Result<AwsSetupGatewayResult, Refused<CloudAwsGatewayError>> {
        let served = self.desk()?.served(params.setup).await.map_err(not_told)?;
        Ok(AwsSetupGatewayResult {
            recorded: served.as_ref().is_some_and(|served| served.recorded),
            point_at: served.as_ref().and_then(|served| served.address.clone()),
            origin: served.map(|served| served.origin),
        })
    }
}

fn pressed(
    desk: &Desk,
    caller: &Caller,
    seen: &AwsSetupPressParams,
    press: Press,
) -> Result<AwsSetupResult, DeskError> {
    let by = caller.principal().as_str();
    desk.press(seen.setup, seen.run, press, by).map(result)
}

fn result(desk: DeskView) -> AwsSetupResult {
    AwsSetupResult { setup: view(desk) }
}

fn trouble(error: &StackError) -> AwsSetupTrouble {
    let (StackError::Denied(message)
    | StackError::Unavailable(message)
    | StackError::Stuck(message)) = error;
    AwsSetupTrouble {
        code: error.code().to_owned(),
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
