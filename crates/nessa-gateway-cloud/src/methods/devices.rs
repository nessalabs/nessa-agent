use std::sync::Arc;

use nessa_account_sign_in::application::{Over, SignedIn, StoreProblem};
use nessa_cloud_client::{CallError, CallProblem};
use nessa_contract_cloud::methods;
use nessa_contract_cloud::shapes::{
    CloudDevice, CloudDeviceErrorCode, CloudDeviceKind, CloudDevicesListParams,
    CloudDevicesListResult, CloudDevicesSignOutParams, CloudDevicesSignOutResult,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::SharedRefusal;
use nessa_telemetry::Run;

use super::answers;
use super::asked::{cloud_caller, is_a_cursor, is_a_request_id, is_a_token};
use super::its_person::{ItsPerson, NotAdmitted};
use super::refusal::Refusal;
use crate::nessa_cloud::directory::application::{
    AccountDeviceView, DeviceRemover, KnownDevices, NamedKind, RemovalProblem,
};

const PAGE_ROWS: usize = 50;
const MOST_ID_BYTES: usize = 64;

pub struct DevicesParts {
    pub signed_in: Arc<SignedIn>,
    pub devices: Arc<KnownDevices>,
    pub remover: Arc<DeviceRemover>,
}

pub struct DevicesArea {
    pub parts: Option<Arc<DevicesParts>>,
    pub its_person: ItsPerson,
}

answers! {
    DevicesArea {
        CloudDevicesList => list,
        CloudDevicesSignOut => sign_out,
    }
}

impl DevicesArea {
    fn parts(&self) -> Result<&DevicesParts, Refusal> {
        self.parts
            .as_deref()
            .ok_or_else(|| own(CloudDeviceErrorCode::CloudNotSetUp))
    }
}

fn own(code: CloudDeviceErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

fn asked_right(is_right: bool) -> Result<(), Refusal> {
    is_right.then_some(()).ok_or(Refusal::INVALID)
}

async fn list(
    area: &DevicesArea,
    _: &Caller,
    asked: CloudDevicesListParams,
) -> Result<CloudDevicesListResult, Refusal> {
    asked_right(is_a_cursor(asked.after.as_deref()))?;
    let parts = area.parts()?;
    let looked = parts
        .signed_in
        .pass()
        .await
        .map_err(|problem| match problem {
            StoreProblem::Locked => own(CloudDeviceErrorCode::VaultLocked),
            _ => own(CloudDeviceErrorCode::Unavailable),
        })?;
    let pass = looked.ok_or_else(|| own(CloudDeviceErrorCode::CloudNotConnected))?;
    let holding = pass.holds().map_err(over)?;
    let listed = parts.devices.all(&holding).await;
    holding.may_go_on().map_err(over)?;
    let listed = listed.map_err(|error| not_answered(&error))?;
    let (rows, next) = the_page_after(listed, asked.after.as_deref());
    let devices = rows.into_iter().map(|one| CloudDevice {
        device_id: one.named.device,
        name: one.named.name,
        kind: match one.named.kind {
            NamedKind::Computer => CloudDeviceKind::Computer,
            NamedKind::Phone => CloudDeviceKind::Phone,
            NamedKind::Browser => CloudDeviceKind::Browser,
        },
        this_device: one.is_this_one,
        signed_in_at_ms: one.signed_in_at_ms,
    });
    Ok(CloudDevicesListResult {
        items: devices.collect(),
        next,
    })
}

async fn sign_out(
    area: &DevicesArea,
    caller: &Caller,
    asked: CloudDevicesSignOutParams,
) -> Result<CloudDevicesSignOutResult, Refusal> {
    let CloudDevicesSignOutParams {
        request_id,
        device_id,
    } = asked;
    asked_right(is_a_request_id(&request_id) && is_a_token(&device_id, MOST_ID_BYTES))?;
    let parts = area.parts()?;
    let session = caller.session();
    let remover = parts.remover.clone();
    let asker = cloud_caller(session);
    let admitted = area
        .its_person
        .admits::<methods::CloudDevicesSignOut>(session, &parts.signed_in);
    let holding = match admitted.await {
        Ok(holding) => holding,
        Err(its) => {
            let (cause, refusal) = not_its_person(its.why);
            remover.records_refusal(asker, device_id, cause).await;
            return Err(refusal);
        }
    };
    let device = device_id.clone();
    let removing = tokio::spawn(
        Run::here().carry(async move { remover.remove(asker, &holding, &device).await }),
    );
    let removed = removing
        .await
        .map_err(|_| own(CloudDeviceErrorCode::Unavailable).perhaps_done())?;
    removed.map_err(|problem| not_removed(problem).perhaps_done())?;
    Ok(CloudDevicesSignOutResult {
        request_id,
        device_id,
    })
}

pub(crate) fn the_page_after(
    mut all: Vec<AccountDeviceView>,
    after: Option<&str>,
) -> (Vec<AccountDeviceView>, Option<String>) {
    let is_after = |one: &AccountDeviceView| Some(one.named.device.as_str()) == after;
    let start = all.iter().position(is_after).map_or(0, |at| at + 1);
    let mut rows = all.split_off(start);
    let more = rows.len() > PAGE_ROWS;
    rows.truncate(PAGE_ROWS);
    let next = rows
        .last()
        .filter(|_| more)
        .map(|one| one.named.device.clone());
    (rows, next)
}

fn over(over: Over) -> Refusal {
    own(match over {
        Over::VaultLocked => CloudDeviceErrorCode::VaultLocked,
        Over::SignedOut => CloudDeviceErrorCode::CloudNotConnected,
    })
}

fn not_its_person(why: NotAdmitted) -> (&'static str, Refusal) {
    let code = match why {
        NotAdmitted::VaultLocked => CloudDeviceErrorCode::VaultLocked,
        NotAdmitted::StorageUnavailable => CloudDeviceErrorCode::Unavailable,
        NotAdmitted::NobodySignedIn | NotAdmitted::SigningOut => {
            CloudDeviceErrorCode::CloudNotConnected
        }
        NotAdmitted::SomebodyElses => {
            return ("not_allowed", Refusal::shared(SharedRefusal::NotAllowed));
        }
    };
    (code.as_str(), own(code))
}

fn not_removed(problem: RemovalProblem) -> Refusal {
    match problem {
        RemovalProblem::ThisDevice => Refusal::INVALID,
        RemovalProblem::AuditUnavailable => own(CloudDeviceErrorCode::AuditUnavailable),
        RemovalProblem::Unconfirmed => own(CloudDeviceErrorCode::CloudUnreachable),
        RemovalProblem::Call(error) => not_answered(&error),
    }
}

fn not_answered(error: &CallError) -> Refusal {
    own(match error.problem() {
        CallProblem::SignInRequired | CallProblem::SignInEnded => {
            CloudDeviceErrorCode::CloudNotConnected
        }
        _ => CloudDeviceErrorCode::CloudUnreachable,
    })
}
