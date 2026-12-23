use super::{
    cloud_account::is_its_person,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::nessa_cloud::{
    application::{CloudCaller, CloudError, CloudSignInView, CloudStatusView},
    directory::domain::DirectoryState,
    domain::{CloudAccount, ConnectEnd},
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    NessaCloudAccount, NessaCloudDirectoryState, NessaCloudErrorCode, NessaCloudSignInCause,
    NessaCloudSignInState, NessaCloudStatus,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::json;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(connections) = state.accounts.nessa_cloud.as_ref() else {
        return failure(
            &frame.id,
            NessaCloudErrorCode::NessaCloudNotConfigured.as_str(),
        );
    };

    let caller = caller_from_session(session);
    let outcome = match frame.method.as_str() {
        "nessaCloud.status" => {
            if frame.params != json!({}) {
                return failure(&frame.id, NessaCloudErrorCode::InvalidRequest.as_str());
            }
            connections.status().await
        }
        "nessaCloud.signIn" => {
            if frame.params != json!({}) {
                return failure(&frame.id, NessaCloudErrorCode::InvalidRequest.as_str());
            }
            connections.start_sign_in(caller).await
        }
        "nessaCloud.cancelSignIn" => {
            if frame.params != json!({}) {
                return failure(&frame.id, NessaCloudErrorCode::InvalidRequest.as_str());
            }
            connections.cancel_sign_in(caller).await
        }
        "nessaCloud.disconnect" => {
            if frame.params != json!({}) {
                return failure(&frame.id, NessaCloudErrorCode::InvalidRequest.as_str());
            }
            connections.disconnect(caller).await
        }
        _ => return failure(&frame.id, "unknown_method"),
    };

    match outcome {
        Ok(view) => {
            let view = without_anothers_page(state, session, view).await;
            let directory = state
                .accounts
                .nessa_cloud_directory
                .as_ref()
                .map(|directory| to_wire_directory(directory.state()));
            success(&frame.id, &map_status_wire(view, directory))
        }
        Err(error) => failure(&frame.id, map_error_code(error).as_str()),
    }
}

async fn without_anothers_page(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    mut view: CloudStatusView,
) -> CloudStatusView {
    let sign_in = match &mut view {
        CloudStatusView::Locked => return view,
        CloudStatusView::Disconnected { sign_in } | CloudStatusView::Connected { sign_in, .. } => {
            sign_in
        }
    };
    if let Some(CloudSignInView::Waiting { by, url, .. }) = sign_in {
        let is_theirs = is_its_person(state, session, by.clone(), "accountKey.manage").await;
        if !matches!(is_theirs, Ok(true)) {
            url.clear();
        }
    }
    view
}

fn caller_from_session(session: &AuthenticatedSession) -> CloudCaller {
    let context = session.context();
    CloudCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}

fn to_wire_cause(end: ConnectEnd) -> NessaCloudSignInCause {
    match end {
        ConnectEnd::Denied => NessaCloudSignInCause::Denied,
        ConnectEnd::Expired => NessaCloudSignInCause::Expired,
        ConnectEnd::Rejected => NessaCloudSignInCause::Rejected,
        ConnectEnd::VaultLocked => NessaCloudSignInCause::VaultLocked,
        ConnectEnd::CloudUnreachable => NessaCloudSignInCause::NessaCloudUnreachable,
        ConnectEnd::SignedOutByCloud => NessaCloudSignInCause::SignedOutByNessaCloud,
        ConnectEnd::StoreUnavailable => NessaCloudSignInCause::NessaCloudStorageUnavailable,
        ConnectEnd::AuditUnavailable => NessaCloudSignInCause::NessaCloudAuditUnavailable,
    }
}

fn to_wire_sign_in(sign_in: CloudSignInView) -> NessaCloudSignInState {
    match sign_in {
        CloudSignInView::Waiting { url, .. } => NessaCloudSignInState {
            state: "waiting".into(),
            url: (!url.is_empty()).then_some(url),
            cause: None,
            run_id: None,
        },
        CloudSignInView::Failed { cause, run } => NessaCloudSignInState {
            state: "failed".into(),
            url: None,
            cause: Some(to_wire_cause(cause)),
            run_id: run.map(|run| run.as_str().to_owned()),
        },
    }
}

fn to_wire_account(account: CloudAccount) -> NessaCloudAccount {
    NessaCloudAccount {
        account: account.id().to_owned(),
        name: account.name().map(str::to_owned),
        email: account.email().map(str::to_owned),
    }
}

fn to_wire_directory(state: DirectoryState) -> NessaCloudDirectoryState {
    match state {
        DirectoryState::Listed { at_ms, .. } => NessaCloudDirectoryState {
            state: "listed".into(),
            listed_at_ms: Some(at_ms),
            reason: None,
        },
        DirectoryState::NotListed(reason) => NessaCloudDirectoryState {
            state: "notListed".into(),
            listed_at_ms: None,
            reason: Some(reason.as_str().into()),
        },
    }
}

fn map_status_wire(
    view: CloudStatusView,
    directory: Option<NessaCloudDirectoryState>,
) -> NessaCloudStatus {
    match view {
        CloudStatusView::Locked => NessaCloudStatus {
            state: "locked".into(),
            account: None,
            sign_in: None,
            directory: None,
        },
        CloudStatusView::Disconnected { sign_in } => NessaCloudStatus {
            state: "disconnected".into(),
            account: None,
            sign_in: sign_in.map(to_wire_sign_in),
            directory: None,
        },
        CloudStatusView::Connected { account, sign_in } => NessaCloudStatus {
            state: "connected".into(),
            account: Some(to_wire_account(account)),
            sign_in: sign_in.map(to_wire_sign_in),
            directory,
        },
    }
}

fn map_error_code(error: CloudError) -> NessaCloudErrorCode {
    match error {
        CloudError::VaultLocked => NessaCloudErrorCode::VaultLocked,
        CloudError::StorageUnavailable => NessaCloudErrorCode::NessaCloudStorageUnavailable,
        CloudError::AuditUnavailable => NessaCloudErrorCode::NessaCloudAuditUnavailable,
        CloudError::CallbackUnavailable => NessaCloudErrorCode::NessaCloudCallbackUnavailable,
    }
}
