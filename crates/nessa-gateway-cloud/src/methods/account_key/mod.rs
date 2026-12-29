mod asked;
mod changes;
mod reading;
mod refusals;
mod shown;
mod signing_out;

use std::sync::Arc;

use nessa_account_key::application::{AccountKeeper, Caller as KeyCaller, Initiator};
use nessa_account_key::infrastructure::vault_codes::VaultCodes;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_cloud::shapes::{
    AccountKeyErrorCode, AccountKeyListUnlocksParams, AccountKeyListUnlocksResult,
};
use nessa_gateway_frame::Caller;

use self::changes::{
    accept_replaced, approve, cancel_request, confirm_request, create, deny, recover,
    recover_with_nessa, remove_device, replace_code, request_approval, set_nessa_help,
    set_server_access, start_over,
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
        AccountKeyGetStatus => status,
        AccountKeyCreate => create,
        AccountKeyRequestApproval => request_approval,
        AccountKeyConfirmRequest => confirm_request,
        AccountKeyCancelRequest => cancel_request,
        AccountKeyListApprovals => approvals,
        AccountKeyApprove => approve,
        AccountKeyDeny => deny,
        AccountKeyRecover => recover,
        AccountKeyListDevices => devices,
        AccountKeyRemoveDevice => remove_device,
        AccountKeySignOutDevice => sign_out_device,
        AccountKeyReplaceCode => replace_code,
        AccountKeyAcceptReplaced => accept_replaced,
        AccountKeyStartOver => start_over,
        AccountKeySetServerAccess => set_server_access,
        AccountKeySetNessaHelp => set_nessa_help,
        AccountKeyRecoverWithNessa => recover_with_nessa,
        AccountKeyListUnlocks => unlocks,
    }
}

impl AccountKeyArea {
    fn key(&self) -> Result<&AccountKeyParts, Refusal> {
        self.key
            .as_deref()
            .ok_or_else(|| own(AccountKeyErrorCode::CloudNotSetUp))
    }
}

async fn unlocks(
    _: &AccountKeyArea,
    _: &Caller,
    _: AccountKeyListUnlocksParams,
) -> Result<AccountKeyListUnlocksResult, Refusal> {
    Err(own(AccountKeyErrorCode::NotSupported))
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
