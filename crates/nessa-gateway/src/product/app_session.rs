use std::sync::Arc;
use std::time::Duration;

use crate::product::method_list::ProductMethod;
use axum::extract::ws::Message;
use axum::Error;
use futures_util::{Sink, Stream, StreamExt};
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_auth::application::app_credential::AppCredentialBinding;
use nessa_auth::application::ports::{AccessError, CredentialEvidence};
use nessa_auth::application::session::{
    AdmitAppCall, AppCallAsk, AppCallFacts, AuthenticateAppSession, AuthenticatedSession,
    ReadCurrentAppSession, ScopedAppSession,
};
use nessa_contract_machines::shapes::{AgentRuntimeCommandErrorCode, ComputeErrorCode};
use nessa_contract_people::shapes::ShareErrorCode;
use nessa_contract_sessions::shapes::{ConversationCreateParams, VoiceErrorCode};
use nessa_contract_work::shapes::AppsErrorCode;
use nessa_product_values::shapes::{ApprovalMode, ChannelErrorCode};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use nessa_timer::clock::{interval, timeout};
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::{AppMethodRight, AppRightAccess, AppRightGroup, AppRightReach};
use serde_json::Value;
use tokio::time::MissedTickBehavior;

use super::app_tabs;
use super::refusals::{from_handler, nothing_done};
use super::request_runs::refusal;
use super::session_journal::SocketJournal;
use super::socket::{bounded, bounded_success, close_reason, close_session, send};
use super::state::ProductRouteState;
use super::wire::ready_frame;
use nessa_installed_apps::application::{AppCredentialAuthority, AppsError, InstalledApps};
use nessa_product_values::shapes::SessionCloseReason;

mod way_in;

pub(super) use self::way_in::AppCall;
use self::way_in::{Asking, Stopped};

pub(super) fn right_of(method: &str) -> Option<AppMethodRight> {
    ProductMethod::parse(method).and_then(ProductMethod::right)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Asked {
    pub(super) reach: AppRightReach,
    pub(super) asks: Vec<AppCallAsk>,
}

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

async fn admit(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    call: AppCallFacts<'_>,
) -> Result<bool, AccessError> {
    timeout(state.settings.handshake_timeout(), async {
        app_admitted(state, session).await?;
        call_admitted(state, session, call).await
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

fn always_asks(method: &str) -> &'static [AppCallAsk] {
    match method {
        "voice.startCall" => &[AppCallAsk::StartCall],
        _ => &[],
    }
}

pub(super) async fn still_reaches(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    reach: AppRightReach,
) -> Result<bool, AccessError> {
    still_admits(state, session, method, reach, always_asks(method)).await
}

pub(super) async fn still_admits(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    reach: AppRightReach,
    asks: &[AppCallAsk],
) -> Result<bool, AccessError> {
    let Some(right) = right_of(method) else {
        return Ok(false);
    };
    timeout(
        state.settings.handshake_timeout(),
        call_admitted(
            state,
            session,
            AppCallFacts {
                method,
                right,
                reach,
                asks,
            },
        ),
    )
    .await
    .map_err(|_| AccessError::Unavailable)?
}

async fn call_admitted(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    call: AppCallFacts<'_>,
) -> Result<bool, AccessError> {
    let (_, credentials) = authority(state).ok_or(AccessError::CredentialRevoked)?;
    match (AdmitAppCall {
        credentials: credentials.sessions(),
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
    })
    .execute(session, call)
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
    for method in ProductMethod::ALL {
        let Some(right) = method.right() else {
            continue;
        };
        if still_reaches(state, session, method.as_str(), right.reach).await? {
            methods.push(method.as_str().to_owned());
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
        let response = if let Some(right) = right_of(&frame.method) {
            let asking = Asking::read(&state, &session, &mut frame, right).await;
            let method = frame.method.clone();
            let answered = if state.areas.routes().answers(&method) {
                way_in::answer(&state, &session, &journal, frame, &asking).await
            } else {
                match asking.admit(&state, &session, &method).await {
                    Ok(()) => {
                        let project = asking.project.as_deref();
                        Ok(answer(&state, &session, &journal, frame, &client, project).await)
                    }
                    Err(Stopped::Refused(code)) => Ok(nothing_done(&frame.id, code)),
                    Err(Stopped::Denied(code)) => {
                        journal.denied_to_app(&session, &method, target(&frame));
                        Ok(nothing_done(&frame.id, code))
                    }
                    Err(Stopped::SessionEnds(error)) => Err(error),
                }
            };
            match answered {
                Ok(response) => response,
                Err(error) => {
                    refused(&journal, &session, &method, error);
                    break Some(close_reason(error));
                }
            }
        } else {
            journal.denied_to_app(&session, &frame.method, target(&frame));
            nothing_done(&frame.id, "forbidden")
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
    let id = frame.id.clone();
    let method = frame.method.clone();
    let target = target(&frame);
    if let Err(code) = keep_call(session, journal, &method, target.clone()).await {
        return nothing_done(&id, code);
    }
    let response = from_handler(
        &method,
        bounded(
            &id,
            dispatch(state, session, journal, frame, client, own_project).await,
        ),
    );
    if refusal(&response).is_some_and(|code| is_journaled(&method, code)) {
        journal.denied_to_app(session, &method, target);
    }
    keep_opened(session, journal, &method, &response).await;
    response
}

async fn keep_call(
    session: &ScopedAppSession,
    journal: &SocketJournal,
    method: &str,
    target: Option<String>,
) -> Result<(), &'static str> {
    if !keeps_each_call(method) {
        return Ok(());
    }
    journal
        .allowed_to_app(session, method, target)
        .await
        .map_err(|_| "audit_unavailable")
}

async fn keep_opened(
    session: &ScopedAppSession,
    journal: &SocketJournal,
    method: &str,
    response: &OutgoingMessage,
) {
    let Some(opened) = opened_terminal(method, response) else {
        return;
    };
    if let Err(error) = journal.allowed_to_app(session, method, Some(opened)).await {
        tracing::warn!(target: "nessa::terminal", ?error, "the opened terminal was not kept");
    }
}

fn opened_terminal(method: &str, response: &OutgoingMessage) -> Option<String> {
    match response {
        OutgoingMessage::Response(frame) if method == "terminal.open" => frame
            .payload
            .as_ref()?
            .pointer("/terminal/terminalId")?
            .as_str()
            .map(str::to_owned),
        _ => None,
    }
}

fn keeps_each_call(method: &str) -> bool {
    right_of(method).is_some_and(|right| {
        right.group == AppRightGroup::Terminals && right.access == AppRightAccess::Change
    })
}

const MAX_TARGET_BYTES: usize = 128;

fn target(frame: &RequestFrame) -> Option<String> {
    let scope = |field: &str| {
        frame
            .params
            .pointer(&format!("/scope/{field}"))
            .and_then(Value::as_str)
    };
    if matches!(frame.method.as_str(), "budget.set" | "budget.remove") {
        let kind = scope("kind")?;
        let named = scope("id").map_or(kind.to_owned(), |id| format!("{kind}:{id}"));
        return (named.len() <= MAX_TARGET_BYTES).then_some(named);
    }
    if right_of(&frame.method).is_some_and(|right| right.group == AppRightGroup::Compute) {
        let named = |field: &str| frame.params.get(field).and_then(Value::as_str);
        let cloud = named("cloud")?;
        let target = named("group").map_or(cloud.to_owned(), |group| format!("{cloud}:{group}"));
        return (target.len() <= MAX_TARGET_BYTES).then_some(target);
    }
    let named = match frame.method.as_str() {
        "conversation.fork" => frame.params.get("sourceConversationId"),
        "project.rules" => frame.params.get("projectId"),
        "remote.remove" => frame.params.get("id"),
        "cloud.choose" => frame.params.get("cloud"),
        "cloud.boxes.wake" | "cloud.boxes.sleep" | "cloud.boxes.rename" | "cloud.boxes.delete" => {
            frame.params.get("boxId")
        }
        "artifact.delete" => frame.params.get("artifactId"),
        "share.grant" | "share.revoke" | "share.list" => frame.params.pointer("/resource/id"),
        "terminal.open" => frame
            .params
            .get("conversationId")
            .or_else(|| frame.params.get("channelId")),
        method if method.starts_with("terminal.") => frame.params.get("terminalId"),
        "workspace.arrange" => frame.params.pointer("/action/conversationId"),
        method if method.starts_with("agents.") => frame.params.get("agent"),
        "channel.create" => frame
            .params
            .get("folder")
            .or_else(|| frame.params.get("name")),
        method if method.starts_with("channel.") => frame.params.get("channelId"),
        _ => frame.params.get("conversationId"),
    };
    named
        .and_then(Value::as_str)
        .filter(|id| id.len() <= MAX_TARGET_BYTES)
        .map(str::to_owned)
}

fn is_journaled(method: &str, refused: &str) -> bool {
    if keeps_each_call(method) {
        return refused != "terminal_unavailable";
    }
    refused == "forbidden" || refuses_a_change(method, refused)
}

fn refuses_a_change(method: &str, refused: &str) -> bool {
    let codes: &[&str] = match right_of(method) {
        Some(AppMethodRight {
            group: AppRightGroup::Chats | AppRightGroup::Artifacts,
            access: AppRightAccess::Change,
            ..
        }) => &[
            "artifact_not_found",
            "conversation_not_found",
            "conversation_deleted",
            "channel_not_found",
            "capabilities_refused",
            "app_limit_reached",
            "revoked",
        ],
        Some(AppMethodRight {
            group: AppRightGroup::Agents,
            access: AppRightAccess::Change,
            ..
        }) => &[
            AgentRuntimeCommandErrorCode::AgentExecutableInvalid.as_str(),
            AgentRuntimeCommandErrorCode::AgentRuntimeManaged.as_str(),
            AgentRuntimeCommandErrorCode::LaunchChanged.as_str(),
            AgentRuntimeCommandErrorCode::NotACatalogAgent.as_str(),
            AgentRuntimeCommandErrorCode::RateLimited.as_str(),
        ],
        Some(AppMethodRight {
            group: AppRightGroup::Projects,
            access: AppRightAccess::Change,
            ..
        }) => &[
            "conversation_not_found",
            ChannelErrorCode::ChannelFolderNotFound.as_str(),
            ChannelErrorCode::ChannelFolderRefused.as_str(),
            ChannelErrorCode::ChannelFolderNotADirectory.as_str(),
            ChannelErrorCode::ChannelFolderTooLarge.as_str(),
            ChannelErrorCode::ChannelRequestConflict.as_str(),
            ChannelErrorCode::OwnerRequired.as_str(),
            ChannelErrorCode::ChannelLimitReached.as_str(),
            ChannelErrorCode::ChannelResourceNotFound.as_str(),
        ],
        Some(AppMethodRight {
            group: AppRightGroup::Devices,
            access: AppRightAccess::Change,
            ..
        }) => &[
            "remote_not_found",
            "cloud_box_not_found",
            "cloud_box_not_active",
            "cloud_box_active_work",
            "cloud_box_in_use",
            "cloud_box_stopping",
            "cloud_box_admission_refused",
            "cloud_not_configured",
            "remote_not_configured",
            "vault_locked",
        ],
        Some(AppMethodRight {
            group: AppRightGroup::Sharing,
            access: AppRightAccess::Change,
            ..
        }) => &[
            ShareErrorCode::ShareNotFound.as_str(),
            ShareErrorCode::ShareSubjectNotFound.as_str(),
        ],
        Some(AppMethodRight {
            group: AppRightGroup::Compute,
            access: AppRightAccess::Change,
            ..
        }) => &[
            ComputeErrorCode::ComputeNotConfigured.as_str(),
            ComputeErrorCode::ComputeNotConnected.as_str(),
            ComputeErrorCode::ComputeInUse.as_str(),
            ComputeErrorCode::ComputeKeyRefused.as_str(),
            ComputeErrorCode::ComputeNotFound.as_str(),
            ComputeErrorCode::ComputeAccountRefused.as_str(),
            ComputeErrorCode::ComputeShapeNotOffered.as_str(),
            ComputeErrorCode::ComputeOutOfBounds.as_str(),
            ComputeErrorCode::ComputeGroupDiffers.as_str(),
            ComputeErrorCode::ComputeJobDiffers.as_str(),
            ComputeErrorCode::ComputeRejected.as_str(),
            ComputeErrorCode::VaultLocked.as_str(),
        ],
        Some(AppMethodRight {
            group: AppRightGroup::Voice,
            access: AppRightAccess::Change,
            ..
        }) => &[
            "conversation_not_found",
            VoiceErrorCode::VoiceKeyMissing.as_str(),
            VoiceErrorCode::VaultLocked.as_str(),
        ],
        _ => &[],
    };
    codes.contains(&refused)
}

async fn dispatch(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    journal: &SocketJournal,
    frame: RequestFrame,
    client: &str,
    own_project: Option<&str>,
) -> OutgoingMessage {
    let Some((method, right)) = ProductMethod::parse(&frame.method)
        .and_then(|method| method.right().map(|right| (method, right)))
    else {
        return nothing_done(&frame.id, "forbidden");
    };
    let app = session.app_identity();
    match right.group {
        AppRightGroup::Agents => super::socket::agents(state, app, method, frame).await,
        AppRightGroup::Artifacts => match method {
            ProductMethod::ArtifactSave => super::app_artifacts::save(state, session, frame).await,
            ProductMethod::ArtifactRead => {
                super::attachment::dispatch_read(state, app, frame).await
            }
            ProductMethod::ArtifactLibrary => {
                super::artifact_library::dispatch(state, app, frame).await
            }
            ProductMethod::AttachmentBegin => super::attachment::dispatch(state, app, frame).await,
            ProductMethod::AttachmentWrite => super::attachment::dispatch_write(state, frame).await,
            ProductMethod::ArtifactDelete => super::artifacts::dispatch(state, app, frame).await,
            _ => in_chats(state, app, frame, client).await,
        },
        AppRightGroup::Compute => super::compute::dispatch(state, app, frame).await,
        AppRightGroup::Devices => match method {
            ProductMethod::RemoteList | ProductMethod::RemoteRemove => {
                super::remote::dispatch(state, app, frame)
            }
            ProductMethod::CloudRead | ProductMethod::CloudChoose => {
                super::cloud::dispatch(state, app, frame).await
            }
            ProductMethod::ServerHealth
            | ProductMethod::ServerReach
            | ProductMethod::ServerActivity
            | ProductMethod::DevicesList => super::socket::server_facts(state, method, frame).await,
            _ => super::cloud_boxes::dispatch(state, app, frame).await,
        },
        AppRightGroup::Workspace if method == ProductMethod::TabOpen => {
            app_tabs::answer(state, session, &frame.id).await
        }
        AppRightGroup::Sharing => {
            let person = session.binding().person();
            super::shares::dispatch(state, app, Some(person), frame).await
        }
        AppRightGroup::Terminals => {
            let link = state.terminals.hub.as_ref().map(|hub| {
                let as_principal = |principal: &str| crate::terminal::TerminalOwner {
                    organization: app.context().organization_id().as_str().to_owned(),
                    principal: principal.to_owned(),
                };
                let owner = as_principal(session.binding().person().as_str());
                hub.connect_as(owner, as_principal(app.context().principal_id().as_str()))
                    .0
            });
            super::terminal::dispatch(state, app, frame, link.as_ref()).await
        }
        AppRightGroup::Voice => super::voice::dispatch(state, app, frame).await,
        AppRightGroup::Workspace if method == ProductMethod::ReferenceOpen => {
            super::app_references::open(state, session, frame).await
        }
        AppRightGroup::Workspace if method == ProductMethod::WorkspaceRead => {
            let person = session.binding().person();
            super::workspace::read(state, app, Some(person), frame).await
        }
        AppRightGroup::Workspace => {
            let person = session.binding().person();
            super::workspace::control(state, app, Some(person), frame).await
        }
        AppRightGroup::Records => nothing_done(&frame.id, "forbidden"),
        AppRightGroup::Issues => match own_project {
            Some(project) => {
                super::issues::dispatch_for_app(state, session, journal, project, frame).await
            }
            None => nothing_done(&frame.id, "forbidden"),
        },
        AppRightGroup::Projects => match method {
            ProductMethod::ChannelCreate if frame.params.get("issues").is_some() => {
                nothing_done(&frame.id, "forbidden")
            }
            ProductMethod::ChangesRead
            | ProductMethod::ChangesFile
            | ProductMethod::ChangesGuideRead
            | ProductMethod::ChangesGuideSet => super::changes::dispatch(state, app, frame).await,
            ProductMethod::ProjectRules => {
                super::conversation::dispatch_from(
                    state,
                    app,
                    frame,
                    Initiation::owner(),
                    Some(client),
                )
                .await
            }
            _ => super::channel::dispatch(state, app, frame).await,
        },
        AppRightGroup::Usage if method == ProductMethod::UsageSummary => {
            super::usage::dispatch(state, app, frame).await
        }
        AppRightGroup::Usage => super::budgets::dispatch(state, app, method, frame).await,
        AppRightGroup::Chats => in_chats(state, app, frame, client).await,
    }
}

async fn in_chats(
    state: &ProductRouteState,
    app: &AuthenticatedSession,
    frame: RequestFrame,
    client: &str,
) -> OutgoingMessage {
    super::conversation::dispatch_from(state, app, frame, Initiation::owner(), Some(client)).await
}

/// A new conversation that names no approval mode is given `auto`, never
/// the gateway's default: an app cannot answer a review.
fn asked(
    frame: &mut RequestFrame,
    right: AppMethodRight,
    own_project: Option<&str>,
) -> Result<Asked, &'static str> {
    let reach_of = |project: Option<&str>| {
        if project == own_project {
            AppRightReach::Own
        } else {
            AppRightReach::Everywhere
        }
    };
    let mut asked = Asked {
        reach: right.reach,
        asks: always_asks(&frame.method).to_vec(),
    };
    match frame.method.as_str() {
        "conversation.create" => {
            let Ok(params) =
                serde_json::from_value::<ConversationCreateParams>(frame.params.clone())
            else {
                return Err("invalid_request");
            };
            if let Some(channel) = params.channel_id.as_deref() {
                asked.reach = reach_of(Some(channel));
            }
            if params.environment.is_some() {
                asked.asks.push(AppCallAsk::Environment);
            }
            match params.approval_mode {
                Some(ApprovalMode::Full) => asked.asks.push(AppCallAsk::FullAccess),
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
            asked.reach = match own_project {
                Some(own) => reach_of(named.or(Some(own))),
                None => AppRightReach::Everywhere,
            };
            if frame.method == "issue.create" && frame.params.get("startLead").is_some() {
                asked.asks.push(AppCallAsk::StartLead);
            }
            if frame.method == "artifact.save" && asked.reach == AppRightReach::Everywhere {
                asked.asks.push(AppCallAsk::StartChat);
            }
        }
        "channel.create" => {
            if frame.params.get("approvalMode").and_then(Value::as_str)
                == Some(ApprovalMode::Full.as_str())
            {
                asked.asks.push(AppCallAsk::FullAccess);
            }
        }
        "channel.setCoordinator"
        | "channel.setDefaults"
        | "channel.folderPack"
        | "channel.folderRead"
        | "channel.icon"
        | "project.rules" => {
            let key = if frame.method == "project.rules" {
                "projectId"
            } else {
                "channelId"
            };
            let named = frame.params.get(key).and_then(Value::as_str);
            asked.reach = if own_project.is_some() && named == own_project {
                AppRightReach::Own
            } else {
                AppRightReach::Everywhere
            };
        }
        "voice.startCall" if frame.params.get("place").is_some() => {
            asked.asks.push(AppCallAsk::DecisionsCall);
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
                asked.asks.push(AppCallAsk::LinkedFiles);
            }
        }
        _ => {}
    }
    Ok(asked)
}

#[cfg(test)]
#[path = "../../tests/product/app_session.rs"]
mod tests;
