use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{
    load_conversation, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, RequestShape, VoiceRead, VoiceReadAnswer, VoiceReadFailure,
};
use crate::conversation::domain::Conversation;
use crate::voice::application::{
    ReadNamed, ReadOutcome, VoiceCaller, VoiceCalls, VoiceError, VoiceStatus as Status,
};
use crate::voice::decision::CallSetup;
use crate::voice::domain::{CallGrant, CallTransport, VoiceKey};
use nessa_auth::application::app_credential::is_app_principal;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::{
    limits::{
        MAX_VOICE_READ_OFFSET, MAX_VOICE_READ_PATH_CHARACTERS, MAX_VOICE_READ_QUERY_CHARACTERS,
    },
    shapes::{
        VoiceCall, VoiceCallLeaseParams, VoiceCallLeaseResult, VoiceCallPlace, VoiceErrorCode,
        VoiceReadArguments, VoiceReadParams, VoiceReadResult, VoiceReadTool, VoiceSaveKeyParams,
        VoiceStartCallParams, VoiceStatus, VoiceTransport,
    },
};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::shapes::EmptyResult;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::is_interaction_key;
use serde_json::json;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(voice) = state.accounts.voice.as_ref() else {
        return failure(&frame.id, VoiceErrorCode::VoiceNotConfigured.as_str());
    };
    let caller = caller(session);
    match frame.method.as_str() {
        "voice.status" | "voice.forgetKey" => {
            if frame.params != json!({}) {
                return failure(&frame.id, "invalid_request");
            }
            let answer = if frame.method == "voice.status" {
                voice.status()
            } else {
                voice.forget_key(caller).await
            };
            status_answer(&frame, answer)
        }
        "voice.saveKey" => {
            let Ok(params) = serde_json::from_value::<VoiceSaveKeyParams>(frame.params.clone())
            else {
                return failure(&frame.id, "invalid_request");
            };
            let Some(key) = VoiceKey::parse(params.key.as_bytes()) else {
                return failure(&frame.id, "invalid_request");
            };
            status_answer(&frame, voice.save_key(caller, key).await)
        }
        "voice.startCall" => {
            let Ok(params) = serde_json::from_value::<VoiceStartCallParams>(frame.params.clone())
            else {
                return failure(&frame.id, "invalid_request");
            };
            let started = match (params.conversation_id, params.place) {
                (Some(conversation_id), None) => {
                    if let Err(code) = admit_call(state, session, &conversation_id).await {
                        return failure(&frame.id, code);
                    }
                    voice
                        .start_call(caller, conversation_id)
                        .await
                        .map(|grant| (grant, None, None))
                }
                (None, Some(VoiceCallPlace::Decisions)) => {
                    let setup = match decisions_setup(state, session, &frame).await {
                        Ok(setup) => setup,
                        Err(code) => return failure(&frame.id, code),
                    };
                    let started = voice.start_decisions_call(caller, setup).await;
                    if started.is_ok() {
                        if let Some(service) = state.conversation.service.as_ref() {
                            let context = session.context();
                            service
                                .voice_lease_started(
                                    context.organization_id(),
                                    context.principal_id(),
                                )
                                .await;
                        }
                    }
                    started.map(|(grant, grant_id, lease_expires_at)| {
                        (grant, Some(grant_id), Some(lease_expires_at))
                    })
                }
                _ => return failure(&frame.id, "invalid_request"),
            };
            match started {
                Ok((grant, grant_id, lease_expires_at)) => {
                    success(&frame.id, &wire_call(grant, grant_id, lease_expires_at))
                }
                Err(error) => failure(&frame.id, code(error).as_str()),
            }
        }
        "voice.read" => {
            let Ok(params) = serde_json::from_value::<VoiceReadParams>(frame.params.clone()) else {
                return failure(&frame.id, "invalid_request");
            };
            if uuid::Uuid::parse_str(&params.grant_id).is_err()
                || !is_interaction_key(&params.ask_id)
            {
                return failure(&frame.id, "invalid_request");
            }
            read(state, session, voice, &caller, &frame, params).await
        }
        "voice.renewCall" => {
            let Ok(params) = serde_json::from_value::<VoiceCallLeaseParams>(frame.params.clone())
            else {
                return failure(&frame.id, "invalid_request");
            };
            if uuid::Uuid::parse_str(&params.grant_id).is_err() {
                return failure(&frame.id, "invalid_request");
            }
            match voice.renew_decisions_call(&caller, &params.grant_id) {
                Ok(expires_at) => success(&frame.id, &VoiceCallLeaseResult { expires_at }),
                Err(error) => failure(&frame.id, code(error).as_str()),
            }
        }
        "voice.endCall" => {
            let Ok(params) = serde_json::from_value::<VoiceCallLeaseParams>(frame.params.clone())
            else {
                return failure(&frame.id, "invalid_request");
            };
            if uuid::Uuid::parse_str(&params.grant_id).is_err() {
                return failure(&frame.id, "invalid_request");
            }
            match voice.end_decisions_call(&caller, &params.grant_id) {
                Ok(outcome) => {
                    if let (Some(ended_at_ms), Some(service)) = (
                        outcome.pause_ended_at_ms,
                        state.conversation.service.as_ref(),
                    ) {
                        let context = session.context();
                        match service
                            .record_call_pause_ended(
                                context.organization_id(),
                                context.principal_id(),
                                ended_at_ms,
                            )
                            .await
                        {
                            Ok(()) => voice.confirm_pause_ended(
                                context.organization_id(),
                                context.principal_id(),
                                ended_at_ms,
                            ),
                            Err(_) => return failure(&frame.id, UNAVAILABLE),
                        }
                    }
                    if outcome.audit_failed {
                        return failure(&frame.id, code(VoiceError::AuditUnavailable).as_str());
                    }
                    success(&frame.id, &EmptyResult {})
                }
                Err(error) => failure(&frame.id, code(error).as_str()),
            }
        }
        _ => failure(&frame.id, "unknown_method"),
    }
}

async fn admit_call(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    conversation_id: &str,
) -> Result<(), &'static str> {
    let Ok(id) = ConversationId::new(conversation_id) else {
        return Err("invalid_request");
    };
    super::read_access::admit_conversation(state, session, &id).await?;
    super::read_access::admit_command_target(state, session, &id, AccessAction::Act).await?;
    let Some((_, conversations, _)) = state.reads.passive_read.as_ref() else {
        return Err(ConversationErrorCode::ConversationsNotConfigured.as_str());
    };
    let found = load_conversation(conversations.as_ref(), &id)
        .await
        .map_err(|_| "temporarily_unavailable")?;
    if is_app_principal(session.context().principal_id()) {
        return admit_app(state, session, found.as_ref());
    }
    if found.is_some() {
        return Ok(());
    }
    admit_start(state, session).await
}

fn admit_app(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    found: Option<&Conversation>,
) -> Result<(), &'static str> {
    let policy = state
        .reads
        .conversation_access
        .as_deref()
        .ok_or("temporarily_unavailable")?;
    let conversation = found.ok_or("conversation_not_found")?;
    let context = session.context();
    let ask = AccessAsk::person(
        AccessAction::Act,
        conversation,
        context.organization_id(),
        context.principal_id(),
    );
    answer_of(policy.evaluate(&ask))
}

fn answer_of(decision: AccessDecision) -> Result<(), &'static str> {
    match decision {
        AccessDecision::Allow { .. } => Ok(()),
        AccessDecision::Deny(AccessDenial::Unavailable) => Err("temporarily_unavailable"),
        AccessDecision::Deny(_) => Err("conversation_not_found"),
    }
}

async fn admit_start(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), &'static str> {
    if super::owner_phone::admit_method(state, session, "conversation.create")
        .await?
        .is_some()
    {
        return Ok(());
    }
    let policy = state
        .reads
        .conversation_access
        .as_deref()
        .ok_or("temporarily_unavailable")?;
    let context = session.context();
    let binding = super::read_access::paired_binding(state, session).await?;
    let (subject, organization, owner) = match &binding {
        Some(binding) => (
            AccessSubject::PairedReader {
                organization: &binding.organization_id,
                signed_in_as: context.principal_id(),
                binding_owner: &binding.owner_id,
                receiver: &binding.receiver_id,
            },
            &binding.organization_id,
            &binding.owner_id,
        ),
        None => (
            AccessSubject::Person {
                organization: context.organization_id(),
                principal: context.principal_id(),
                app_namespace: context.app_namespace(),
            },
            context.organization_id(),
            context.principal_id(),
        ),
    };
    let ask = AccessAsk {
        subject,
        action: AccessAction::ChannelUse,
        resource: AccessResource::Channel {
            id: None,
            owner: &nessa_auth::domain::Owner::person(organization.clone(), owner.clone()),
            made_for: None,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    };
    answer_of(policy.evaluate(&ask))
}

fn status_answer(frame: &RequestFrame, answer: Result<Status, VoiceError>) -> OutgoingMessage {
    match answer {
        Ok(status) => success(
            &frame.id,
            &VoiceStatus {
                key_saved: status.key_saved,
                model: status.model.to_owned(),
            },
        ),
        Err(error) => failure(&frame.id, code(error).as_str()),
    }
}

fn caller(session: &AuthenticatedSession) -> VoiceCaller {
    let context = session.context();
    VoiceCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}

fn wire_call(
    grant: CallGrant,
    grant_id: Option<String>,
    lease_expires_at: Option<u64>,
) -> VoiceCall {
    VoiceCall {
        transport: match grant.transport {
            CallTransport::WebRtc => VoiceTransport::Webrtc,
            CallTransport::Scripted => VoiceTransport::Scripted,
        },
        call_url: grant.call_url,
        client_secret: grant.client_secret,
        expires_at: grant.expires_at_ms,
        model: grant.model,
        grant_id,
        lease_expires_at,
    }
}

async fn decisions_setup(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<CallSetup, &'static str> {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ConversationErrorCode::ConversationsNotConfigured.as_str())?;
    let conversation_caller = super::conversation::caller(session, frame.id.clone());
    match service.decisions_for_call(&conversation_caller).await {
        Ok(decisions) => {
            let mut admitted = Vec::with_capacity(decisions.len());
            for decision in decisions {
                if super::read_access::admit_conversation(state, session, &decision.conversation_id)
                    .await
                    .is_ok()
                {
                    admitted.push(decision);
                }
            }
            Ok(CallSetup::decisions(&admitted))
        }
        Err(VoiceReadFailure::NotWaiting) => Err(VoiceErrorCode::DecisionNotWaiting.as_str()),
        Err(VoiceReadFailure::NotFound) => {
            Err(ConversationErrorCode::ConversationNotFound.as_str())
        }
        Err(VoiceReadFailure::Unavailable) => Err("temporarily_unavailable"),
    }
}

async fn read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    voice: &VoiceCalls,
    caller: &VoiceCaller,
    frame: &RequestFrame,
    params: VoiceReadParams,
) -> OutgoingMessage {
    let tool = params.tool.as_str();
    let arguments = bounded(params.arguments);
    let named = ReadNamed {
        tool,
        target: arguments
            .as_ref()
            .ok()
            .and_then(|arguments| match params.tool {
                VoiceReadTool::SearchFiles => arguments.query.as_deref(),
                VoiceReadTool::ReadChat | VoiceReadTool::ListChanges => None,
                _ => Some(arguments.path.as_deref().unwrap_or_default()),
            }),
        offset: arguments
            .as_ref()
            .ok()
            .and_then(|arguments| arguments.offset),
    };
    let grant_live = voice.has_decisions_grant(caller, &params.grant_id);
    let decided = match &arguments {
        Ok(arguments) => {
            decide_read(
                state,
                session,
                frame,
                grant_live,
                &params.ask_id,
                params.tool,
                arguments,
            )
            .await
        }
        Err(code) => Err(*code),
    };
    let conversation_id = decided.as_ref().ok().map(|(id, _)| id.to_string());
    let outcome = match &decided {
        Ok((
            _,
            VoiceReadAnswer {
                refused: Some(code),
                ..
            },
        )) => ReadOutcome::Refused(code),
        Ok(_) => ReadOutcome::Answered,
        Err(_) if !grant_live => ReadOutcome::NoGrant,
        Err(UNAVAILABLE) => ReadOutcome::Unavailable,
        Err(code) => ReadOutcome::Refused(code),
    };
    if let Err(error) = voice.record_read(
        caller,
        &params.grant_id,
        conversation_id.as_deref(),
        &params.ask_id,
        named,
        outcome,
    ) {
        return failure(&frame.id, code(error).as_str());
    }
    match decided {
        Ok((_, found)) => success(
            &frame.id,
            &VoiceReadResult {
                text: found.text,
                next: found.next,
            },
        ),
        Err(refusal) => failure(&frame.id, refusal),
    }
}

const UNAVAILABLE: &str = "temporarily_unavailable";

fn bounded(arguments: VoiceReadArguments) -> Result<VoiceReadArguments, &'static str> {
    let path_fits = arguments
        .path
        .as_ref()
        .is_none_or(|path| path.chars().count() <= MAX_VOICE_READ_PATH_CHARACTERS);
    let query_fits = arguments.query.as_ref().is_none_or(|query| {
        !query.is_empty() && query.chars().count() <= MAX_VOICE_READ_QUERY_CHARACTERS
    });
    let offset_fits = arguments
        .offset
        .is_none_or(|offset| offset <= MAX_VOICE_READ_OFFSET as u64);
    if path_fits && query_fits && offset_fits {
        Ok(arguments)
    } else {
        Err("invalid_request")
    }
}

async fn decide_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
    grant_live: bool,
    ask_id: &str,
    tool: VoiceReadTool,
    arguments: &VoiceReadArguments,
) -> Result<(ConversationId, VoiceReadAnswer), &'static str> {
    if !grant_live {
        return Err(VoiceErrorCode::VoiceGrantUnknown.as_str());
    }
    let service = state.conversation.service.as_ref().ok_or(UNAVAILABLE)?;
    let path = arguments.path.clone().unwrap_or_default();
    let offset = usize::try_from(arguments.offset.unwrap_or(0)).unwrap_or(usize::MAX);
    let request = match tool {
        VoiceReadTool::ReadChat => VoiceRead::Chat { skip: offset },
        VoiceReadTool::ListChanges => VoiceRead::Changes,
        VoiceReadTool::ReadChange => VoiceRead::Change { path, offset },
        VoiceReadTool::ListFiles => VoiceRead::Files { path },
        VoiceReadTool::ReadFile => VoiceRead::File { path, offset },
        VoiceReadTool::SearchFiles => match &arguments.query {
            Some(query) if !query.trim().is_empty() => VoiceRead::Search {
                query: query.clone(),
            },
            _ => return Err("invalid_request"),
        },
    };
    let conversation_caller = super::conversation::caller(session, frame.id.clone());
    let map_failure = |failure| match failure {
        VoiceReadFailure::NotWaiting => VoiceErrorCode::DecisionNotWaiting.as_str(),
        VoiceReadFailure::NotFound => ConversationErrorCode::ConversationNotFound.as_str(),
        VoiceReadFailure::Unavailable => UNAVAILABLE,
    };
    let conversation_id = service
        .ask_conversation(&conversation_caller, ask_id)
        .await
        .map_err(map_failure)?;
    super::read_access::admit_conversation(state, session, &conversation_id).await?;
    let answer = service
        .voice_read(&conversation_caller, &conversation_id, ask_id, request)
        .await
        .map_err(map_failure)?;
    Ok((conversation_id, answer))
}

fn code(error: VoiceError) -> VoiceErrorCode {
    match error {
        VoiceError::VaultLocked => VoiceErrorCode::VaultLocked,
        VoiceError::KeyMissing => VoiceErrorCode::VoiceKeyMissing,
        VoiceError::DecisionNotWaiting => VoiceErrorCode::DecisionNotWaiting,
        VoiceError::GrantUnknown => VoiceErrorCode::VoiceGrantUnknown,
        VoiceError::KeyRejected => VoiceErrorCode::VoiceKeyRejected,
        VoiceError::Unreachable => VoiceErrorCode::VoiceUnreachable,
        VoiceError::StorageUnavailable => VoiceErrorCode::VoiceStorageUnavailable,
        VoiceError::AuditUnavailable => VoiceErrorCode::VoiceAuditUnavailable,
    }
}
