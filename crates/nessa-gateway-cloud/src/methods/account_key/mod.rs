mod asked;
mod changes;
mod reading;
mod refusals;
mod shown;
mod signing_out;

use std::sync::Arc;

use nessa_account_key::application::{AccountKeeper, Caller as KeyCaller, Initiator};
use nessa_account_key::infrastructure::vault_codes::VaultCodes;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_cloud::shapes::{
    AccountKeyErrorCode, AccountKeyUnlocksParams, AccountKeyUnlocksResult,
};
use nessa_gateway_frame::Caller;

use self::changes::{
    accept_replaced, approve, cancel_request, confirm_request, create, deny, recover,
    remove_device, replace_code, request_approval, set_server_access,
};
#[cfg(test)]
pub(crate) use self::reading::the_page_after;
use self::reading::{approvals, devices, status};
use self::refusals::own;
use self::signing_out::sign_out_device;
use super::answers;
use super::its_person::ItsPerson;
use super::refusal::Refusal;
use crate::nessa_cloud::account_key::application::KnownDevices;
use crate::nessa_cloud::directory::application::DeviceRemover;

pub struct AccountKeyParts {
    pub keeper: Arc<AccountKeeper>,
    pub codes: VaultCodes,
    pub devices: Arc<KnownDevices>,
    pub remover: Arc<DeviceRemover>,
}

pub struct AccountKeyArea {
    pub key: Option<Arc<AccountKeyParts>>,
    pub its_person: ItsPerson,
}

answers! {
    AccountKeyArea {
        AccountKeyStatus => status,
        AccountKeyCreate => create,
        AccountKeyRequestApproval => request_approval,
        AccountKeyConfirmRequest => confirm_request,
        AccountKeyCancelRequest => cancel_request,
        AccountKeyApprovals => approvals,
        AccountKeyApprove => approve,
        AccountKeyDeny => deny,
        AccountKeyRecover => recover,
        AccountKeyDevices => devices,
        AccountKeyRemoveDevice => remove_device,
        AccountKeySignOutDevice => sign_out_device,
        AccountKeyReplaceCode => replace_code,
        AccountKeyAcceptReplaced => accept_replaced,
        AccountKeySetServerAccess => set_server_access,
        AccountKeyUnlocks => unlocks,
    }
}

impl AccountKeyArea {
    fn key(&self) -> Result<&AccountKeyParts, Refusal> {
        self.key
            .as_deref()
            .ok_or_else(|| own(AccountKeyErrorCode::NessaCloudNotConfigured))
    }
}

async fn unlocks(
    _: &AccountKeyArea,
    _: &Caller,
    _: AccountKeyUnlocksParams,
) -> Result<AccountKeyUnlocksResult, Refusal> {
    Err(own(AccountKeyErrorCode::NotAvailableYet))
}

fn person(session: &AuthenticatedSession) -> KeyCaller {
    let context = session.context();
    KeyCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
        agent: None,
    }
}

fn by(session: &AuthenticatedSession) -> Initiator {
    Initiator::Person(person(session))
}
