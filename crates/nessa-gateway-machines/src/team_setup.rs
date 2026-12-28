use std::sync::Arc;

use async_trait::async_trait;
use nessa_aws_setup::application::{
    Change, ChangeAction, Desk, DeskError, DeskView, Form, Press, SignInTyped, Sizes, StackError,
};
use nessa_aws_setup::domain::{
    Failure, Made, MadeState, Offer, Profile, ProfileKind, SignedIn, Step, REGIONS,
};
use nessa_contract_machines::methods::{
    AwsSetupApprove, AwsSetupBegin, AwsSetupClose, AwsSetupDelete, AwsSetupGet, AwsSetupGetGateway,
    AwsSetupGetTemplate, AwsSetupGoBack, AwsSetupListProfiles, AwsSetupPlan, AwsSetupRetry,
};
use nessa_contract_machines::methods::{
    AwsSetupApproveError, AwsSetupBeginError, AwsSetupCloseError, AwsSetupDeleteError,
    AwsSetupGetError, AwsSetupGetGatewayError, AwsSetupGetTemplateError, AwsSetupGoBackError,
    AwsSetupListProfilesError, AwsSetupPlanError, AwsSetupRetryError,
};
use nessa_contract_machines::shapes::{
    AwsChange, AwsChangeAction, AwsMade, AwsMadeState, AwsProfile, AwsProfileKind, AwsRegion,
    AwsSetupBeginParams, AwsSetupCloseParams, AwsSetupErrorCode, AwsSetupForm,
    AwsSetupGetGatewayParams, AwsSetupGetGatewayResult, AwsSetupGetResult,
    AwsSetupGetTemplateParams, AwsSetupGetTemplateResult, AwsSetupListProfilesResult,
    AwsSetupOffer, AwsSetupPlanParams, AwsSetupPressParams, AwsSetupResult, AwsSetupSignIn,
    AwsSetupSizes, AwsSetupStep, AwsSetupTrouble, AwsSetupView,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};

const LISTED_PROFILES: usize = 64;
const LISTED_CHANGES: usize = 256;
const LISTED_MADE: usize = 256;

pub struct TeamSetupArea {
    pub desk: Option<Arc<Desk>>,
}

impl TeamSetupArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AwsSetupListProfiles, _>(&area)
            .on::<AwsSetupBegin, _>(&area)
            .on::<AwsSetupGet, _>(&area)
            .on::<AwsSetupPlan, _>(&area)
            .on::<AwsSetupGoBack, _>(&area)
            .on::<AwsSetupApprove, _>(&area)
            .on::<AwsSetupDelete, _>(&area)
            .on::<AwsSetupRetry, _>(&area)
            .on::<AwsSetupClose, _>(&area)
            .on::<AwsSetupGetGateway, _>(&area)
            .on::<AwsSetupGetTemplate, _>(&area)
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
                Refused::Shared(SharedRefusal::NotSupported)
            }
        }
    )*};
}

not_offered! {
    AwsSetupListProfilesError AwsSetupBeginError AwsSetupGetError AwsSetupPlanError AwsSetupGoBackError
    AwsSetupApproveError AwsSetupDeleteError AwsSetupRetryError AwsSetupCloseError
    AwsSetupGetGatewayError AwsSetupGetTemplateError
}

fn never<E>() -> Refused<E> {
    Refused::UnknownShared(SharedRefusal::Unavailable)
}

fn not_begun(error: DeskError) -> Refused<AwsSetupBeginError> {
    match error {
        DeskError::UnknownProfile => Refused::Because(AwsSetupBeginError::AwsProfileUnknown),
        DeskError::NoRegion => Refused::Because(AwsSetupBeginError::AwsRegionNeeded),
        DeskError::Trouble(StackError::SignedOut(_)) => {
            Refused::Because(AwsSetupBeginError::AwsSignedOut)
        }
        DeskError::Trouble(StackError::Denied(_)) => {
            Refused::Because(AwsSetupBeginError::AwsDenied)
        }
        DeskError::Trouble(StackError::Unavailable(_)) => {
            Refused::Because(AwsSetupBeginError::AwsUnavailable)
        }
        DeskError::Trouble(StackError::Stuck(_)) => {
            Refused::Because(AwsSetupBeginError::AwsStackStuck)
        }
        DeskError::Unrecorded(_) => Refused::Unknown(AwsSetupBeginError::AuditUnavailable),
        DeskError::NoSetup | DeskError::Stale => never(),
    }
}

fn not_closed(error: DeskError) -> Refused<AwsSetupCloseError> {
    match error {
        DeskError::Unrecorded(_) => Refused::Unknown(AwsSetupCloseError::AuditUnavailable),
        DeskError::UnknownProfile
        | DeskError::NoRegion
        | DeskError::NoSetup
        | DeskError::Stale
        | DeskError::Trouble(_) => never(),
    }
}

fn not_told(error: DeskError) -> Refused<AwsSetupGetGatewayError> {
    match error {
        DeskError::NoSetup => Refused::Because(AwsSetupGetGatewayError::AwsSetupNotOpen),
        DeskError::Stale => Refused::Because(AwsSetupGetGatewayError::AwsSetupMovedOn),
        DeskError::Trouble(StackError::Denied(_)) => {
            Refused::Because(AwsSetupGetGatewayError::AwsDenied)
        }
        DeskError::Trouble(StackError::SignedOut(_) | StackError::Unavailable(_)) => {
            Refused::Because(AwsSetupGetGatewayError::AwsUnavailable)
        }
        DeskError::Trouble(StackError::Stuck(_)) => {
            Refused::Because(AwsSetupGetGatewayError::AwsStackStuck)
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
impl Handle<AwsSetupPlan> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPlanParams,
    ) -> Result<AwsSetupResult, Refused<AwsSetupPlanError>> {
        let form = params.form.map(|form| Form {
            gateway_address: form.gateway_address,
            admin_email: form.admin_email,
            sizes: sizes(form.sizes),
            sign_in: form.sign_in.map(|sign_in| SignInTyped {
                issuer: sign_in.issuer,
                client_id: sign_in.client_id,
                enterprise_name: sign_in.enterprise_name,
            }),
        });
        let seen = AwsSetupPressParams {
            setup: params.setup,
            run: params.run,
        };
        let pressed = pressed(self.desk()?, caller, &seen, Press::Plan(form));
        pressed.map_err(not_pressed!(AwsSetupPlanError))
    }
}

#[async_trait]
impl Handle<AwsSetupGoBack> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<AwsSetupGoBackError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Back);
        pressed.map_err(not_pressed!(AwsSetupGoBackError))
    }
}

#[async_trait]
impl Handle<AwsSetupApprove> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<AwsSetupApproveError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Approve);
        pressed.map_err(not_pressed!(AwsSetupApproveError))
    }
}

#[async_trait]
impl Handle<AwsSetupDelete> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<AwsSetupDeleteError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Remove);
        pressed.map_err(not_pressed!(AwsSetupDeleteError))
    }
}

#[async_trait]
impl Handle<AwsSetupRetry> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupPressParams,
    ) -> Result<AwsSetupResult, Refused<AwsSetupRetryError>> {
        let pressed = pressed(self.desk()?, caller, &params, Press::Again);
        pressed.map_err(not_pressed!(AwsSetupRetryError))
    }
}

#[async_trait]
impl Handle<AwsSetupListProfiles> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AwsSetupListProfilesResult, Refused<AwsSetupListProfilesError>> {
        let found = self.desk()?.profiles().await;
        Ok(AwsSetupListProfilesResult {
            truncated: found.len() > LISTED_PROFILES,
            items: found
                .into_iter()
                .take(LISTED_PROFILES)
                .map(profile)
                .collect(),
            regions: REGIONS
                .iter()
                .map(|region| AwsRegion {
                    id: region.id.to_owned(),
                    name: region.name.to_owned(),
                })
                .collect(),
        })
    }
}

#[async_trait]
impl Handle<AwsSetupGet> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AwsSetupGetResult, Refused<AwsSetupGetError>> {
        Ok(AwsSetupGetResult {
            setup: self.desk()?.read().map(view),
        })
    }
}

#[async_trait]
impl Handle<AwsSetupBegin> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupBeginParams,
    ) -> Result<AwsSetupResult, Refused<AwsSetupBeginError>> {
        let by = caller.principal().as_str();
        let begun = self
            .desk()?
            .begin(&params.profile, params.region.as_deref(), by)
            .await;
        begun.map(result).map_err(not_begun)
    }
}

#[async_trait]
impl Handle<AwsSetupClose> for TeamSetupArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSetupCloseParams,
    ) -> Result<EmptyResult, Refused<AwsSetupCloseError>> {
        let closed = self
            .desk()?
            .close(params.setup, caller.principal().as_str());
        closed.map(|()| EmptyResult {}).map_err(not_closed)
    }
}

#[async_trait]
impl Handle<AwsSetupGetGateway> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        params: AwsSetupGetGatewayParams,
    ) -> Result<AwsSetupGetGatewayResult, Refused<AwsSetupGetGatewayError>> {
        let served = self.desk()?.served(params.setup).await.map_err(not_told)?;
        Ok(AwsSetupGetGatewayResult {
            recorded: served.as_ref().is_some_and(|served| served.recorded),
            point_at: served.as_ref().and_then(|served| served.address.clone()),
            issuer: served.as_ref().and_then(|served| served.issuer.clone()),
            origin: served.map(|served| served.origin),
        })
    }
}

#[async_trait]
impl Handle<AwsSetupGetTemplate> for TeamSetupArea {
    async fn handle(
        &self,
        _: &Caller,
        params: AwsSetupGetTemplateParams,
    ) -> Result<AwsSetupGetTemplateResult, Refused<AwsSetupGetTemplateError>> {
        let picked = params.sizes.map(sizes);
        let template = self.desk()?.template(picked.as_ref()).map_err(|problem| {
            tracing::error!(?problem, "the CloudFormation file could not be written");
            Refused::Shared(SharedRefusal::Unavailable)
        })?;
        Ok(AwsSetupGetTemplateResult { template })
    }
}

fn sizes(sizes: AwsSetupSizes) -> Sizes {
    Sizes {
        gateway: sizes.gateway.as_str().to_owned(),
        database: sizes.database.as_str().to_owned(),
        two_zones: sizes.two_zones,
    }
}

fn named<T: serde::de::DeserializeOwned>(size: String) -> Option<T> {
    serde_json::from_value(size.into()).ok()
}

fn form(form: Form) -> Option<AwsSetupForm> {
    Some(AwsSetupForm {
        gateway_address: form.gateway_address,
        admin_email: form.admin_email,
        sizes: AwsSetupSizes {
            gateway: named(form.sizes.gateway)?,
            database: named(form.sizes.database)?,
            two_zones: form.sizes.two_zones,
        },
        sign_in: form.sign_in.map(|sign_in| AwsSetupSignIn {
            issuer: sign_in.issuer,
            client_id: sign_in.client_id,
            enterprise_name: sign_in.enterprise_name,
        }),
    })
}

fn made(made: Made) -> AwsMade {
    AwsMade {
        logical_id: made.logical_id,
        kind: made.kind,
        state: match made.state {
            MadeState::Working => AwsMadeState::Working,
            MadeState::Done => AwsMadeState::Done,
            MadeState::Failed => AwsMadeState::Failed,
            MadeState::Stopped => AwsMadeState::Stopped,
            MadeState::Undoing => AwsMadeState::Undoing,
            MadeState::Undone => AwsMadeState::Undone,
            MadeState::Kept => AwsMadeState::Kept,
            MadeState::NotRemoved => AwsMadeState::NotRemoved,
        },
        failure: made.failure,
        began_at_ms: made.began_at_ms,
        ended_at_ms: made.ended_at_ms,
        reason: made.reason,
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
    let (StackError::SignedOut(message)
    | StackError::Denied(message)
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

fn step(step: &Step) -> AwsSetupStep {
    match step {
        Step::Looking => AwsSetupStep::Looking,
        Step::Refused => AwsSetupStep::Foreign,
        Step::Offering(_) => AwsSetupStep::Offering,
        Step::Planning(_) => AwsSetupStep::Planning,
        Step::Shown { .. } => AwsSetupStep::Shown,
        Step::Executing { .. } => AwsSetupStep::Executing,
        Step::Following { .. } => AwsSetupStep::Following,
        Step::Protecting(_) | Step::Repairing { .. } => AwsSetupStep::Protecting,
        Step::Verifying(_) => AwsSetupStep::Verifying,
        Step::Removable => AwsSetupStep::Removable,
        Step::Removing => AwsSetupStep::Removing,
        Step::Ready => AwsSetupStep::Ready,
        Step::Failed(Failure::Undone(_)) => AwsSetupStep::Undone,
        Step::Failed(Failure::NotServing) => AwsSetupStep::NotServing,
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
    AwsSetupView {
        setup: desk.setup,
        run: desk.view.run.get(),
        profile: desk.profile,
        region: desk.region,
        release: desk.release,
        step: step(&desk.view.step),
        offer: desk.view.step.offer().map(offer),
        form: desk.view.form.and_then(form),
        truncated: desk.view.changes.len() > LISTED_CHANGES
            || desk.view.progress.made.len() > LISTED_MADE,
        changes: desk
            .view
            .changes
            .into_iter()
            .take(LISTED_CHANGES)
            .map(change)
            .collect(),
        undoing: desk.view.progress.undoing
            || matches!(desk.view.step, Step::Failed(Failure::Undone(_))),
        made: desk
            .view
            .progress
            .made
            .into_iter()
            .take(LISTED_MADE)
            .map(made)
            .collect(),
        trouble: desk
            .view
            .unrecorded
            .map(|message| AwsSetupTrouble {
                code: AwsSetupErrorCode::AuditUnavailable.as_str().to_owned(),
                message,
            })
            .or_else(|| desk.view.trouble.as_ref().map(trouble)),
    }
}

fn profile(profile: Profile) -> AwsProfile {
    let signed_in = profile.signed_in.as_ref();
    AwsProfile {
        account: signed_in.and_then(SignedIn::account).map(str::to_owned),
        identity: signed_in.and_then(SignedIn::identity).map(str::to_owned),
        name: profile.name,
        region: profile.region,
        kind: match profile.kind {
            ProfileKind::Console => AwsProfileKind::Console,
            ProfileKind::Keys => AwsProfileKind::Keys,
            ProfileKind::SingleSignOn => AwsProfileKind::SingleSignOn,
            ProfileKind::AssumedRole => AwsProfileKind::AssumedRole,
            ProfileKind::Process => AwsProfileKind::Process,
            ProfileKind::Other => AwsProfileKind::Other,
        },
    }
}
