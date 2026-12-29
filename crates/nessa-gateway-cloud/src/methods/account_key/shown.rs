use nessa_account_key::application::{Status, StatusView};
use nessa_contract_cloud::shapes::{
    AccountDeviceKind, AccountKeyRequest, AccountKeyState, AccountKeyStatus,
};

use crate::nessa_cloud::account_key::application::NamedKind;

pub(super) fn kind(kind: NamedKind) -> AccountDeviceKind {
    match kind {
        NamedKind::Computer => AccountDeviceKind::Computer,
        NamedKind::Phone => AccountDeviceKind::Phone,
        NamedKind::Browser => AccountDeviceKind::Browser,
    }
}

pub(super) fn status(view: StatusView) -> AccountKeyStatus {
    AccountKeyStatus {
        version: match view.status {
            Status::Replaced { version } => Some(version.into()),
            _ => view.closed_version.map(Into::into),
        },
        nessa_helps: view.nessa_helps,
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
            expires_at_ms: joining.expires_at_ms,
        }),
    }
}
