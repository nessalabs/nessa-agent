use super::{
    cloud_account::is_its_person,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::nessa_cloud::{
    application::{CloudCaller, CloudError, CloudSignInView, CloudStatusView},
    directory::domain::DirectoryState,
    domain::{CloudAccount, CloudTier, ConnectEnd, SignInProvider},
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    NessaCloudAccount, NessaCloudDirectoryState, NessaCloudErrorCode, NessaCloudProvider,
    NessaCloudSignInCause, NessaCloudSignInParams, NessaCloudSignInState, NessaCloudStatus,
    NessaCloudTier,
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
            if !frame.params.is_object() {
                return failure(&frame.id, NessaCloudErrorCode::InvalidRequest.as_str());
            }
            let Ok(params) = serde_json::from_value::<NessaCloudSignInParams>(frame.params) else {
                return failure(&frame.id, NessaCloudErrorCode::InvalidRequest.as_str());
            };
            connections
                .start_sign_in(caller, params.provider.map(map_wire_provider))
                .await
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

fn map_wire_provider(provider: NessaCloudProvider) -> SignInProvider {
    match provider {
        NessaCloudProvider::Google => SignInProvider::Google,
        NessaCloudProvider::Apple => SignInProvider::Apple,
        NessaCloudProvider::Github => SignInProvider::Github,
        NessaCloudProvider::Email => SignInProvider::Email,
    }
}

fn to_wire_provider(provider: SignInProvider) -> NessaCloudProvider {
    match provider {
        SignInProvider::Google => NessaCloudProvider::Google,
        SignInProvider::Apple => NessaCloudProvider::Apple,
        SignInProvider::Github => NessaCloudProvider::Github,
        SignInProvider::Email => NessaCloudProvider::Email,
    }
}

fn to_wire_tier(tier: CloudTier) -> NessaCloudTier {
    match tier {
        CloudTier::Free => NessaCloudTier::Free,
        CloudTier::Pro => NessaCloudTier::Pro,
        CloudTier::Max => NessaCloudTier::Max,
        CloudTier::Custom => NessaCloudTier::Custom,
    }
}

fn to_wire_cause(end: ConnectEnd) -> NessaCloudSignInCause {
    match end {
        ConnectEnd::Denied => NessaCloudSignInCause::Denied,
        ConnectEnd::Expired => NessaCloudSignInCause::Expired,
        ConnectEnd::Rejected => NessaCloudSignInCause::Rejected,
        ConnectEnd::VaultLocked => NessaCloudSignInCause::VaultLocked,
        ConnectEnd::StoreUnavailable => NessaCloudSignInCause::NessaCloudStorageUnavailable,
        ConnectEnd::AuditUnavailable => NessaCloudSignInCause::NessaCloudAuditUnavailable,
    }
}

fn to_wire_sign_in(sign_in: CloudSignInView) -> NessaCloudSignInState {
    match sign_in {
        CloudSignInView::Waiting { url, provider, .. } => NessaCloudSignInState {
            state: "waiting".into(),
            url: (!url.is_empty()).then_some(url),
            provider: provider.map(to_wire_provider),
            cause: None,
            run_id: None,
        },
        CloudSignInView::Failed { cause, run } => NessaCloudSignInState {
            state: "failed".into(),
            url: None,
            provider: None,
            cause: Some(to_wire_cause(cause)),
            run_id: run.map(|run| run.as_str().to_owned()),
        },
    }
}

fn to_wire_account(account: CloudAccount) -> NessaCloudAccount {
    NessaCloudAccount {
        user_id: account.user_id().to_owned(),
        username: account.username().map(str::to_owned),
        email: account.email().map(str::to_owned),
        tier: to_wire_tier(account.tier()),
        expires_at: account.expires_at_seconds(),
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
