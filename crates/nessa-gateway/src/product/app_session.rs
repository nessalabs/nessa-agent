//! An installed app's own session on the Product socket.
//!
//! An app signs in with the credential the owner issued it
//! (`apps.issueCredential`), on the same `/session` route and handshake as
//! any client, so `@nessa/client` works unchanged. What it may then do is
//! decided here and nowhere else:
//!
//! ```text
//! request ──▶ a method the app dispatcher routes at all? ────────── no ──▶ forbidden
//!         ──▶ its params decode? ─────────────────────────────────── no ──▶ invalid_request
//!         ──▶ AdmitAppCall: credential still current? ──────────── no ──▶ close
//!             Cedar `appCredential.call` admits the method, with
//!             what the request asks for (`full`, a channel, an
//!             environment, linked files), for the operations
//!             the owner approved? ─────────────────────────────── no ──▶ forbidden
//!         ──▶ conversation handler, as the app's own principal
//! ```
//!
//! How much an app may keep and run is not decided here: the conversation
//! service asks Cedar (`appCredential.use`) where a create or a send takes
//! effect, and answers `app_limit_reached` itself (`principals`).
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::Message;
use axum::Error;
use futures_util::{Sink, Stream, StreamExt};
use nessa_auth::application::app_credential::AppCredentialBinding;
use nessa_auth::application::ports::{AccessError, CredentialEvidence};
use nessa_auth::application::session::{
    AdmitAppCall, AppCallAsk, AuthenticateAppSession, ReadCurrentAppSession, ScopedAppSession,
};
use nessa_protocol::product::generated::{ApprovalMode, AppsErrorCode, ConversationCreateParams};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use nessa_sdk::domain::agent_execution::executions::Initiation;
use nessa_timer::clock::{interval, timeout};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::Value;
use tokio::time::MissedTickBehavior;

use super::app_tabs::{self, TAB_OPEN};
use super::refusals::{from_handler, nothing_done};
use super::session_journal::SocketJournal;
use super::socket::{bounded_success, close_reason, close_session, refused_with, send};
use super::state::ProductRouteState;
use super::wire::ready_frame;
use crate::installed_apps::application::{AppCredentialAuthority, AppsError, InstalledApps};
use nessa_protocol::product_contract::generated::SessionCloseReason;

/// Every method the app dispatcher routes. Which of them a given app may
/// call is Cedar's (`appCredential.call`, policy `app_call.*`), from the
/// operations its owner approved; any other method is `forbidden`.
pub(super) const APP_METHODS: [&str; 21] = [
    "conversation.list",
    "conversation.read",
    "conversation.readEarlier",
    "conversation.receipt",
    "conversation.messageStatus",
    "conversation.create",
    "conversation.fork",
    "conversation.observe",
    "conversation.stop",
    "conversation.send",
    "conversation.steer",
    "issue.create",
    "issue.list",
    "issue.read",
    "artifact.save",
    TAB_OPEN,
    "record.list",
    "record.read",
    "record.write",
    "record.delete",
    "reference.open",
];

/// The app session `evidence` proves, when this gateway issues app
/// credentials at all (`None` when it does not).
pub(super) async fn authenticate(
    state: &ProductRouteState,
    evidence: &CredentialEvidence,
) -> Option<Result<ScopedAppSession, SignInRefused>> {
    let (apps, credentials) = authority(state)?;
    let signed_in = AuthenticateAppSession {
        credentials: credentials.sessions(),
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
    }
    .execute(evidence, &state.audience)
    .await;
    Some(match signed_in {
        Ok(session) => match standing(apps, session.binding().app()).await {
            Ok(()) => Ok(session),
            Err(NotAdmitted::Unavailable) => {
                Err(SignInRefused::Credential(AccessError::Unavailable))
            }
            Err(NotAdmitted::Refused(code)) => {
                Err(SignInRefused::App(Box::new(session), code.as_str()))
            }
        },
        Err(error) => Err(SignInRefused::Credential(error)),
    })
}

pub(super) enum SignInRefused {
    Credential(AccessError),
    App(Box<ScopedAppSession>, &'static str),
}

enum NotAdmitted {
    Refused(AppsErrorCode),
    Unavailable,
}

async fn standing(apps: &InstalledApps, app: &ExtensionAppId) -> Result<(), NotAdmitted> {
    apps.admits(app).await.map_err(|error| match error {
        AppsError::Blocked => NotAdmitted::Refused(AppsErrorCode::AppBlocked),
        AppsError::NotInstalled => NotAdmitted::Refused(AppsErrorCode::AppNotInstalled),
        _ => NotAdmitted::Unavailable,
    })
}

async fn still_admitted(apps: &InstalledApps, app: &ExtensionAppId) -> Result<(), AccessError> {
    standing(apps, app).await.map_err(|refused| match refused {
        NotAdmitted::Refused(_) => AccessError::Denied,
        NotAdmitted::Unavailable => AccessError::Unavailable,
    })
}

/// The app's binding as it stands now, or why its session must end.
async fn current(
    state: &ProductRouteState,
    session: &ScopedAppSession,
) -> Result<AppCredentialBinding, AccessError> {
    let Some((apps, credentials)) = authority(state) else {
        return Err(AccessError::CredentialRevoked);
    };
    timeout(state.settings.handshake_timeout(), async {
        still_admitted(apps, session.binding().app()).await?;
        ReadCurrentAppSession {
            credentials: credentials.sessions(),
            clock: state.clock.as_ref(),
        }
        .execute(session)
        .await
    })
    .await
    .map_err(|_| AccessError::Unavailable)?
}

fn authority(
    state: &ProductRouteState,
) -> Option<(&InstalledApps, &Arc<dyn AppCredentialAuthority>)> {
    let apps = state.accounts.apps.as_deref()?;
    Some((apps, apps.credentials()?))
}

/// Policy's answer to the app calling `method`, asking for `asks`, now:
/// `Ok(false)` refuses this one call, `Err` ends the session.
async fn admit(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    asks: &[AppCallAsk],
) -> Result<bool, AccessError> {
    timeout(state.settings.handshake_timeout(), async {
        app_admitted(state, session).await?;
        call_admitted(state, session, method, asks).await
    })
    .await
    .map_err(|_| AccessError::Unavailable)?
}

async fn app_admitted(
    state: &ProductRouteState,
    session: &ScopedAppSession,
) -> Result<(), AccessError> {
    let (apps, _) = authority(state).ok_or(AccessError::CredentialRevoked)?;
    still_admitted(apps, session.binding().app()).await
}

pub(super) async fn still_reaches(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    asks: &[AppCallAsk],
) -> Result<bool, AccessError> {
    timeout(
        state.settings.handshake_timeout(),
        call_admitted(state, session, method, asks),
    )
    .await
    .map_err(|_| AccessError::Unavailable)?
}

async fn call_admitted(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    asks: &[AppCallAsk],
) -> Result<bool, AccessError> {
    let (_, credentials) = authority(state).ok_or(AccessError::CredentialRevoked)?;
    match (AdmitAppCall {
        credentials: credentials.sessions(),
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
    })
    .execute(session, method, asks)
    .await
    {
        Ok(_) => Ok(true),
        Err(AccessError::Denied) => Ok(false),
        Err(error) => Err(error),
    }
}

async fn offered(
    state: &ProductRouteState,
    session: &ScopedAppSession,
) -> Result<Vec<String>, AccessError> {
    timeout(
        state.settings.handshake_timeout(),
        app_admitted(state, session),
    )
    .await
    .map_err(|_| AccessError::Unavailable)??;
    let mut methods = Vec::new();
    for method in APP_METHODS {
        if still_reaches(state, session, method, &[]).await? {
            methods.push(method.to_owned());
        }
    }
    Ok(methods)
}

/// Serve one app session, one request at a time, until the app goes, its
/// credential is revoked or expires, or the gateway closes.
pub(super) async fn serve<S>(
    mut socket: S,
    state: ProductRouteState,
    session: ScopedAppSession,
    request_id: String,
    client: String,
    journal: Arc<SocketJournal>,
) where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
{
    let write_timeout = state.settings.write_timeout();
    // The methods it is offered are the ones policy admits now.
    let methods = match offered(&state, &session).await {
        Ok(methods) => methods,
        Err(error) => {
            refused(&journal, &session, "session.authenticate", error);
            close_session(write_timeout, &mut socket, close_reason(error)).await;
            return;
        }
    };
    let ready = ready_frame(
        state.gateway_id().as_str(),
        session.app_identity(),
        Vec::new(),
        methods,
    );
    let response = bounded_success(&request_id, &ready);
    let accepted = response.is_success();
    if send(write_timeout, &mut socket, response).await.is_err() || !accepted {
        return;
    }
    tracing::info!(
        app = session.binding().app().as_str(),
        client = client.as_str(),
        "authenticated app session"
    );
    let mut recheck = interval(state.settings.current_state_interval());
    recheck.set_missed_tick_behavior(MissedTickBehavior::Delay);
    recheck.tick().await;
    let expiry = async {
        match session.expires_at() {
            Some(at) => loop {
                let remaining = at.saturating_sub(state.clock.unix_seconds());
                if remaining == 0 {
                    break;
                }
                crate::timer::clock::sleep(Duration::from_secs(remaining.min(3600))).await;
            },
            None => std::future::pending::<()>().await,
        }
    };
    tokio::pin!(expiry);
    let close = loop {
        let text = tokio::select! {
            _ = state.closed() => break Some(SessionCloseReason::TemporaryUnavailable),
            _ = &mut expiry => break Some(SessionCloseReason::CredentialExpired),
            _ = recheck.tick() => {
                if let Err(error) = current(&state, &session).await {
                    refused(&journal, &session, "session.recheck", error);
                    break Some(close_reason(error));
                }
                continue;
            }
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => text,
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break None,
                Some(Ok(_)) => continue,
            },
        };
        if text.len() > MAX_PAYLOAD_BYTES as usize {
            break None;
        }
        let Ok(mut frame) = RequestFrame::decode(&text) else {
            continue;
        };
        // Every request asks the credential store and policy again: a
        // revoked app is closed here, before anything it asked is done.
        if frame.kind != "req" || frame.id.is_empty() || frame.id.len() > 256 {
            let response = nothing_done(&frame.id, "invalid_request");
            if send(write_timeout, &mut socket, response).await.is_err() {
                break None;
            }
            continue;
        }
        let response = if !APP_METHODS.contains(&frame.method.as_str()) {
            journal.denied_to_app(&session, &frame.method, target(&frame));
            nothing_done(&frame.id, "forbidden")
        } else {
            let project = own_project(&state, &session).await;
            let project = project.as_deref();
            let asked = if frame.method == TAB_OPEN {
                app_tabs::asks(&state, &session, &frame, project).await
            } else {
                asks(&mut frame, project)
            };
            match asked {
                Err(code) => nothing_done(&frame.id, code),
                Ok(asks) => match admit(&state, &session, &frame.method, &asks).await {
                    Ok(true) => answer(&state, &session, &journal, frame, &client, project).await,
                    Ok(false) => {
                        journal.denied_to_app(&session, &frame.method, target(&frame));
                        let code = if frame.method == TAB_OPEN {
                            app_tabs::refusal(&state, &session, &asks).await
                        } else {
                            "forbidden"
                        };
                        nothing_done(&frame.id, code)
                    }
                    Err(error) => {
                        refused(&journal, &session, &frame.method, error);
                        break Some(close_reason(error));
                    }
                },
            }
        };
        if send(write_timeout, &mut socket, response).await.is_err() {
            break None;
        }
    };
    if let Some(reason) = close {
        close_session(write_timeout, &mut socket, reason).await;
    }
}

fn refused(journal: &SocketJournal, session: &ScopedAppSession, asked: &str, error: AccessError) {
    if error == AccessError::Denied {
        journal.denied_to_app(session, asked, None);
    }
}

async fn own_project(state: &ProductRouteState, session: &ScopedAppSession) -> Option<String> {
    let apps = state.accounts.apps.as_ref()?;
    let app = session.binding().app().clone();
    apps.read_setup(&app).await.ok()?.project_id
}

/// One admitted request's answer, as the app's own principal.
pub(super) async fn answer(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    journal: &SocketJournal,
    frame: RequestFrame,
    client: &str,
    own_project: Option<&str>,
) -> OutgoingMessage {
    let method = frame.method.clone();
    let target = target(&frame);
    let response = from_handler(
        &method,
        dispatch(state, session, journal, frame, client, own_project).await,
    );
    if refused_with(&response, "forbidden") || refused_a_change(&method, &response) {
        journal.denied_to_app(session, &method, target);
    }
    response
}

const MAX_TARGET_BYTES: usize = 128;

fn target(frame: &RequestFrame) -> Option<String> {
    let named = match frame.method.as_str() {
        "conversation.fork" => frame.params.get("sourceConversationId"),
        _ => frame.params.get("conversationId"),
    };
    named
        .and_then(Value::as_str)
        .filter(|id| id.len() <= MAX_TARGET_BYTES)
        .map(str::to_owned)
}

fn refused_a_change(method: &str, response: &OutgoingMessage) -> bool {
    [
        "conversation.create",
        "conversation.fork",
        "conversation.stop",
        "conversation.send",
        "conversation.steer",
    ]
    .contains(&method)
        && [
            "conversation_not_found",
            "conversation_deleted",
            "channel_not_found",
            "capabilities_refused",
            "app_limit_reached",
            "revoked",
        ]
        .iter()
        .any(|code| refused_with(response, code))
}

async fn dispatch(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    journal: &SocketJournal,
    frame: RequestFrame,
    client: &str,
    own_project: Option<&str>,
) -> OutgoingMessage {
    if frame.method == TAB_OPEN {
        return app_tabs::answer(state, session, &frame.id).await;
    }
    if frame.method == "artifact.save" {
        return super::app_artifacts::save(state, session, frame).await;
    }
    if frame.method == "reference.open" {
        return super::app_references::open(state, session, frame).await;
    }
    if frame.method.starts_with("record.") {
        return super::app_records::dispatch(state, session, frame).await;
    }
    if frame.method.starts_with("issue.") {
        let Some(project) = own_project else {
            return nothing_done(&frame.id, "forbidden");
        };
        return super::issues::dispatch_for_app(state, session, journal, project, frame).await;
    }
    super::conversation::dispatch_from(
        state,
        session.app_identity(),
        frame,
        Initiation::owner(),
        Some(client),
    )
    .await
}

/// What `frame` asks for beyond its method, for policy to decide
/// (`app_call.shape`), or `invalid_request` when its params do not decode.
/// A new conversation that names no approval mode is given `auto`, never
/// the gateway's default: an app cannot answer a review.
fn asks(
    frame: &mut RequestFrame,
    own_project: Option<&str>,
) -> Result<Vec<AppCallAsk>, &'static str> {
    let mut asks = Vec::new();
    match frame.method.as_str() {
        "conversation.create" => {
            let Ok(params) =
                serde_json::from_value::<ConversationCreateParams>(frame.params.clone())
            else {
                return Err("invalid_request");
            };
            match params.channel_id.as_deref() {
                None => {}
                Some(channel) if Some(channel) == own_project => asks.push(AppCallAsk::OwnProject),
                Some(_) => asks.push(AppCallAsk::Channel),
            }
            if params.environment.is_some() {
                asks.push(AppCallAsk::Environment);
            }
            match params.approval_mode {
                Some(ApprovalMode::Full) => asks.push(AppCallAsk::FullAccess),
                Some(_) => {}
                None => {
                    if let Value::Object(fields) = &mut frame.params {
                        fields.insert(
                            "approvalMode".into(),
                            Value::String(ApprovalMode::Auto.as_str().into()),
                        );
                    }
                }
            }
        }
        "issue.create" | "issue.list" | "issue.read" | "artifact.save" => {
            let named = frame.params.get("projectId").and_then(Value::as_str);
            match (named, own_project) {
                (Some(named), Some(own)) if named != own => asks.push(AppCallAsk::OtherProject),
                (_, Some(_)) => asks.push(AppCallAsk::OwnProject),
                (_, None) => asks.push(AppCallAsk::Channel),
            }
            if frame.method == "issue.create" && frame.params.get("startLead").is_some() {
                asks.push(AppCallAsk::StartLead);
            }
        }
        "conversation.send" | "conversation.steer" => {
            let links = |key: &str| {
                frame
                    .params
                    .get(key)
                    .and_then(Value::as_array)
                    .is_some_and(|linked| !linked.is_empty())
            };
            if links("files") || links("uploads") {
                asks.push(AppCallAsk::LinkedFiles);
            }
        }
        _ => {}
    }
    Ok(asks)
}

#[cfg(test)]
#[path = "../../tests/product/app_session.rs"]
mod tests;
