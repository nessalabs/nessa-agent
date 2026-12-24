use nessa_contract_cloud::methods;
use nessa_contract_cloud::shapes::{
    AccountKeyChangeResult, AccountKeyErrorCode, AccountKeySignOutDeviceParams,
};
use nessa_gateway_frame::Caller;
use nessa_telemetry::Run;

use super::asked::{a_request_id, an_id};
use super::refusals::{not_answered, not_its_person, own, refused};
use super::shown::status;
use super::{by, AccountKeyArea};
use crate::methods::asked::cloud_caller;
use crate::methods::refusal::Refusal;
use crate::nessa_cloud::directory::application::RemovalProblem;

pub(super) async fn sign_out_device(
    area: &AccountKeyArea,
    caller: &Caller,
    asked: AccountKeySignOutDeviceParams,
) -> Result<AccountKeyChangeResult, Refusal> {
    let request_id = a_request_id(asked.request_id)?;
    let device = an_id(asked.device_id)?;
    let key = area.key()?;
    let session = caller.session();
    let remover = key.remover.clone();
    let asker = cloud_caller(session);
    let admitted = area
        .its_person
        .admits::<methods::AccountKeySignOutDevice>(session, key.keeper.signed_in());
    let holding = match admitted.await {
        Ok(holding) => holding,
        Err(its) => {
            let (cause, refusal) = not_its_person(its.why);
            remover.records_refusal(asker, device, cause).await;
            return Err(refusal);
        }
    };
    let removing = tokio::spawn(
        Run::here().carry(async move { remover.remove(asker, &holding, &device).await }),
    );
    let removed = removing
        .await
        .map_err(|_| own(AccountKeyErrorCode::AccountKeyStorageUnavailable).perhaps_done())?;
    removed.map_err(not_removed)?;
    let after = key.keeper.status_after_sending(by(session)).await;
    let view = after.map_err(|problem| refused(problem).perhaps_done())?;
    Ok(AccountKeyChangeResult {
        request_id,
        status: status(view),
    })
}

fn not_removed(problem: RemovalProblem) -> Refusal {
    match problem {
        RemovalProblem::ThisDevice => Refusal::INVALID,
        RemovalProblem::AuditUnavailable => own(AccountKeyErrorCode::AccountKeyAuditUnavailable),
        RemovalProblem::Unconfirmed => {
            own(AccountKeyErrorCode::NessaCloudUpstreamUnavailable).perhaps_done()
        }
        RemovalProblem::Call(error) => not_answered(&error),
    }
}
