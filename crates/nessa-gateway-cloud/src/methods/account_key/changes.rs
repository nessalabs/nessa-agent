use std::sync::Arc;

use nessa_account_key::application::{Change, Holding};
use nessa_contract_cloud::methods;
use nessa_contract_cloud::shapes::{
    AccountKeyAcceptReplacedParams, AccountKeyApproveParams, AccountKeyChangeResult,
    AccountKeyConfirmRequestParams, AccountKeyCreateParams, AccountKeyDenyParams,
    AccountKeyErrorCode, AccountKeyRecoverParams, AccountKeyRemoveDeviceParams,
    AccountKeyReplaceCodeParams, AccountKeyRequestParams, AccountKeySetNessaHelpParams,
    AccountKeySetServerAccessParams, AccountKeyStartOverParams,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::Method;
use nessa_telemetry::Run;

use super::asked::{a_code, a_code_if_any, a_number, a_request_id, a_version, an_id};
use super::refusals::{not_changed, not_its_person, own};
use super::shown::status;
use super::{person, AccountKeyArea, AccountKeyParts};
use crate::methods::its_person;
use crate::methods::refusal::Refusal;

type Changed = Result<AccountKeyChangeResult, Refusal>;

pub(super) async fn create(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyCreateParams,
) -> Changed {
    let change = Change::Create {
        nessa_helps: asked.nessa_helps.unwrap_or(false),
    };
    changes::<methods::AccountKeyCreate>(area, caller, asked.request_id, change).await
}

pub(super) async fn request_approval(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyRequestParams,
) -> Changed {
    changes::<methods::AccountKeyRequestApproval>(area, caller, asked.request_id, Change::Ask).await
}

pub(super) async fn confirm_request(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyConfirmRequestParams,
) -> Changed {
    let change = Change::ConfirmNumber {
        approval: an_id(asked.approval_id)?,
        number: a_number(asked.number)?,
    };
    changes::<methods::AccountKeyConfirmRequest>(area, caller, asked.request_id, change).await
}

pub(super) async fn cancel_request(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyRequestParams,
) -> Changed {
    let change = Change::StopAsking;
    changes::<methods::AccountKeyCancelRequest>(area, caller, asked.request_id, change).await
}

pub(super) async fn approve(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyApproveParams,
) -> Changed {
    let change = Change::LetIn {
        approval: an_id(asked.approval_id)?,
        number: a_number(asked.number)?,
    };
    changes::<methods::AccountKeyApprove>(area, caller, asked.request_id, change).await
}

pub(super) async fn deny(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyDenyParams,
) -> Changed {
    let approval = an_id(asked.approval_id)?;
    let change = Change::TurnAway { approval };
    changes::<methods::AccountKeyDeny>(area, caller, asked.request_id, change).await
}

pub(super) async fn recover(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyRecoverParams,
) -> Changed {
    let code = a_code(asked.recovery_code)?;
    let change = Change::Recover { code };
    changes::<methods::AccountKeyRecover>(area, caller, asked.request_id, change).await
}

pub(super) async fn remove_device(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyRemoveDeviceParams,
) -> Changed {
    let change = Change::RemoveDevice {
        code: a_code_if_any(asked.code)?,
        device: an_id(asked.device_id)?,
    };
    changes::<methods::AccountKeyRemoveDevice>(area, caller, asked.request_id, change).await
}

pub(super) async fn replace_code(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyReplaceCodeParams,
) -> Changed {
    let code = a_code_if_any(asked.code)?;
    let change = Change::ReplaceCode { code };
    changes::<methods::AccountKeyReplaceCode>(area, caller, asked.request_id, change).await
}

pub(super) async fn accept_replaced(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyAcceptReplacedParams,
) -> Changed {
    let version = a_version(asked.version)?;
    let change = Change::AcceptReplaced { version };
    changes::<methods::AccountKeyAcceptReplaced>(area, caller, asked.request_id, change).await
}

pub(super) async fn start_over(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyStartOverParams,
) -> Changed {
    let change = Change::StartOver {
        version: a_version(asked.version)?,
        confirmed: asked.confirmed,
    };
    changes::<methods::AccountKeyStartOver>(area, caller, asked.request_id, change).await
}

pub(super) async fn set_server_access(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeySetServerAccessParams,
) -> Changed {
    let change = Change::SetServerAccess {
        on: asked.on,
        confirmed: asked.confirmed,
    };
    changes::<methods::AccountKeySetServerAccess>(area, caller, asked.request_id, change).await
}

pub(super) async fn set_nessa_help(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeySetNessaHelpParams,
) -> Changed {
    let change = Change::SetNessaHelp {
        on: asked.on,
        confirmed: asked.confirmed,
    };
    changes::<methods::AccountKeySetNessaHelp>(area, caller, asked.request_id, change).await
}

pub(super) async fn recover_with_nessa(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeyRequestParams,
) -> Changed {
    let change = Change::GetInWithNessa;
    changes::<methods::AccountKeyRecoverWithNessa>(area, caller, asked.request_id, change).await
}

async fn changes<M: Method>(
    area: &AccountKeyArea,
    caller: &Caller,
    request_id: String,
    change: Change,
) -> Changed {
    let request_id = a_request_id(request_id)?;
    let key = area.key()?;
    let (holding, change) = admits::<M>(area, key, caller, change).await?;
    let (keeper, by) = (key.keeper.clone(), person(caller.session()));
    let request = request_id.clone();
    let changing = tokio::spawn(
        Run::here().carry(async move { keeper.change(by, holding, &request, change).await }),
    );
    let changed = changing
        .await
        .map_err(|_| own(AccountKeyErrorCode::Unavailable).perhaps_done())?;
    Ok(AccountKeyChangeResult {
        request_id,
        status: status(changed.map_err(not_changed)?),
    })
}

async fn admits<M: Method>(
    area: &AccountKeyArea,
    key: &AccountKeyParts,
    caller: &Caller,
    change: Change,
) -> Result<(Arc<Holding>, Change), Refusal> {
    let session = caller.session();
    let admitted = area.its_person.admits::<M>(session, key.keeper.signed_in());
    let its_person::Refusal { why, of } = match admitted.await {
        Ok(holding) => return Ok((holding, change)),
        Err(refusal) => refusal,
    };
    let (cause, refusal) = not_its_person(why);
    if let Some(of) = of {
        let by = person(session);
        let principal = by.principal_id.clone();
        let keeper = key.keeper.clone();
        let recording = tokio::spawn(
            Run::here().carry(async move { keeper.records_refusal(by, of, change, cause).await }),
        );
        if !matches!(recording.await, Ok(Ok(()))) {
            tracing::warn!(principal, "account key: a refusal was not recorded");
        }
    }
    Err(refusal)
}
