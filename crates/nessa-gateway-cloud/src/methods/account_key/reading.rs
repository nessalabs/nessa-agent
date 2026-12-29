use nessa_account_key::domain::{AccountKeyProblem, APPROVAL_LASTS_MS};
use nessa_contract_cloud::shapes::{
    AccountApproval, AccountDevice, AccountKeyErrorCode, AccountKeyListApprovalsParams,
    AccountKeyListApprovalsResult, AccountKeyListDevicesParams, AccountKeyListDevicesResult,
    AccountKeyStatus,
};
use nessa_gateway_frame::{page, Caller};
use nessa_product_values::limits::MAX_PAYLOAD_BYTES;
use nessa_product_values::NoParams;

use super::asked::a_cursor;
use super::refusals::{not_answered, own, refused};
use super::shown::{kind, status as status_told};
use super::{by, AccountKeyArea};
use crate::methods::refusal::Refusal;
use crate::nessa_cloud::account_key::application::AccountDeviceView;

const PAGE_ROWS: usize = 50;
const PAGE_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 8 * 1024;

pub(super) async fn status(
    area: &AccountKeyArea,
    caller: &Caller,
    _: NoParams,
) -> Result<AccountKeyStatus, Refusal> {
    let keeper = &area.key()?.keeper;
    let order = keeper.admits(by(caller.session())).await.map_err(refused)?;
    let view = keeper.status(&order).await.map_err(refused)?;
    Ok(status_told(view))
}

pub(super) async fn approvals(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyListApprovalsParams,
) -> Result<AccountKeyListApprovalsResult, Refusal> {
    let after = a_cursor(asked.after)?;
    let key = area.key()?;
    let order = key.keeper.admits(by(caller.session())).await;
    let order = order.map_err(refused)?;
    let waiting = key.keeper.approvals(&order).await.map_err(refused)?;
    let pass = order.lets_go();
    let ids: Vec<&str> = waiting.iter().map(|one| one.device.as_str()).collect();
    let names = key.devices.named(&ids).await;
    pass.still().map_err(|over| refused(over.into()))?;
    let number_pending = waiting
        .iter()
        .any(|one| one.number.is_none())
        .then_some(true);
    let rows = waiting
        .into_iter()
        .zip(names)
        .filter_map(|(one, named)| {
            let place = format!("{:016x}-{}", one.expires_at_ms, one.approval);
            let row = AccountApproval {
                approval_id: one.approval,
                device_name: named.name,
                kind: kind(named.kind),
                number: one.number?,
                asked_at_ms: one.expires_at_ms.saturating_sub(APPROVAL_LASTS_MS),
                expires_at_ms: one.expires_at_ms,
            };
            Some((place, row))
        })
        .collect();
    let (approvals, next) = page(rows, after.as_deref(), PAGE_ROWS, PAGE_BYTES)
        .ok_or_else(|| own(AccountKeyErrorCode::Unavailable))?;
    Ok(AccountKeyListApprovalsResult {
        items: approvals,
        next,
        number_pending,
    })
}

pub(super) async fn devices(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyListDevicesParams,
) -> Result<AccountKeyListDevicesResult, Refusal> {
    let after = a_cursor(asked.after)?;
    let key = area.key()?;
    let order = key.keeper.admits(by(caller.session())).await;
    let order = order.map_err(refused)?;
    let may_open = match key.keeper.devices(&order).await {
        Ok(devices) => Some(devices),
        Err(AccountKeyProblem::Missing | AccountKeyProblem::Replaced { .. }) => None,
        Err(problem) => return Err(refused(problem)),
    };
    let all = key.devices.all(order.holding(), may_open).await;
    let still = order.lets_go().still();
    still.map_err(|over| refused(over.into()))?;
    let all = all.map_err(|error| not_answered(&error))?;
    let (rows, next) = the_page_after(all, after.as_deref());
    let devices = rows.into_iter().map(|one| AccountDevice {
        device_id: one.named.device,
        name: one.named.name,
        kind: kind(one.named.kind),
        this_device: one.is_this_one,
        opens: one.opens,
        let_in_by_nessa_at_ms: one.let_in_by_nessa_ms,
        signed_in: one.is_signed_in,
    });
    Ok(AccountKeyListDevicesResult {
        items: devices.collect(),
        next,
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
