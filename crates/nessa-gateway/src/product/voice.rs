//! The voice methods: `voice.status`, `voice.saveKey`, `voice.forgetKey`
//! (Cedar has admitted `credential.manage`) and `voice.startCall` (Cedar has
//! admitted `conversation.write`, and the caller is admitted to that one
//! conversation here), translated into [`VoiceCalls`]. No answer carries the
//! key.
use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{
    load_conversation, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, RequestShape,
};
use crate::conversation::application::{VoiceRead, VoiceReadAnswer, VoiceReadFailure};
use crate::voice::application::{
    DecisionScope, ReadNamed, ReadOutcome, VoiceCaller, VoiceCalls, VoiceError,
    VoiceStatus as Status,
};
use crate::voice::decision::CallSetup;
use crate::voice::domain::{CallGrant, CallTransport, VoiceKey};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::is_interaction_key;
use nessa_protocol::product::generated::{
    VoiceCall, VoiceErrorCode, VoiceReadArguments, VoiceReadParams, VoiceReadResult, VoiceReadTool,
    VoiceSaveKeyParams, VoiceStartCallParams, VoiceStatus, VoiceTransport, MAX_VOICE_READ_OFFSET,
    MAX_VOICE_READ_PATH_CHARACTERS, MAX_VOICE_READ_QUERY_CHARACTERS,
};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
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
            if params
                .ask_id
                .as_deref()
                .is_some_and(|ask| !is_interaction_key(ask))
            {
                return failure(&frame.id, "invalid_request");
            }
            if let Err(code) = admit_call(state, session, &params.conversation_id).await {
                return failure(&frame.id, code);
            }
            let started = match params.ask_id {
                None => voice
                    .start_call(caller, params.conversation_id)
                    .await
                    .map(|grant| (grant, None)),
                Some(ask_id) => {
                    match decision_setup(state, session, &frame, &params.conversation_id, &ask_id)
                        .await
                    {
                        Ok(setup) => voice
                            .start_decision_call(
                                caller,
                                DecisionScope {
                                    conversation_id: params.conversation_id,
                                    ask_id,
                                },
                                setup,
                            )
                            .await
                            .map(|(grant, grant_id)| (grant, Some(grant_id))),
                        Err(code) => return failure(&frame.id, code),
                    }
                }
            };
            match started {
                Ok((grant, grant_id)) => success(&frame.id, &wire_call(grant, grant_id)),
                Err(error) => failure(&frame.id, code(error).as_str()),
            }
        }
        "voice.read" => {
            let Ok(params) = serde_json::from_value::<VoiceReadParams>(frame.params.clone()) else {
                return failure(&frame.id, "invalid_request");
            };
            if uuid::Uuid::parse_str(&params.grant_id).is_err() {
                return failure(&frame.id, "invalid_request");
            }
            read(state, session, voice, &caller, &frame, params).await
        }
        _ => failure(&frame.id, "unknown_method"),
    }
}

/// A call talks to one conversation: it reads its turns and sends into it,
/// so the caller must be one who may read and act there, and the
/// conversation must exist. An ungranted one answers `conversation_not_found`
/// as a missing one does, so a call is never minted (and paid for) about
/// nothing.
///
/// The one exception is a new chat started by voice: its id is the one the
/// window chose for it, and the first thing the person says starts it, as
/// the first typed message would. Whether the caller may start a chat is
/// Cedar's to answer, asked as starting one would be: `channel.use` on the
/// catalogue owner's channel for a person or a paired party (only the
/// owner's own surface is permitted), and the phone's own policy on
/// `conversation.create` for an owner phone. Phones and paired parties are
/// refused a missing id by their admission above already; asking again here
/// keeps the rule from resting on how they were admitted.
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
    // A gateway that keeps no conversations has none to call about.
    let Some((_, conversations, _)) = state.reads.passive_read.as_ref() else {
        return Err(ConversationErrorCode::ConversationsNotConfigured.as_str());
    };
    let exists = load_conversation(conversations.as_ref(), &id)
        .await
        .map_err(|_| "temporarily_unavailable")?
        .is_some();
    if exists {
        return Ok(());
    }
    admit_start(state, session).await
}

/// May `session` start a chat? Asked of Cedar, with the caller's facts.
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
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    };
    match policy.evaluate(&ask) {
        AccessDecision::Allow { .. } => Ok(()),
        AccessDecision::Deny(AccessDenial::Unavailable) => Err("temporarily_unavailable"),
        // Refused as a missing chat is: nothing is told about whether
        // the caller could have started one.
        AccessDecision::Deny(_) => Err("conversation_not_found"),
    }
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

fn wire_call(grant: CallGrant, grant_id: Option<String>) -> VoiceCall {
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
    }
}

/// What a call about `ask_id` is told, from the gateway's own record of the
/// ask: refused unless it waits in that conversation for this caller.
async fn decision_setup(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
    conversation_id: &str,
    ask_id: &str,
) -> Result<CallSetup, &'static str> {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ConversationErrorCode::ConversationsNotConfigured.as_str())?;
    let id = ConversationId::new(conversation_id).map_err(|_| "invalid_request")?;
    let conversation_caller = super::conversation::caller(session, frame.id.clone());
    match service
        .decision_for_call(&conversation_caller, &id, ask_id)
        .await
    {
        Ok(found) => Ok(CallSetup::decision(&found.ask, &found.chat, found.folder)),
        Err(VoiceReadFailure::NotWaiting) => Err(VoiceErrorCode::DecisionNotWaiting.as_str()),
        Err(VoiceReadFailure::NotFound) => {
            Err(ConversationErrorCode::ConversationNotFound.as_str())
        }
        Err(VoiceReadFailure::Unavailable) => Err("temporarily_unavailable"),
    }
}

/// One read for a decision call: only for a live grant minted for this
/// caller, admitted as this caller's own read of the grant's conversation,
/// and answered only while the grant's ask waits. Every read, answered or
/// refused, is recorded with what it named before its answer goes out; a
/// read whose record cannot be kept is not answered.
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
    let scope = voice.grant(caller, &params.grant_id);
    let decided = match &arguments {
        Ok(arguments) => {
            decide_read(
                state,
                session,
                frame,
                scope.as_ref(),
                params.tool,
                arguments,
            )
            .await
        }
        Err(code) => Err(*code),
    };
    let outcome = match &decided {
        Ok(_) => ReadOutcome::Answered,
        Err(_) if scope.is_none() => ReadOutcome::NoGrant,
        Err(UNAVAILABLE) => ReadOutcome::Unavailable,
        Err(code) => ReadOutcome::Refused(code),
    };
    if let Err(error) = voice.record_read(caller, &params.grant_id, scope.as_ref(), named, outcome)
    {
        return failure(&frame.id, code(error).as_str());
    }
    match decided {
        Ok(found) => success(
            &frame.id,
            &VoiceReadResult {
                text: found.text,
                more: found.more,
            },
        ),
        Err(refusal) => failure(&frame.id, refusal),
    }
}

const UNAVAILABLE: &str = "temporarily_unavailable";

/// The read's arguments within the bounds `VoiceReadArguments` publishes,
/// or `invalid_request`.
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

/// What `read` answers, or the code it is refused with.
async fn decide_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
    scope: Option<&DecisionScope>,
    tool: VoiceReadTool,
    arguments: &VoiceReadArguments,
) -> Result<VoiceReadAnswer, &'static str> {
    let scope = scope.ok_or(VoiceErrorCode::VoiceGrantUnknown.as_str())?;
    let service = state.conversation.service.as_ref().ok_or(UNAVAILABLE)?;
    let id = ConversationId::new(&scope.conversation_id).map_err(|_| "invalid_request")?;
    super::read_access::admit_conversation(state, session, &id).await?;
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
    service
        .voice_read(&conversation_caller, &id, &scope.ask_id, request)
        .await
        .map_err(|failure| match failure {
            VoiceReadFailure::NotWaiting => VoiceErrorCode::DecisionNotWaiting.as_str(),
            VoiceReadFailure::NotFound => ConversationErrorCode::ConversationNotFound.as_str(),
            VoiceReadFailure::Unavailable => UNAVAILABLE,
        })
}

fn code(error: VoiceError) -> VoiceErrorCode {
    match error {
        VoiceError::DecisionNotWaiting => VoiceErrorCode::DecisionNotWaiting,
        VoiceError::GrantUnknown => VoiceErrorCode::VoiceGrantUnknown,
        VoiceError::VaultLocked => VoiceErrorCode::VaultLocked,
        VoiceError::KeyMissing => VoiceErrorCode::VoiceKeyMissing,
        VoiceError::KeyRejected => VoiceErrorCode::VoiceKeyRejected,
        VoiceError::Unreachable => VoiceErrorCode::VoiceUnreachable,
        VoiceError::StorageUnavailable => VoiceErrorCode::VoiceStorageUnavailable,
        VoiceError::AuditUnavailable => VoiceErrorCode::VoiceAuditUnavailable,
    }
}
