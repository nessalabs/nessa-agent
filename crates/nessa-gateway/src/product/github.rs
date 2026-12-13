//! The GitHub sign-in's wire commands: `github.status`, `github.connect`,
//! `github.cancel` and `github.disconnect`, translated into
//! [`GithubConnections`]. The socket has already asked Cedar for
//! `credential.manage` before these are reached. Every answer is the
//! sign-in as it stands, never its token.
use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::github::application::{
    GithubCaller, GithubConnections, GithubError, GithubReadError, GithubReadFailure,
};
use crate::github::domain::{ConnectEnd, GithubStatus, GithubUserRead};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    GithubAccount, GithubCode, GithubConnectEnd, GithubConnectState, GithubConnection,
    GithubErrorCode, GithubLiveEvents, GithubLiveEventsParams, GithubRepositoriesResult,
    GithubRepository,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde_json::json;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(github) = state.accounts.github.as_ref() else {
        return failure(&frame.id, GithubErrorCode::GithubNotConfigured.as_str());
    };
    // The command may wait behind another GitHub request while this connection
    // locks and unlocks. Carry the admitted unlock across that wait.
    let admitted_generation = state
        .accounts
        .vault
        .as_ref()
        .map(|vault| vault.vault.unlocked_generation());
    if admitted_generation == Some(None) {
        return failure(&frame.id, "vault_locked");
    }
    if frame.method != "github.liveEvents"
        && frame.method != "github.feed"
        && frame.method != "github.comments"
        && frame.method != "github.addComment"
        && frame.method != "github.reactComment"
        && frame.method != "github.pullFiles"
        && frame.method != "github.pullFileText"
        && frame.params != json!({})
    {
        return failure(&frame.id, "invalid_request");
    }
    if frame.method == "github.repositories" {
        return repositories(github, &frame).await;
    }
    if frame.method == "github.feed" {
        let reply = super::github_feed::feed(github, &frame, state.clock.unix_milliseconds()).await;
        if state
            .accounts
            .vault
            .as_ref()
            .map(|vault| vault.vault.unlocked_generation())
            != admitted_generation
        {
            return failure(&frame.id, "vault_locked");
        }
        return reply;
    }
    if frame.method == "github.comments"
        || frame.method == "github.addComment"
        || frame.method == "github.reactComment"
        || frame.method == "github.pullFiles"
        || frame.method == "github.pullFileText"
    {
        let reply = match frame.method.as_str() {
            "github.comments" => super::github_feed::comments(github, &frame).await,
            "github.addComment" => super::github_feed::add_comment(github, &frame).await,
            "github.reactComment" => super::github_feed::react_comment(github, &frame).await,
            "github.pullFiles" => super::github_feed::pull_files(github, &frame).await,
            "github.pullFileText" => super::github_feed::pull_file_text(github, &frame).await,
            _ => failure(&frame.id, "unknown_method"),
        };
        if state
            .accounts
            .vault
            .as_ref()
            .map(|vault| vault.vault.unlocked_generation())
            != admitted_generation
        {
            return failure(&frame.id, "vault_locked");
        }
        return reply;
    }
    let _change = github.changes.lock().await;
    let still_admitted = || {
        state
            .accounts
            .vault
            .as_ref()
            .map(|vault| vault.vault.unlocked_generation())
            == admitted_generation
    };
    if !still_admitted() {
        return failure(&frame.id, "vault_locked");
    }
    let caller = caller(session);
    let initiator=serde_json::to_string(&json!({"organizationId":caller.organization_id,"principalId":caller.principal_id,"credentialId":caller.credential_id})).expect("caller is serializable");
    if frame.method == "github.liveEvents" {
        let Ok(params) = serde_json::from_value::<GithubLiveEventsParams>(frame.params.clone())
        else {
            return failure(&frame.id, "invalid_request");
        };
        let Some(live) = &github.live else {
            return failure(&frame.id, "github_live_unavailable");
        };
        let Some(generation) = admitted_generation.flatten() else {
            return failure(&frame.id, "vault_locked");
        };
        if let Err(error) = live
            .set(
                generation,
                params.enabled,
                &initiator,
                params.accept_gaps.unwrap_or(false),
            )
            .await
        {
            return failure(&frame.id, relay_code(&error));
        }
        if !still_admitted() {
            return failure(&frame.id, "vault_locked");
        }
    }
    if frame.method == "github.disconnect" {
        if let Some(live) = &github.live {
            let Some(generation) = admitted_generation.flatten() else {
                return failure(&frame.id, "vault_locked");
            };
            if let Err(error) = live.set(generation, false, &initiator, false).await {
                return failure(&frame.id, relay_code(&error));
            }
            if !still_admitted() {
                return failure(&frame.id, "vault_locked");
            }
        }
    }
    let answer = match frame.method.as_str() {
        "github.status" | "github.liveEvents" => Ok(github.connections.status()),
        "github.connect" => github.connections.connect(caller).await,
        "github.cancel" => github.connections.cancel(caller).await,
        "github.disconnect" => github.connections.disconnect(caller).await,
        _ => return failure(&frame.id, "unknown_method"),
    };
    match answer {
        Ok(status) => {
            let mut wire = connection(status, &github.install_url);
            if let Some(live) = &github.live {
                match live.status().await {
                    Ok((enabled, repositories, gaps)) => {
                        wire.live_events = Some(GithubLiveEvents {
                            enabled,
                            repositories: repositories as u64,
                            gaps: gaps as u64,
                        })
                    }
                    Err(error) => return failure(&frame.id, relay_code(&error)),
                }
            }
            success(&frame.id, &wire)
        }
        Err(error) => failure(&frame.id, code(error).as_str()),
    }
}

/// The repositories the signed-in person's installations of the app reach,
/// for choosing a project's issue source: GET reads only, the first
/// thousand, and whether that was all of them.
async fn repositories(github: &GithubRoutes, frame: &RequestFrame) -> OutgoingMessage {
    const MOST: usize = 1000;
    let read = |read| github.connections.read_user(read);
    let failed = |error: GithubReadError| {
        let code = match error {
            GithubReadError::NotConnected => GithubErrorCode::GithubNotConnected,
            GithubReadError::Api(GithubReadFailure::Unauthorized) => {
                GithubErrorCode::GithubNotConnected
            }
            _ => GithubErrorCode::GithubUnreachable,
        };
        failure(&frame.id, code.as_str())
    };
    let installations = match read(GithubUserRead::Installations).await {
        Ok(value) => value,
        Err(error) => return failed(error),
    };
    let Some(listed) = installations["installations"].as_array() else {
        return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
    };
    let mut complete = installations["total_count"].as_u64() == Some(listed.len() as u64);
    let mut repositories: Vec<GithubRepository> = Vec::new();
    'installations: for installation in listed {
        if !installation["suspended_at"].is_null() {
            continue;
        }
        let Some(id) = installation["id"].as_u64() else {
            return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
        };
        for page in 1..=10 {
            let answer = match read(GithubUserRead::InstallationRepositories {
                installation: id,
                page,
            })
            .await
            {
                Ok(value) => value,
                Err(error) => return failed(error),
            };
            let Some(found) = answer["repositories"].as_array() else {
                return failure(&frame.id, GithubErrorCode::GithubUnreachable.as_str());
            };
            for repository in found {
                let (Some(id), Some(full_name)) =
                    (repository["id"].as_u64(), repository["full_name"].as_str())
                else {
                    continue;
                };
                if repositories.iter().any(|known| known.id == id) {
                    continue;
                }
                if repositories.len() == MOST {
                    complete = false;
                    break 'installations;
                }
                repositories.push(GithubRepository {
                    id,
                    full_name: full_name.to_owned(),
                    private: repository["private"].as_bool().unwrap_or(false),
                    archived: repository["archived"].as_bool().unwrap_or(false),
                });
            }
            if found.len() < 100 {
                break;
            }
            if page == 10 {
                complete = false;
            }
        }
    }
    repositories.sort_by_key(|repository| repository.full_name.to_lowercase());
    let answer = within_one_frame(
        &frame.id,
        GithubRepositoriesResult {
            repositories,
            complete,
            install_url: github.install_url.clone(),
        },
    );
    success(&frame.id, &answer)
}

/// The repositories that fit one answer on the socket, the first by name;
/// the rest are left off and the answer says it is not complete. Measured
/// as the answer is encoded, with its envelope, not counted by entries.
pub(super) fn within_one_frame(
    request_id: &str,
    mut answer: GithubRepositoriesResult,
) -> GithubRepositoriesResult {
    let empty = GithubRepositoriesResult {
        repositories: Vec::new(),
        complete: false,
        install_url: answer.install_url.clone(),
    };
    let Ok(empty) = success(request_id, &empty).to_wire_text() else {
        answer.repositories.clear();
        answer.complete = false;
        return answer;
    };
    let mut size = empty.len();
    let mut keep = 0;
    for (index, repository) in answer.repositories.iter().enumerate() {
        let Ok(row) = serde_json::to_string(repository) else {
            break;
        };
        size += row.len() + usize::from(index > 0);
        if size > MAX_PAYLOAD_BYTES as usize {
            break;
        }
        keep += 1;
    }
    if keep < answer.repositories.len() {
        answer.repositories.truncate(keep);
        answer.complete = false;
    }
    answer
}

/// What the github methods are given: the sign-in, and where its repositories
/// are chosen.
pub struct GithubRoutes {
    pub connections: std::sync::Arc<GithubConnections>,
    pub install_url: String,
    pub live: Option<std::sync::Arc<crate::github_relay::application::LiveEvents>>,
    pub changes: tokio::sync::Mutex<()>,
}

/// The authenticated caller, as each change's records name it.
fn caller(session: &AuthenticatedSession) -> GithubCaller {
    let context = session.context();
    GithubCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}

fn code(error: GithubError) -> GithubErrorCode {
    match error {
        GithubError::Unreachable => GithubErrorCode::GithubUnreachable,
        GithubError::Rejected => GithubErrorCode::GithubRejected,
        GithubError::StoreUnavailable => GithubErrorCode::GithubStorageUnavailable,
        GithubError::AuditUnavailable => GithubErrorCode::GithubAuditUnavailable,
    }
}

fn end(end: ConnectEnd) -> GithubConnectEnd {
    match end {
        ConnectEnd::Expired => GithubConnectEnd::Expired,
        ConnectEnd::Denied => GithubConnectEnd::Denied,
        ConnectEnd::Cancelled => GithubConnectEnd::Cancelled,
        ConnectEnd::Rejected => GithubConnectEnd::Rejected,
        ConnectEnd::Unreachable => GithubConnectEnd::Unreachable,
        ConnectEnd::StoreUnavailable => GithubConnectEnd::StoreUnavailable,
        ConnectEnd::AuditUnavailable => GithubConnectEnd::AuditUnavailable,
    }
}

pub(super) fn connection(status: GithubStatus, install_url: &str) -> GithubConnection {
    let mut wire = GithubConnection {
        live_events: None,
        state: GithubConnectState::SignedOut,
        account: None,
        code: None,
        last: None,
        unrecorded: None,
        install_url: install_url.to_owned(),
    };
    match status {
        GithubStatus::SignedOut { last, unrecorded } => {
            wire.last = last.map(end);
            wire.unrecorded = unrecorded.then_some(true);
        }
        GithubStatus::Connecting {
            user_code,
            verification_uri,
            expires_in_seconds,
        } => {
            wire.state = GithubConnectState::Connecting;
            wire.code = Some(GithubCode {
                user_code,
                verification_uri,
                expires_in_seconds,
            });
        }
        GithubStatus::Connected {
            account,
            unrecorded,
        } => {
            wire.unrecorded = unrecorded.then_some(true);
            wire.state = GithubConnectState::Connected;
            wire.account = Some(GithubAccount {
                id: account.id,
                login: account.login,
            });
        }
    }
    wire
}

fn relay_code(error: &crate::github_relay::domain::Failure) -> &'static str {
    use crate::github_relay::domain::Failure;
    match error {
        Failure::Capacity => "github_live_capacity",
        Failure::VaultLocked => "vault_locked",
        _ => "github_live_unavailable",
    }
}

#[cfg(test)]
#[path = "../../tests/product/github.rs"]
mod tests;
