use std::sync::Arc;

use crate::product::method_list::ProductMethod;
use nessa_account_key::application::{
    AccountKeeper, Caller, Change, ChangeProblem, Holding, Initiator, Status, StatusView,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem, APPROVAL_LASTS_MS};
use nessa_account_key::infrastructure::vault_codes::VaultCodes;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_cloud_client::{CallError, CallProblem};
use nessa_contract_cloud::limits::MAX_CLOUD_REQUEST_ID_BYTES;
use nessa_contract_cloud::shapes::{
    AccountApproval, AccountDevice, AccountDeviceKind, AccountKeyApprovalsResult,
    AccountKeyChangeResult, AccountKeyDevicesResult, AccountKeyErrorCode, AccountKeyRequest,
    AccountKeySignOutDeviceParams, AccountKeyState, AccountKeyStatus,
};
use nessa_product_values::NoParams;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_telemetry::Run;
use zeroize::Zeroizing;

use super::{
    cloud_account::{admits_its_person, NotAdmitted, Refusal, Refused},
    cloud_params::cloud_params,
    id_page::page,
    not_available::refuse,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::nessa_cloud::account_key::application::{AccountDeviceView, KnownDevices, NamedKind};
use crate::nessa_cloud::application::CloudCaller;
use crate::nessa_cloud::directory::application::{DeviceRemover, RemovalProblem};

cloud_params! {
    AccountKeyParams:
    Status = AccountKeyStatus,
    Create = AccountKeyCreate,
    RequestApproval = AccountKeyRequestApproval,
    ConfirmRequest = AccountKeyConfirmRequest,
    CancelRequest = AccountKeyCancelRequest,
    Approvals = AccountKeyApprovals,
    Approve = AccountKeyApprove,
    Deny = AccountKeyDeny,
    Recover = AccountKeyRecover,
    Devices = AccountKeyDevices,
    RemoveDevice = AccountKeyRemoveDevice,
    SignOutDevice = AccountKeySignOutDevice,
    ReplaceCode = AccountKeyReplaceCode,
    AcceptReplaced = AccountKeyAcceptReplaced,
    SetServerAccess = AccountKeySetServerAccess,
}

const PAGE_ROWS: usize = 50;

pub struct AccountKeyRoutes {
    pub keeper: Arc<AccountKeeper>,
    pub codes: VaultCodes,
    pub devices: Arc<KnownDevices>,
    pub remover: Arc<DeviceRemover>,
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if frame.method == ProductMethod::AccountKeyUnlocks.as_str() {
        return refuse(
            frame,
            AccountKeyErrorCode::InvalidRequest.as_str(),
            AccountKeyErrorCode::NotAvailableYet.as_str(),
        );
    }
    let id = frame.id.clone();
    match answer(state, session, frame).await {
        Ok(response) => response,
        Err(Refused::Known(code)) => failure(&id, code.as_str()),
        Err(Refused::SomebodyElses) => failure(&id, "forbidden"),
    }
}

async fn answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> Result<OutgoingMessage, Refused<AccountKeyErrorCode>> {
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let params =
        AccountKeyParams::read(&method, params).ok_or(AccountKeyErrorCode::InvalidRequest)?;
    let routes = state
        .accounts
        .account_key
        .as_ref()
        .ok_or(AccountKeyErrorCode::NessaCloudNotConfigured)?;
    if let Some(lease) = state.accounts.vault_lease.clone() {
        if routes.codes.lend(lease) {
            routes.keeper.looks_soon();
        }
    }
    match params {
        AccountKeyParams::Status(NoParams {}) => {
            let order = routes.keeper.admits(by(session)).await.map_err(code_of)?;
            let view = routes.keeper.status(&order).await.map_err(code_of)?;
            Ok(success(&id, &status(view)))
        }
        AccountKeyParams::Approvals(asked) => {
            Ok(approvals(routes, session, a_cursor(asked.cursor)?, &id).await?)
        }
        AccountKeyParams::Devices(asked) => {
            Ok(devices(routes, session, a_cursor(asked.cursor)?, &id).await?)
        }
        AccountKeyParams::SignOutDevice(asked) => {
            sign_out_device(state, session, routes, asked, &id).await
        }
        params => {
            let (request_id, change) =
                change_of(params).ok_or(AccountKeyErrorCode::InvalidRequest)?;
            let (holding, change) = its_person(state, session, routes, change).await?;
            let by = caller(session);
            let changed = makes(routes, by, holding, request_id.clone(), change).await?;
            Ok(success(
                &id,
                &AccountKeyChangeResult {
                    request_id,
                    status: status(changed),
                },
            ))
        }
    }
}

async fn sign_out_device(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    routes: &AccountKeyRoutes,
    asked: AccountKeySignOutDeviceParams,
    id: &str,
) -> Result<OutgoingMessage, Refused<AccountKeyErrorCode>> {
    let AccountKeySignOutDeviceParams {
        request_id,
        device_id,
    } = asked;
    if !is_a_request_id(&request_id) {
        return Err(AccountKeyErrorCode::InvalidRequest.into());
    }
    let device = a_token(device_id, 64).ok_or(AccountKeyErrorCode::InvalidRequest)?;
    let signed_in = routes.keeper.signed_in();
    let remover = routes.remover.clone();
    let asker = cloud_caller(session);
    let holding = match admits_its_person(state, session, signed_in, "accountKey.change").await {
        Ok(holding) => holding,
        Err(refusal) => {
            let known = known_problem(refusal.why);
            let cause = known.as_ref().map_or("forbidden", AccountKeyProblem::cause);
            remover.records_refusal(asker, device, cause).await;
            return Err(known.map_or(Refused::SomebodyElses, |problem| code_of(problem).into()));
        }
    };
    let removing = tokio::spawn(
        Run::here().carry(async move { remover.remove(asker, &holding, &device).await }),
    );
    let removed = removing
        .await
        .map_err(|_| AccountKeyErrorCode::AccountKeyStorageUnavailable)?;
    removed.map_err(|problem| match problem {
        RemovalProblem::ThisDevice => AccountKeyErrorCode::InvalidRequest,
        RemovalProblem::AuditUnavailable => AccountKeyErrorCode::AccountKeyAuditUnavailable,
        RemovalProblem::Unconfirmed => AccountKeyErrorCode::NessaCloudUpstreamUnavailable,
        RemovalProblem::Call(error) => not_answered(&error),
    })?;
    let after = routes.keeper.status_after_sending(by(session)).await;
    let view = after.map_err(code_of)?;
    Ok(success(
        id,
        &AccountKeyChangeResult {
            request_id,
            status: status(view),
        },
    ))
}

fn known_problem(why: NotAdmitted) -> Option<AccountKeyProblem> {
    match why {
        NotAdmitted::VaultLocked => Some(AccountKeyProblem::VaultLocked),
        NotAdmitted::StorageUnavailable => Some(AccountKeyProblem::StorageUnavailable),
        NotAdmitted::NobodySignedIn | NotAdmitted::SigningOut => {
            Some(AccountKeyProblem::NotConnected)
        }
        NotAdmitted::SomebodyElses => None,
    }
}

async fn its_person(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    routes: &AccountKeyRoutes,
    change: Change,
) -> Result<(Arc<Holding>, Change), Refused<AccountKeyErrorCode>> {
    let signed_in = routes.keeper.signed_in();
    let Refusal { why, of } =
        match admits_its_person(state, session, signed_in, "accountKey.change").await {
            Ok(holding) => return Ok((holding, change)),
            Err(refusal) => refusal,
        };
    let known = known_problem(why);
    if let Some(of) = of {
        let by = caller(session);
        let principal = by.principal_id.clone();
        let keeper = routes.keeper.clone();
        let cause = known.as_ref().map_or("forbidden", AccountKeyProblem::cause);
        let recording = tokio::spawn(
            Run::here().carry(async move { keeper.records_refusal(by, of, change, cause).await }),
        );
        if !matches!(recording.await, Ok(Ok(()))) {
            tracing::warn!(principal, "account key: a refusal was not recorded");
        }
    }
    Err(known.map_or(Refused::SomebodyElses, |problem| code_of(problem).into()))
}

async fn makes(
    routes: &AccountKeyRoutes,
    caller: Caller,
    holding: Arc<Holding>,
    request: String,
    change: Change,
) -> Result<StatusView, AccountKeyErrorCode> {
    let keeper = routes.keeper.clone();
    let changing = tokio::spawn(
        Run::here().carry(async move { keeper.change(caller, holding, &request, change).await }),
    );
    let changed = changing
        .await
        .map_err(|_| AccountKeyErrorCode::AccountKeyStorageUnavailable)?;
    changed.map_err(|problem| match problem {
        ChangeProblem::NotConfirmed => AccountKeyErrorCode::NotConfirmed,
        ChangeProblem::RequestReused => AccountKeyErrorCode::RequestConflict,
        ChangeProblem::Key(problem) => code_of(problem),
    })
}

fn change_of(params: AccountKeyParams) -> Option<(String, Change)> {
    let (request, change) = match params {
        AccountKeyParams::Create(asked) => (asked.request_id, Change::Create),
        AccountKeyParams::RequestApproval(asked) => (asked.request_id, Change::Ask),
        AccountKeyParams::ConfirmRequest(asked) => (
            asked.request_id,
            Change::ConfirmNumber {
                approval: a_token(asked.approval_id, 64)?,
                number: a_number(asked.number)?,
            },
        ),
        AccountKeyParams::CancelRequest(asked) => (asked.request_id, Change::StopAsking),
        AccountKeyParams::Approve(asked) => (
            asked.request_id,
            Change::LetIn {
                approval: a_token(asked.approval_id, 64)?,
                number: a_number(asked.number)?,
            },
        ),
        AccountKeyParams::Deny(asked) => (
            asked.request_id,
            Change::TurnAway {
                approval: a_token(asked.approval_id, 64)?,
            },
        ),
        AccountKeyParams::Recover(asked) => (
            asked.request_id,
            Change::Recover {
                code: a_code(Zeroizing::new(asked.recovery_code))?,
            },
        ),
        AccountKeyParams::RemoveDevice(asked) => (
            asked.request_id,
            Change::RemoveDevice {
                device: a_token(asked.device_id, 64)?,
                code: a_code_if_any(asked.code)?,
            },
        ),
        AccountKeyParams::ReplaceCode(asked) => (
            asked.request_id,
            Change::ReplaceCode {
                code: a_code_if_any(asked.code)?,
            },
        ),
        AccountKeyParams::AcceptReplaced(asked) => (
            asked.request_id,
            Change::AcceptReplaced {
                version: a_version(asked.version)?,
            },
        ),
        AccountKeyParams::SetServerAccess(asked) => (
            asked.request_id,
            Change::SetServerAccess {
                on: asked.on,
                confirmed: asked.confirmed,
            },
        ),
        AccountKeyParams::Status(_)
        | AccountKeyParams::Approvals(_)
        | AccountKeyParams::Devices(_)
        | AccountKeyParams::SignOutDevice(_) => return None,
    };
    is_a_request_id(&request).then_some((request, change))
}

fn is_a_request_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_CLOUD_REQUEST_ID_BYTES
}

pub(super) const MOST_CURSOR_BYTES: usize = 512;

pub(super) fn a_token(text: String, most: usize) -> Option<String> {
    let fits = !text.is_empty()
        && text.len() <= most
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    fits.then_some(text)
}

fn a_version(version: u64) -> Option<u32> {
    u32::try_from(version).ok().filter(|version| *version > 0)
}

fn a_number(text: String) -> Option<String> {
    let fits = text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_digit());
    fits.then_some(text)
}

fn a_code(text: Zeroizing<String>) -> Option<Zeroizing<String>> {
    let fits = (16..=64).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'-');
    fits.then_some(text)
}

fn a_code_if_any(text: Option<String>) -> Option<Option<Zeroizing<String>>> {
    match text {
        Some(text) => a_code(Zeroizing::new(text)).map(Some),
        None => Some(None),
    }
}

async fn approvals(
    routes: &AccountKeyRoutes,
    session: &AuthenticatedSession,
    after: Option<String>,
    id: &str,
) -> Result<OutgoingMessage, AccountKeyErrorCode> {
    let order = routes.keeper.admits(by(session)).await.map_err(code_of)?;
    let waiting = routes.keeper.approvals(&order).await.map_err(code_of)?;
    let pass = order.lets_go();
    let ids: Vec<&str> = waiting.iter().map(|one| one.device.as_str()).collect();
    let names = routes.devices.named(&ids).await;
    pass.still().map_err(|over| code_of(over.into()))?;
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
                asked_at: one.expires_at_ms.saturating_sub(APPROVAL_LASTS_MS),
                expires_at: one.expires_at_ms,
            };
            Some((place, row))
        })
        .collect();
    let (approvals, next) = page(id, "approvals", rows, after.as_deref(), PAGE_ROWS)
        .map_err(|_| AccountKeyErrorCode::AccountKeyStorageUnavailable)?;
    let listed = AccountKeyApprovalsResult {
        approvals,
        next,
        number_pending,
    };
    Ok(success(id, &listed))
}

async fn devices(
    routes: &AccountKeyRoutes,
    session: &AuthenticatedSession,
    after: Option<String>,
    id: &str,
) -> Result<OutgoingMessage, AccountKeyErrorCode> {
    let order = routes.keeper.admits(by(session)).await.map_err(code_of)?;
    let may_open = match routes.keeper.devices(&order).await {
        Ok(devices) => Some(devices),
        Err(AccountKeyProblem::Missing | AccountKeyProblem::Replaced { .. }) => None,
        Err(problem) => return Err(code_of(problem)),
    };
    let all = routes.devices.all(order.holding(), may_open).await;
    order
        .lets_go()
        .still()
        .map_err(|over| code_of(over.into()))?;
    let all = all.map_err(|error| not_answered(&error))?;
    let (rows, next) = the_page_after(all, after.as_deref());
    let devices = rows.into_iter().map(|one| AccountDevice {
        device_id: one.named.device,
        name: one.named.name,
        kind: kind(one.named.kind),
        this_device: one.is_this_one,
        opens: one.opens,
        signed_in: one.is_signed_in,
    });
    Ok(success(
        id,
        &AccountKeyDevicesResult {
            devices: devices.collect(),
            next,
        },
    ))
}

fn not_answered(error: &CallError) -> AccountKeyErrorCode {
    match error.problem() {
        CallProblem::SignInRequired | CallProblem::SignInEnded => {
            AccountKeyErrorCode::NessaCloudNotConnected
        }
        _ => AccountKeyErrorCode::NessaCloudUpstreamUnavailable,
    }
}

fn a_cursor(cursor: Option<String>) -> Result<Option<String>, AccountKeyErrorCode> {
    cursor
        .map(|cursor| a_token(cursor, MOST_CURSOR_BYTES).ok_or(AccountKeyErrorCode::InvalidRequest))
        .transpose()
}

pub(super) fn the_page_after(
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

fn kind(kind: NamedKind) -> AccountDeviceKind {
    match kind {
        NamedKind::Computer => AccountDeviceKind::Computer,
        NamedKind::Phone => AccountDeviceKind::Phone,
        NamedKind::Browser => AccountDeviceKind::Browser,
    }
}

fn status(view: StatusView) -> AccountKeyStatus {
    AccountKeyStatus {
        version: match view.status {
            Status::Replaced { version } => Some(version.into()),
            _ => None,
        },
        new_code_waiting: view.new_code_waits.then_some(true),
        state: match view.status {
            Status::NoneYet => AccountKeyState::None,
            Status::Missing => AccountKeyState::Missing,
            Status::Waiting => AccountKeyState::Waiting,
            Status::Ready => AccountKeyState::Ready,
            Status::Changing => AccountKeyState::Changing,
            Status::Replaced { .. } => AccountKeyState::Replaced,
        },
        server_access: view.server_access.unwrap_or(false),
        request: view.joining.map(|joining| AccountKeyRequest {
            approval_id: joining.approval,
            number: joining.number,
            confirmed: joining.confirmed,
            expires_at: joining.expires_at_ms,
        }),
    }
}

fn by(session: &AuthenticatedSession) -> Initiator {
    Initiator::Person(caller(session))
}

fn cloud_caller(session: &AuthenticatedSession) -> CloudCaller {
    let Caller {
        organization_id,
        principal_id,
        credential_id,
        ..
    } = caller(session);
    CloudCaller {
        organization_id,
        principal_id,
        credential_id,
    }
}

fn caller(session: &AuthenticatedSession) -> Caller {
    let context = session.context();
    Caller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
        agent: None,
    }
}

fn code_of(problem: AccountKeyProblem) -> AccountKeyErrorCode {
    use AccountKeyErrorCode as Code;
    use AccountKeyProblem as Problem;
    match problem {
        Problem::VaultLocked | Problem::NeedsUnlock => Code::VaultLocked,
        Problem::StorageUnavailable | Problem::NoRandomness => Code::AccountKeyStorageUnavailable,
        Problem::AuditUnavailable => Code::AccountKeyAuditUnavailable,
        Problem::NotConnected | Problem::Service(KeyServiceProblem::SignInRequired) => {
            Code::NessaCloudNotConnected
        }
        Problem::AlreadyExists => Code::AccountKeyExists,
        Problem::Missing => Code::AccountKeyMissing,
        Problem::Replaced { .. } => Code::AccountKeyReplaced,
        Problem::RecoveryCodeNeeded => Code::RecoveryCodeNeeded,
        Problem::RecoveryCodeMissing => Code::RecoveryCodeMissing,
        Problem::RecoveryCodeWrong => Code::RecoveryCodeWrong,
        Problem::ApprovalNotFound => Code::ApprovalNotFound,
        Problem::ApprovalNumberWrong => Code::ApprovalNumberWrong,
        Problem::DeviceNotFound => Code::DeviceNotFound,
        Problem::LastDevice => Code::LastDevice,
        Problem::Service(_)
        | Problem::KeyChanging
        | Problem::NotTrusted
        | Problem::PersonChanged { .. }
        | Problem::PersonNotFound
        | Problem::TooManyPeople
        | Problem::KeyNotFound
        | Problem::NotAllowed => Code::NessaCloudUpstreamUnavailable,
    }
}
