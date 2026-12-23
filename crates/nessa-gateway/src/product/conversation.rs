//! Authenticated wire commands translate into the server-owned conversation service.
//! The socket has already checked current access and the conversation action grant.
use super::refusals::{chat_refused, nothing_done};
use super::{
    read_access::CatalogueReader,
    socket::{failure, failure_with_details, success},
    state::ProductRouteState,
};
use crate::conversation::application::{
    binding_of, error_code, refusal_causes, rule_principal, ArtifactReach, ArtifactRevise,
    CatalogueHead, CommandStanding, CommentReader, ConversationCaller, ConversationError,
    ConversationService, EasyChoices, FailureRetry, GrantedConversationRead, HelperSettingsChange,
    HelperSettingsKey, ListedPermissionRule, ObservationPage, PermissionRuleCatalog,
    PreferenceUpdate, ProjectRuleProposalView, QuestionChoiceInput, ReadOpening, Reader,
    RequestedAgent, RequestedConversation, RuleCatalogError, RuleChange, RuleChangeOp,
    RuleChangeRequest, RulePrincipal, SentFrom, StoredHelperSettings, StoredProjectRule,
    StoredRuleSource, SubmissionMode, SubmittedArtifact, SubmittedFile, SubmittedImage,
    SubmittedMessage, SubmittedUpload, UsageLimitPreferenceFacts, UsageLimitPreferenceGrant,
};
use base64::Engine as _;
use nessa_auth::application::ports::AccessSnapshot;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::{GroupId, MembershipRole, OwnerRef, PrincipalId, Resource};
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_projection::CommittedCursor;
use nessa_protocol::conversation::view::{
    ConversationBound, ConversationList, ConversationModelChangeEffect, ConversationObservation,
    ConversationObservationCursor, ConversationPartPosition, ConversationPoint,
    ConversationView as ApplicationConversationView,
};
use nessa_protocol::product::generated::{
    ApprovalMode as WireApprovalMode, ApprovalModeChoice, ConversationAnswerParams,
    ConversationAnswerQuestionParams, ConversationArchiveParams, ConversationCancelParams,
    ConversationCloseParams, ConversationCommandOperation, ConversationCommandOutcome,
    ConversationCommandReceipt, ConversationCommandStage, ConversationCreateParams,
    ConversationCreateResult, ConversationDecisionsParams, ConversationDecisionsResult,
    ConversationDeleteParams, ConversationForkParams, ConversationListParams,
    ConversationListResult, ConversationMutationResult, ConversationObserveCursor,
    ConversationObserveParams, ConversationObserveResult, ConversationPauseAutoPickParams,
    ConversationPauseAutoPickResult, ConversationPermissionAnswerErrorDetails,
    ConversationPermissionReviewParams, ConversationPermissionReviewResult,
    ConversationPermissionRulesParams, ConversationPermissionRulesResult,
    ConversationPermissionSelectionState, ConversationPlanProgress,
    ConversationQuestionReviewParams, ConversationQuestionReviewResult,
    ConversationReadAttachmentParams, ConversationReadEarlierParams, ConversationReadParams,
    ConversationReadTranscriptParams, ConversationReceiptParams, ConversationReceiptResult,
    ConversationRemoveParams, ConversationRenameParams, ConversationReorderParams,
    ConversationResetSandboxParams, ConversationResetSandboxResult,
    ConversationRevokePermissionRuleParams, ConversationRevokePermissionRuleResult,
    ConversationSandbox, ConversationSearchTranscriptParams, ConversationSelectionErrorDetails,
    ConversationSelectionOutcome, ConversationSendParams, ConversationSetApprovalModeParams,
    ConversationSetApprovalModeResult, ConversationSetModelParams, ConversationSetModelResult,
    ConversationSetProfileParams, ConversationSetUsageLimitAutoContinueParams,
    ConversationSetUsageLimitAutoContinueResult, ConversationStartFreshParams,
    ConversationStopParams, ConversationSummary, ConversationSwitchAgentParams,
    ConversationSwitchAgentResult, ConversationView as WireConversationView, DecisionAgentGuess,
    DecisionChangeNote, DecisionDayBucket, DecisionExplainParams, DecisionExplainResult,
    DecisionForgetNoteParams, DecisionForgetNoteResult, DecisionHelperAnswered,
    DecisionHelperFlags, DecisionHelperNote, DecisionHelperQueueParams, DecisionHelperQueueResult,
    DecisionHelperReturn, DecisionHelperSettingsParams, DecisionHelperSettingsState,
    DecisionLogParams, DecisionLogResult, DecisionLogRow, DecisionOverviewParams,
    DecisionOverviewResult, DecisionOverviewTotals, DecisionProjectSummary, DecisionRecentActor,
    DecisionRecentRow, DecisionRuleQuestion, DecisionSetHelperParams, DecisionSetHelperResult,
    DecisionShowAnywayParams, DecisionShowAnywayResult, ModelChangeEffect, OwnerAsk,
    OwnerAskAccess, OwnerAskChoice, OwnerAskRuleRef, OwnerDecision, OwnerDecisionOutcome,
    OwnerDecisionState, PermissionRule, PermissionRuleEffect, ProjectRuleHistoryEntry,
    ProjectRuleProposal, ProjectRuleRecord, ProjectRuleSource, ProjectRulesParams,
    ProjectRulesResult, RuleChangeAction, RuleChangeParams, RuleChangeResult,
    MAX_REVIEW_RANGE_BYTES,
};
use nessa_protocol::product::generated::{
    ArtifactActorKind, ArtifactCommentParams, ArtifactCommentsParams, ArtifactGetParams,
    ArtifactGetResult, ArtifactRepliesParams, ArtifactReplyParams, ArtifactResolveParams,
    ArtifactReviseParams, ArtifactVersionsParams, ArtifactVersionsResult, ArtifactWriteResult,
    ConversationArtifact as WireArtifact, ConversationMessageDelivery, ConversationMessageParams,
    ConversationMessageReceipt, ConversationMessageRetiredReason, ConversationMessageState,
    ConversationMessageStatusParams, ConversationMessageStatusResult, OwnerAskAssumption,
    ProductMethod, WorkOwner,
};
use nessa_protocol::product::passive_read::decimal_u64;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_protocol::{
    agents::AgentId,
    conversation::domain::{
        ConversationApprovalMode, ConversationId, ConversationModelId, ConversationTitle,
    },
};
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use nessa_sdk::application::agent_execution::{
    agents::{AgentError, AttachmentFailureCode, AttachmentPhase},
    commands::{
        CreationFailure, CreationReceipt, CreationStage, CreationStorageError, MutationFailure,
        MutationOutcome, MutationReceipt, MutationStage,
    },
    executions::AdmissionNotice,
    permissions::{is_remember_option, PermissionCaller, PermissionSelectionState},
    sessions::{NoteDelivery, NoteRetirementReason, NoteState},
};
use nessa_sdk::domain::agent_execution::executions::{Initiation, Initiator};
use serde_json::{json, Value};
use std::sync::Arc;

/// [`dispatch_from`] a connection whose client is not said: its tests.
#[cfg(test)]
pub async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    initiation: Initiation,
) -> OutgoingMessage {
    dispatch_from(state, session, frame, initiation, None).await
}

/// Answer one conversation request from a connection whose handshake named
/// `client`, which a send keeps on its turn's origin record. `initiation` is
/// who a turn this request starts is saved as started by, as the request was
/// admitted (`read_access::admit_request`).
pub async fn dispatch_from(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    initiation: Initiation,
    client: Option<&str>,
) -> OutgoingMessage {
    let method = frame.method.clone();
    let request_id = frame.id.clone();
    match Box::pin(answer(state, session, frame, initiation, client)).await {
        Ok(response) => response,
        Err(error) => {
            trace_refusal_causes(&method, &error);
            chat_refused(
                &method,
                &error,
                conversation_failure(&request_id, error.clone()),
            )
        }
    }
}

pub(super) fn conversation_failure(request_id: &str, error: ConversationError) -> OutgoingMessage {
    match error {
        ConversationError::SelectionNotApplied { code } => failure_with_details(
            request_id,
            code.as_str(),
            serde_json::to_value(ConversationSelectionErrorDetails {
                selection_outcome: ConversationSelectionOutcome::NotApplied,
            })
            .expect("generated error details serialize"),
        ),
        ConversationError::PermissionAnswer { error, selection } => {
            permission_answer_failure(request_id, error, selection)
        }
        error => match agent_exit(&error) {
            Some(details) => failure_with_details(request_id, error_code(&error).as_str(), details),
            None => failure(request_id, error_code(&error).as_str()),
        },
    }
}

fn agent_exit(error: &ConversationError) -> Option<serde_json::Value> {
    let exit = match error {
        ConversationError::Agent(
            AgentError::AgentExited(exit)
            | AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentExited(exit),
            )),
        ) => exit,
        _ => return None,
    };
    serde_json::to_value(nessa_protocol::conversation::view::ConversationAgentExit {
        code: exit.code,
        signal: exit.signal,
    })
    .ok()
}

/// The command's answer, or the refusal `dispatch` answers and logs. A
/// check that answers its own code returns it as a response.
async fn answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    initiation: Initiation,
    client: Option<&str>,
) -> Result<OutgoingMessage, ConversationError> {
    if matches!(
        frame.method.as_str(),
        "conversation.permissionRules" | "conversation.revokePermissionRule"
    ) {
        return Ok(dispatch_permission_rules(state, session, frame).await);
    }
    // Catalogue refusal precedes service availability (row L12). Retain the
    // admitted scope for the read rather than resolving the binding again.
    let list_scope = if matches!(
        frame.method.as_str(),
        "conversation.list" | "conversation.observe"
    ) {
        match super::read_access::admit_list(state, session).await {
            Ok(scope) => Some(scope),
            Err(code) => return Ok(nothing_done(&frame.id, code)),
        }
    } else {
        None
    };
    // This build runs no conversations at all, which is not the same fact as a
    // caller naming an agent this one is not configured for. Sharing a code
    // between them made the panel tell someone with a working Claude that the
    // gateway has no agent configured.
    let Some(service) = state.conversation.service.as_ref() else {
        // Not `agent_not_configured`: this gateway runs no conversations at
        // all, and telling a user with a working agent to go configure one
        // sends them to change something that was never the problem.
        return Ok(nothing_done(
            &frame.id,
            ConversationErrorCode::ConversationsNotConfigured.as_str(),
        ));
    };
    if ["expectedAskId", "returnsAsk", "followUpOf"]
        .iter()
        .any(|key| frame.params.get(*key).is_some_and(Value::is_null))
    {
        return Err(ConversationError::InvalidInput);
    }
    macro_rules! params {
        ($kind:ty) => {
            match serde_json::from_value::<$kind>(frame.params) {
                Ok(value) => value,
                Err(_) => return Err(ConversationError::InvalidInput),
            }
        };
    }
    macro_rules! target_params {
        ($kind:ty) => {
            target_params!($kind, crate::conversation::application::AccessAction::Act)
        };
        ($kind:ty, $when_deleted:expr) => {{
            let value = params!($kind);
            let id = conversation_id(&value.conversation_id)?;
            target_params!(@admit id, $when_deleted);
            value
        }};
        (@admit $id:ident, $when_deleted:expr) => {{
            if let Err(code) =
                super::read_access::admit_command_target(state, session, &$id, $when_deleted).await
            {
                return Ok(nothing_done(&frame.id, code));
            }
            // A granted chat is read from the peer cache. A command that
            // would change it is refused here and is not sent to the grantor.
            if !matches!(
                frame.method.as_str(),
                "conversation.read"
                    | "conversation.readEarlier"
                    | "conversation.peek"
                    | "conversation.permissionReview"
                    | "conversation.questionReview"
                    | "conversation.receipt"
                    | "conversation.messageStatus"
            ) {
                super::shared_chat::refuse_write(state, session, &$id).await?;
            }
        }};
    }
    // A device signs in as the binding owner, so its session already names
    // the conversation's owner. A peer signs in as itself. The grant admitted
    // the command; the conversation is still the grantor's, so opening it
    // asks `owner.act` of that owner. A note records the session principal.
    // A send or a stop is stored under that same principal and request. The
    // session store and the command history each key by principal and
    // request, so two peers that reuse one request id each keep their own. The
    // saved initiation stays the grant. The admission audit names the gateway
    // principal.
    // A person a share admitted opens the chat as its owner, as a grant's
    // peer does, and the turn is saved as theirs.
    let grantor = match initiation.initiator() {
        Initiator::Grant(_) => match state.reads.passive_read.as_ref() {
            Some((receivers, _, _)) => binding_of(receivers.as_ref(), session.context())
                .await
                .ok()
                .flatten()
                .map(|binding| binding.owner_id),
            None => None,
        },
        Initiator::Shared(_) => {
            let id = frame
                .params
                .get("conversationId")
                .and_then(serde_json::Value::as_str)
                .ok_or(ConversationError::InvalidInput)
                .and_then(conversation_id)?;
            Some(service.owner_principal(&id).await?)
        }
        Initiator::Owner | Initiator::Agent(_) => None,
    };
    // A person a share admitted opens the chat as its standing says
    // (`CommandStanding::opened`), the same as an auto-picked answer of theirs.
    let standing = match (initiation.initiator(), &grantor) {
        (Initiator::Shared(person), Some(owner)) => Some(CommandStanding::Shared {
            person: person.clone(),
            acting: owner.clone(),
        }),
        _ => None,
    };
    let session_caller = |request_id: String| caller(session, request_id);
    let caller = |request_id: String| {
        let acting = session_caller(request_id);
        match (&standing, &grantor) {
            (Some(standing), _) => standing.opened(acting).0,
            (None, Some(owner)) => ConversationCaller {
                principal_id: owner.clone(),
                ..acting
            },
            (None, None) => acting,
        }
    };
    let result: Result<OutgoingMessage, ConversationError> = async {
        match frame.method.as_str() {
            "conversation.create" => {
                let params = target_params!(ConversationCreateParams);
                // The phone check judges the preset the conversation starts
                // in, which a channel's defaults can set.
                let default_mode = service
                    .creation_default_mode(
                        &caller(params.request_id.clone()),
                        requested_channel(params.channel_id.as_deref())?.as_ref(),
                    )
                    .await?;
                if let Err(code) = super::owner_phone::admit_creation(
                    state,
                    session,
                    params
                        .approval_mode
                        .map(approval_mode)
                        .map(|mode| mode.as_str()),
                    default_mode.as_str(),
                )
                .await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let store = service.commands().ok_or(ConversationError::Unavailable)?;
                service
                    .create_command(
                        store,
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        requested_conversation(&params)?,
                    )
                    .await
                    .map_err(creation_failure)?;
                Ok(success(
                    &frame.id,
                    &ConversationCreateResult {
                        conversation_id: params.conversation_id,
                    },
                ))
            }
            "conversation.whoami" => {
                let params = params!(nessa_protocol::product::generated::ConversationWhoamiParams);
                let id = conversation_id(&params.conversation_id)?;
                if let Err(code) = super::read_access::admit_conversation(state, session, &id).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let mut identity = service
                    .whoami(&id, &session_caller(frame.id.clone()))
                    .await?;
                let visible = |raw: String| async move {
                    let Ok(target) = conversation_id(&raw) else {
                        return false;
                    };
                    super::read_access::admit_conversation(state, session, &target)
                        .await
                        .is_ok()
                };
                if let Some(parent) = identity.delegated_by.as_ref() {
                    if !visible(parent.clone()).await {
                        identity.delegated_by = None;
                    }
                }
                for child in std::mem::take(&mut identity.subagents) {
                    if visible(child.conversation_id.clone()).await {
                        identity.subagents.push(child);
                    }
                }
                Ok(success(&frame.id, &identity))
            }
            "conversation.readTranscript" | "conversation.searchTranscript" => {
                let (raw, before, limit, tools, query) =
                    if frame.method == "conversation.readTranscript" {
                        let params = params!(ConversationReadTranscriptParams);
                        (
                            params.conversation_id,
                            params.before,
                            params.limit,
                            params.include_tools.unwrap_or(false),
                            None,
                        )
                    } else {
                        let params = params!(ConversationSearchTranscriptParams);
                        (
                            params.conversation_id,
                            params.before,
                            params.limit,
                            true,
                            Some(params.query),
                        )
                    };
                let id = conversation_id(&raw)?;
                if let Err(code) = super::read_access::admit_conversation(state, session, &id).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let page = service
                    .read_transcript(
                        &id,
                        &session_caller(frame.id.clone()),
                        before,
                        limit,
                        tools,
                        query.as_deref(),
                    )
                    .await?;
                Ok(success(&frame.id, &page))
            }
            "conversation.readAttachment" => {
                let params = params!(ConversationReadAttachmentParams);
                let id = conversation_id(&params.conversation_id)?;
                if let Err(code) = super::read_access::peer_artifact_read(state, session, &id).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let bytes = service
                    .read_attachment(
                        &id,
                        &session_caller(frame.id.clone()),
                        &params.attachment_id,
                        params.offset.unwrap_or_default(),
                    )
                    .await?;
                Ok(success(&frame.id, &bytes))
            }
            "conversation.peek" => {
                let params = target_params!(ConversationReadParams);
                let id = conversation_id(&params.conversation_id)?;
                if let Err(code) = super::read_access::admit_conversation(state, session, &id).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let execution = service
                    .active_execution(id, caller(frame.id.clone()))
                    .await?;
                Ok(success(
                    &frame.id,
                    &json!({
                        "conversationId": params.conversation_id,
                        "executionId": execution,
                    }),
                ))
            }
            "conversation.readEarlier" => {
                let params = target_params!(ConversationReadEarlierParams);
                let id = conversation_id(&params.conversation_id)?;
                if let Err(code) = super::read_access::admit_conversation(state, session, &id).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let (before, after) = earlier_bounds(params)?;
                if let Some(page) =
                    super::shared_chat::read_earlier(state, session, &id, &before, after.as_ref())
                        .await?
                {
                    return Ok(success(&frame.id, &page));
                }
                let page = service
                    .read_earlier(&id, &caller(frame.id.clone()), &before, after.as_ref())
                    .await?;
                Ok(success(&frame.id, &page))
            }
            "conversation.read" => {
                let params = target_params!(ConversationReadParams);
                let id = conversation_id(&params.conversation_id)?;
                if let Err(code) = super::read_access::admit_conversation(state, session, &id).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                // Deferred history is fetched inside the service, after this
                // caller is admitted. The route grant is not that check.
                let read = read_view(
                    state,
                    service,
                    session,
                    &id,
                    &frame.id,
                    ReadOpening::Open,
                    None,
                )
                .await?;
                let view = read.view;
                Ok(success(&frame.id, &view))
            }
            "conversation.setModel" => {
                let params = target_params!(ConversationSetModelParams);
                let selected = service
                    .set_model(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        params
                            .agent
                            .as_deref()
                            .map(|name| AgentId::parse(name).ok_or(ConversationError::InvalidInput))
                            .transpose()?,
                        ConversationModelId::new(params.model)
                            .map_err(|_| ConversationError::InvalidInput)?,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationSetModelResult {
                        request_id: params.request_id,
                        model: selected.model.as_str().into(),
                        approval_mode: wire_mode(selected.approval_mode),
                        effect: match selected.effect {
                            ConversationModelChangeEffect::SubsequentResponses => {
                                ModelChangeEffect::SubsequentResponses
                            }
                            ConversationModelChangeEffect::NextTurn => ModelChangeEffect::NextTurn,
                        },
                    },
                ))
            }
            "conversation.resetSandbox" => {
                let params = target_params!(ConversationResetSandboxParams);
                let id = conversation_id(&params.conversation_id)?;
                let sandbox = service
                    .reset_sandbox(id, caller(params.request_id.clone()), params.expected_lease)
                    .await?
                    .ok_or(ConversationError::Unavailable)?;
                Ok(success(
                    &frame.id,
                    &ConversationResetSandboxResult {
                        request_id: params.request_id,
                        sandbox: ConversationSandbox {
                            state: sandbox.state.to_owned(),
                            generation: sandbox.generation,
                            since_ms: sandbox.since_ms,
                            wake_budget_ms: sandbox.wake_budget_ms,
                        },
                    },
                ))
            }
            "conversation.setUsageLimitAutoContinue" => {
                let params = params!(ConversationSetUsageLimitAutoContinueParams);
                let snapshot = match (ReadCurrentSession {
                    access: state.access.as_ref(),
                    clock: state.clock.as_ref(),
                })
                .execute(session)
                .await
                {
                    Ok(snapshot) => snapshot,
                    Err(error) if error.is_momentary() => {
                        return Err(ConversationError::Unavailable);
                    }
                    Err(_) => return Ok(nothing_done(&frame.id, "forbidden")),
                };
                let facts = usage_limit_preference_facts(&snapshot, &state.gateway);
                match service
                    .set_usage_limit_auto_continue(
                        params.enabled,
                        caller(params.request_id.clone()),
                        facts,
                    )
                    .await?
                {
                    PreferenceUpdate::Stored(enabled) => Ok(success(
                        &frame.id,
                        &ConversationSetUsageLimitAutoContinueResult {
                            request_id: params.request_id,
                            enabled,
                        },
                    )),
                    PreferenceUpdate::Refused { .. } => Ok(nothing_done(&frame.id, "forbidden")),
                    PreferenceUpdate::Pending => Ok(failure(&frame.id, "unavailable")),
                }
            }
            "conversation.switchAgent" => {
                let params = target_params!(ConversationSwitchAgentParams);
                let agent = AgentId::parse(&params.agent).ok_or(ConversationError::InvalidInput)?;
                let mode = service
                    .switch_agent(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        agent,
                        ConversationModelId::new(params.model)
                            .map_err(|_| ConversationError::InvalidInput)?,
                    )
                    .await?;
                Ok(success(&frame.id, &switch_result(params.request_id, mode)))
            }
            "conversation.startFresh" => {
                let params = target_params!(ConversationStartFreshParams);
                let applied = service
                    .start_fresh(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied,
                    },
                ))
            }
            "conversation.fork" => {
                let params = target_params!(ConversationForkParams);
                // The copy reads the source, so its read admission comes
                // first; the service then admits only the source's owner.
                let source = conversation_id(&params.source_conversation_id)?;
                if let Err(code) =
                    super::read_access::admit_conversation(state, session, &source).await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let title = params
                    .title
                    .as_deref()
                    .map(ConversationTitle::new)
                    .transpose()
                    .map_err(|_| ConversationError::InvalidInput)?;
                let store = service.commands().ok_or(ConversationError::Unavailable)?;
                service
                    .fork(
                        store,
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        source,
                        title,
                        params.side.unwrap_or(false),
                    )
                    .await
                    .map_err(creation_failure)?;
                Ok(success(
                    &frame.id,
                    &ConversationCreateResult {
                        conversation_id: params.conversation_id,
                    },
                ))
            }
            "conversation.setApprovalMode" => {
                let params = target_params!(ConversationSetApprovalModeParams);
                let selected = service
                    .set_approval_mode(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        match params.mode {
                            WireApprovalMode::Ask => ConversationApprovalMode::Ask,
                            WireApprovalMode::Auto => ConversationApprovalMode::Auto,
                            WireApprovalMode::Full => ConversationApprovalMode::Full,
                        },
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationSetApprovalModeResult {
                        request_id: params.request_id,
                        mode: match selected {
                            ConversationApprovalMode::Ask => WireApprovalMode::Ask,
                            ConversationApprovalMode::Auto => WireApprovalMode::Auto,
                            ConversationApprovalMode::Full => WireApprovalMode::Full,
                        },
                    },
                ))
            }
            "conversation.list" => {
                let ConversationListParams { archived } = params!(ConversationListParams);
                let scope = list_scope.as_ref().ok_or(ConversationError::Metadata)?;
                let (listed, _) = read_list(
                    state,
                    service,
                    session,
                    archived.unwrap_or(false),
                    &frame.id,
                    scope,
                )
                .await?;
                Ok(success(&frame.id, &fitted_list(listed, &frame.id)))
            }
            "conversation.observe" => {
                let params = params!(ConversationObserveParams);
                let scope = list_scope.as_ref().ok_or(ConversationError::Metadata)?;
                let archived = params.archived.unwrap_or(false);
                // A cursor this gateway minted names the replicas the previous
                // page could not hold. The local catalogue is already
                // finished, so this page is those replicas.
                let shared_mark = params
                    .cursor
                    .as_ref()
                    .and_then(super::shared_chat::shared_page_mark);
                let shared_skip = shared_mark.as_ref().map(|mark| mark.offset).unwrap_or(0);
                let shared_expected = shared_mark.as_ref().map(|mark| mark.fingerprint);
                let mut room = nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES;
                loop {
                    let mut observed = if shared_mark.is_some() {
                        ConversationObserveResult {
                            conversations: Vec::new(),
                            complete: true,
                            cursor: None,
                        }
                    } else {
                        let cursor = match params.cursor.as_ref() {
                            Some(cursor) => Some(observation_cursor(clone_observe_cursor(cursor))?),
                            None => None,
                        };
                        let observed = service
                            .observe_for(
                                caller(frame.id.clone()),
                                archived,
                                ObservationPage {
                                    cursor,
                                    max_entries: room,
                                },
                                &scope.reader,
                                &scope.owner,
                                scope.policy.as_deref(),
                            )
                            .await;
                        trace_conversation_observe(observed.as_ref().err());
                        observe_result(observed?)
                    };
                    super::read_access::admit_index_rows(state, session, &observed.conversations)
                        .await?;
                    if let Some(appended) = append_shared(
                        state,
                        session,
                        &scope.reader,
                        archived,
                        &mut SharedPage {
                            rows: &mut observed.conversations,
                            complete: &mut observed.complete,
                            limit: room,
                            skip: shared_skip,
                            expected: shared_expected,
                        },
                    )
                    .await?
                    {
                        if let Some(next) = appended.next {
                            if observed.cursor.is_none() {
                                observed.cursor = Some(super::shared_chat::shared_page_cursor(
                                    params.cursor.as_ref(),
                                    next,
                                    appended.fingerprint,
                                ));
                            }
                        }
                    }
                    let fitting = rows_within_frame(
                        &frame.id,
                        &ConversationObserveResult {
                            conversations: Vec::new(),
                            complete: false,
                            cursor: observed.cursor.as_ref().map(clone_observe_cursor),
                        },
                        &observed.conversations,
                    );
                    match observe_room(room, observed.conversations.len(), fitting) {
                        ObserveRoom::Send => return Ok(success(&frame.id, &observed)),
                        ObserveRoom::Retry(fewer) => room = fewer,
                        ObserveRoom::Unfinished => {
                            super::state::note_limit("product.max_payload_bytes");
                            return Ok(success(
                                &frame.id,
                                &ConversationObserveResult {
                                    conversations: Vec::new(),
                                    complete: false,
                                    cursor: None,
                                },
                            ));
                        }
                    }
                }
            }
            "conversation.send" | "conversation.steer" => {
                let params = target_params!(ConversationSendParams);
                if let Err(code) =
                    super::owner_phone::admit_submission_input(state, session, params.files.len())
                        .await
                {
                    return Ok(nothing_done(&frame.id, code));
                }
                let mode = if frame.method == "conversation.steer" {
                    SubmissionMode::Steer
                } else {
                    SubmissionMode::Queue
                };
                let id = conversation_id(&params.conversation_id)?;
                let access = caller(params.request_id.clone());
                let command = session_caller(params.request_id.clone());
                let execution_id = params.execution_id.clone();
                // The clock is this moment, before the agent is asked, so the
                // wait includes getting the turn under way. It is registered
                // when the turn is freshly queued, before the runner can
                // publish, because a subscription can read the reply while
                // the mutation save is still finishing. A steer is not timed.
                // A retry does not register again.
                let started_ms = state.clock.unix_milliseconds();
                let on_admission = (frame.method == "conversation.send").then(|| {
                    Arc::new(FirstTokenNotice {
                        timings: Arc::clone(&state.local_timings),
                        conversation_id: id.to_string(),
                        execution_id: execution_id.clone(),
                        started_ms,
                    }) as Arc<dyn AdmissionNotice>
                });
                let store = service.commands().ok_or(ConversationError::Unavailable)?;
                // Admission still starts an unpaired session as an owner turn.
                // Whether that turn may offer a remember choice is this
                // membership, and a membership that cannot be read offers none.
                // An owner phone asks `conversation.remember` for the same
                // choice; that purpose forbids it, so the turn offers none.
                let offers_remember = authenticated_rule_principal(state, session)
                    .await
                    .is_ok_and(|principal| principal == RulePrincipal::Owner)
                    && super::owner_phone::admit_remember(state, session)
                        .await
                        .is_ok();
                let submitted = service
                    .submit_command_for(
                        store,
                        id.clone(),
                        access.clone(),
                        command,
                        initiation,
                        offers_remember,
                        execution_id.clone(),
                        submitted_message(&params, client)?,
                        mode,
                        on_admission,
                    )
                    .await
                    .map_err(mutation_failure)?;
                // `delivery` is present only for the call that enqueued the
                // turn. A retry of an accepted send leaves it empty. The
                // clock was registered at that enqueue, or not at all.
                let receipt = match submitted.delivery {
                    Some(receipt) => receipt,
                    None => {
                        match service
                            .current_submission(id.clone(), access, execution_id)
                            .await
                        {
                            Ok(receipt) => receipt,
                            Err(error) => return Ok(conversation_failure(&frame.id, error)),
                        }
                    }
                };
                Ok(success(&frame.id, &receipt))
            }
            "conversation.stop" => {
                let params = target_params!(ConversationStopParams);
                let store = service.commands().ok_or(ConversationError::Unavailable)?;
                let receipt = service
                    .stop_command_as(
                        store,
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        session_caller(params.request_id.clone()),
                        params.execution_id,
                    )
                    .await
                    .map_err(mutation_failure)?;
                Ok(success(
                    &frame.id,
                    &command_receipt(&params.request_id, &receipt),
                ))
            }
            "conversation.receipt" => {
                let params = target_params!(ConversationReceiptParams);
                let store = service.commands().ok_or(ConversationError::Unavailable)?;
                let id = conversation_id(&params.conversation_id)?;
                let access = caller(params.request_id.clone());
                let command = session_caller(params.request_id.clone());
                let result = match params.operation {
                    ConversationCommandOperation::Create => service
                        .lookup_creation(
                            store,
                            id,
                            access,
                            requested_conversation_from_receipt(&params)?,
                        )
                        .await
                        .map_err(creation_failure)?
                        .map(|receipt| command_receipt_from_creation(&params.request_id, &receipt)),
                    ConversationCommandOperation::Submit | ConversationCommandOperation::Steer => {
                        let message = submitted_message_from_receipt(&params)?;
                        let mode = if params.operation == ConversationCommandOperation::Steer {
                            SubmissionMode::Steer
                        } else {
                            SubmissionMode::Queue
                        };
                        let execution_id = params
                            .execution_id
                            .clone()
                            .ok_or(ConversationError::InvalidInput)?;
                        let binding =
                            crate::conversation::application::ConversationService::submit_lookup(
                                &id,
                                &command,
                                &execution_id,
                                &message,
                                mode,
                            )?;
                        service
                            .lookup_command(store, id, access, binding)
                            .await
                            .map_err(mutation_failure)?
                            .map(|receipt| command_receipt(&params.request_id, &receipt))
                    }
                    ConversationCommandOperation::Stop => {
                        if has_creation_hints(&params)
                            || params.expected_ask_id.is_some()
                            || params.returns_ask.is_some()
                            || params.follow_up_of.is_some()
                            || params.text.is_some()
                            || params.attachments.is_some()
                            || params.files.is_some()
                            || params.uploads.is_some()
                        {
                            return Err(ConversationError::InvalidInput);
                        }
                        let execution_id = params
                            .execution_id
                            .clone()
                            .ok_or(ConversationError::InvalidInput)?;
                        let binding =
                            crate::conversation::application::ConversationService::stop_lookup(
                                &id,
                                &command,
                                &execution_id,
                            )?;
                        service
                            .lookup_command(store, id, access.clone(), binding)
                            .await
                            .map_err(mutation_failure)?
                            .map(|receipt| command_receipt(&params.request_id, &receipt))
                    }
                };
                Ok(success(
                    &frame.id,
                    &ConversationReceiptResult {
                        found: result.is_some(),
                        request_id: params.request_id,
                        stage: result.as_ref().map(|receipt| receipt.stage),
                        outcome: result.and_then(|receipt| receipt.outcome),
                    },
                ))
            }
            "conversation.message" => {
                let params = target_params!(ConversationMessageParams);
                let sender = session_caller(params.request_id.clone());
                let actor = sender.actor()?;
                let (note, state) = service
                    .leave_attributed_note(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        actor,
                        initiation.initiator().clone(),
                        params.text,
                        match params.delivery {
                            ConversationMessageDelivery::NextTurn => NoteDelivery::NextTurn,
                            ConversationMessageDelivery::RecordOnly => NoteDelivery::RecordOnly,
                        },
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMessageReceipt {
                        request_id: params.request_id,
                        message_id: note.id.as_str().to_owned(),
                        accepted_at_ms: note.accepted_at_ms,
                        delivery_state: note_state(&state),
                        execution_id: assigned_turn(&state),
                        retired_reason: retired_reason(&state),
                    },
                ))
            }
            "conversation.messageStatus" => {
                let params = target_params!(ConversationMessageStatusParams);
                let sender = session_caller(params.request_id.clone());
                let found = service
                    .note_status_of(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        &sender.principal_id,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMessageStatusResult {
                        found: found.is_some(),
                        request_id: params.request_id,
                        message_id: found.as_ref().map(|(note, _)| note.id.as_str().to_owned()),
                        accepted_at_ms: found.as_ref().map(|(note, _)| note.accepted_at_ms),
                        delivery_state: found.as_ref().map(|(_, state)| note_state(state)),
                        execution_id: found.as_ref().and_then(|(_, state)| assigned_turn(state)),
                        retired_reason: found.as_ref().and_then(|(_, state)| retired_reason(state)),
                    },
                ))
            }
            "conversation.reorder" => {
                let params = target_params!(ConversationReorderParams);
                let outcome = service
                    .reorder(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        params.execution_ids,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &serde_json::json!({"requestId": params.request_id, "outcome": outcome}),
                ))
            }
            "conversation.setProfile" => {
                let params = target_params!(ConversationSetProfileParams);
                let profile = crate::conversation::domain::ProfileId::new(params.profile_id)
                    .ok_or(ConversationError::InvalidInput)?;
                let _held = state
                    .admission_hold(session.context().credential_id())
                    .await
                    .map_err(|_| ConversationError::Unavailable)?;
                let applied = service
                    .set_profile(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        profile,
                        params.if_unbound.unwrap_or(false),
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied,
                    },
                ))
            }
            "conversation.remove" => {
                let params = target_params!(ConversationRemoveParams);
                let applied = service
                    .remove(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        params.execution_id,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied,
                    },
                ))
            }
            "conversation.answerQuestion" => {
                let params = target_params!(ConversationAnswerQuestionParams);
                interaction_key(&params.question)?;
                service
                    .answer_question_as(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        session_caller(params.request_id.clone()).actor()?,
                        params.execution_id,
                        params.question_id,
                        params.question,
                        params.choices.map(|choices| {
                            choices
                                .into_iter()
                                .map(|choice| QuestionChoiceInput {
                                    key: choice.key,
                                    values: choice.values,
                                    own_words: choice.own_words,
                                })
                                .collect()
                        }),
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied: true,
                    },
                ))
            }
            "conversation.answer" => {
                let params = target_params!(ConversationAnswerParams);
                interaction_key(&params.review)?;
                // A remember choice is its own purpose decision, asked before
                // the permission-rule catalog. An ordinary once answer does
                // not ask it, so a failed membership read still answers once.
                if is_remember_option(&params.option_id) {
                    if let Err(code) = super::owner_phone::admit_remember(state, session).await {
                        return Ok(nothing_done(&frame.id, code));
                    }
                }
                // Only a remember choice reads the membership. An ordinary
                // once answer does not fail when that read is unavailable.
                let permission_caller = match permission_caller_for_option(
                    &params.option_id,
                    if is_remember_option(&params.option_id) {
                        authenticated_rule_principal(state, session).await
                    } else {
                        Ok(RulePrincipal::Grant)
                    },
                ) {
                    Ok(caller) => caller,
                    Err(code) => return Ok(nothing_done(&frame.id, code)),
                };
                // Cedar admits or refuses the caller who is answering. A grant
                // is not rewritten as the owner, and a refusal writes nothing.
                if is_remember_option(&params.option_id) {
                    if let Some(rules) = state.conversation.permission_rules.as_deref() {
                        if let Err(error) =
                            rules.authorize(rule_principal(permission_caller), RuleChange::Grant)
                        {
                            return Ok(nothing_done(&frame.id, catalog_code(error)));
                        }
                    }
                }
                service
                    .answer_as(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        session_caller(params.request_id.clone()).actor()?,
                        params.execution_id,
                        params.permission_id,
                        params.review,
                        params.option_id,
                        permission_caller,
                        initiation.clone(),
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied: true,
                    },
                ))
            }
            "conversation.permissionReview" => {
                let params = target_params!(ConversationPermissionReviewParams);
                let max_bytes = usize::try_from(params.max_bytes)
                    .ok()
                    .filter(|bytes| (1..=MAX_REVIEW_RANGE_BYTES).contains(bytes))
                    .ok_or(ConversationError::InvalidInput)?;
                interaction_key(&params.review)?;
                let (data, total_bytes) = service
                    .permission_review(
                        conversation_id(&params.conversation_id)?,
                        caller(frame.id.clone()),
                        params.review,
                        params.offset,
                        max_bytes,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationPermissionReviewResult {
                        offset: params.offset,
                        total_bytes,
                        data: base64::engine::general_purpose::STANDARD.encode(data),
                    },
                ))
            }
            "conversation.questionReview" => {
                let params = target_params!(ConversationQuestionReviewParams);
                let max_bytes = usize::try_from(params.max_bytes)
                    .ok()
                    .filter(|bytes| (1..=MAX_REVIEW_RANGE_BYTES).contains(bytes))
                    .ok_or(ConversationError::InvalidInput)?;
                interaction_key(&params.question)?;
                let (data, total_bytes) = service
                    .question_review(
                        conversation_id(&params.conversation_id)?,
                        caller(frame.id.clone()),
                        params.question,
                        params.offset,
                        max_bytes,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationQuestionReviewResult {
                        offset: params.offset,
                        total_bytes,
                        data: base64::engine::general_purpose::STANDARD.encode(data),
                    },
                ))
            }
            "conversation.cancel" => {
                let params = target_params!(ConversationCancelParams);
                interaction_key(&params.review)?;
                service
                    .cancel_permission_as(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        session_caller(params.request_id.clone()).actor()?,
                        params.execution_id,
                        params.permission_id,
                        params.review,
                        params.reason,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied: true,
                    },
                ))
            }
            "conversation.close" => {
                let params = target_params!(ConversationCloseParams);
                service
                    .close(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied: true,
                    },
                ))
            }
            "conversation.archive" | "conversation.unarchive" => {
                let params = target_params!(ConversationArchiveParams);
                let applied = service
                    .archive(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        frame.method == "conversation.archive",
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied,
                    },
                ))
            }
            "artifact.get" | "artifact.versions" | "artifact.revise" => {
                Box::pin(artifact_answer(state, session, service, frame)).await
            }
            "artifact.comments" => {
                let params = params!(ArtifactCommentsParams);
                let conversation = named_chat(params.conversation_id.as_deref())?;
                if let Err(code) =
                    super::read_access::admit_conversation(state, session, &conversation).await
                {
                    return Ok(failure(&frame.id, code));
                }
                let reader =
                    match super::read_access::peer_artifact_read(state, session, &conversation)
                        .await
                    {
                        Ok(Some(())) => CommentReader::AdmittedByGrant,
                        Ok(None) => CommentReader::Checked,
                        Err(code) => return Ok(failure(&frame.id, code)),
                    };
                let target = super::artifact_comments::CommentTarget {
                    reach: ArtifactReach::Chat(conversation, reader),
                    caller: caller(frame.id.clone()),
                    actor: session_caller(frame.id.clone()),
                    artifact: super::artifact_comments::artifact(&params.artifact_id)?,
                };
                let after = params
                    .cursor
                    .as_deref()
                    .map(super::artifact_comments::cursor)
                    .transpose()?;
                super::artifact_comments::read(state, session, service, &frame.id, target, after)
                    .await
            }
            "artifact.replies" => {
                let params = params!(ArtifactRepliesParams);
                let conversation = named_chat(params.conversation_id.as_deref())?;
                if let Err(code) =
                    super::read_access::admit_conversation(state, session, &conversation).await
                {
                    return Ok(failure(&frame.id, code));
                }
                let reader =
                    match super::read_access::peer_artifact_read(state, session, &conversation)
                        .await
                    {
                        Ok(Some(())) => CommentReader::AdmittedByGrant,
                        Ok(None) => CommentReader::Checked,
                        Err(code) => return Ok(failure(&frame.id, code)),
                    };
                let target = super::artifact_comments::CommentTarget {
                    reach: ArtifactReach::Chat(conversation, reader),
                    caller: caller(frame.id.clone()),
                    actor: session_caller(frame.id.clone()),
                    artifact: super::artifact_comments::artifact(&params.artifact_id)?,
                };
                super::artifact_comments::replies(
                    state,
                    session,
                    service,
                    &frame.id,
                    target,
                    (
                        super::artifact_comments::comment_id(&params.comment_id)?,
                        super::artifact_comments::cursor(&params.before)?,
                    ),
                )
                .await
            }
            "artifact.comment" => {
                let params = params!(ArtifactCommentParams);
                let chat = named_chat(params.conversation_id.as_deref())?;
                target_params!(@admit chat, crate::conversation::application::AccessAction::Act);
                let ask = super::artifact_comments::thread_ask(&params)?;
                {
                    let target = super::artifact_comments::CommentTarget {
                        reach: ArtifactReach::Chat(chat, CommentReader::Checked),
                        caller: caller(params.request_id.clone()),
                        actor: session_caller(params.request_id.clone()),
                        artifact: super::artifact_comments::artifact(&params.artifact_id)?,
                    };
                    super::artifact_comments::write(state, session, service, &frame.id, target, ask)
                        .await
                }
            }
            "artifact.reply" => {
                let params = params!(ArtifactReplyParams);
                let chat = named_chat(params.conversation_id.as_deref())?;
                target_params!(@admit chat, crate::conversation::application::AccessAction::Act);
                let ask = super::artifact_comments::reply_ask(&params)?;
                {
                    let target = super::artifact_comments::CommentTarget {
                        reach: ArtifactReach::Chat(chat, CommentReader::Checked),
                        caller: caller(params.request_id.clone()),
                        actor: session_caller(params.request_id.clone()),
                        artifact: super::artifact_comments::artifact(&params.artifact_id)?,
                    };
                    super::artifact_comments::write(state, session, service, &frame.id, target, ask)
                        .await
                }
            }
            "artifact.resolve" => {
                let params = params!(ArtifactResolveParams);
                let chat = named_chat(params.conversation_id.as_deref())?;
                target_params!(@admit chat, crate::conversation::application::AccessAction::Act);
                let ask = super::artifact_comments::resolve_ask(&params)?;
                {
                    let target = super::artifact_comments::CommentTarget {
                        reach: ArtifactReach::Chat(chat, CommentReader::Checked),
                        caller: caller(params.request_id.clone()),
                        actor: session_caller(params.request_id.clone()),
                        artifact: super::artifact_comments::artifact(&params.artifact_id)?,
                    };
                    super::artifact_comments::write(state, session, service, &frame.id, target, ask)
                        .await
                }
            }
            "conversation.rename" => {
                let params = target_params!(ConversationRenameParams);
                // The domain owns what a title may be; the schema only bounds it.
                let title = ConversationTitle::new(&params.title)
                    .map_err(|_| ConversationError::InvalidInput)?;
                let applied = service
                    .rename(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        title,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied,
                    },
                ))
            }
            "conversation.decisions" => {
                let params = target_params!(ConversationDecisionsParams);
                let read = service
                    .decisions(
                        conversation_id(&params.conversation_id)?,
                        caller(frame.id.clone()),
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationDecisionsResult {
                        decisions: read.decisions.into_iter().map(wire_decision).collect(),
                        complete: read.complete,
                    },
                ))
            }
            "conversation.pauseAutoPick" => {
                let params = target_params!(ConversationPauseAutoPickParams);
                let applied = service
                    .pause_auto_pick(
                        conversation_id(&params.conversation_id)?,
                        caller(frame.id.clone()),
                        &params.ask_id,
                        params.paused,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationPauseAutoPickResult { applied },
                ))
            }
            "decision.explain" => {
                let params = params!(DecisionExplainParams);
                let target_conversation = params
                    .conversation_id
                    .as_deref()
                    .map(conversation_id)
                    .transpose()?;
                let outcome = service
                    .explain_decision(
                        caller(frame.id.clone()),
                        target_conversation,
                        params.ask_id,
                        params.reason,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &DecisionExplainResult {
                        ask_id: outcome.ask_id,
                        reason: outcome.reason,
                        explained_at_ms: outcome.explained_at_ms,
                    },
                ))
            }
            "decision.log" => {
                let params = params!(DecisionLogParams);
                let limit = params
                    .limit
                    .map(|value| {
                        usize::try_from(value).map_err(|_| ConversationError::InvalidInput)
                    })
                    .transpose()?;
                let page = service
                    .decision_log(
                        caller(frame.id.clone()),
                        params.project_id,
                        params.cursor,
                        limit,
                    )
                    .await?;
                match fitted_decision_log(&frame.id, page) {
                    Ok(result) => Ok(success(&frame.id, &result)),
                    Err(code) => Ok(failure(&frame.id, code)),
                }
            }
            "decision.overview" => {
                let params = params!(DecisionOverviewParams);
                let overview = service
                    .decision_overview(caller(frame.id.clone()), params.project_id)
                    .await?;
                match fitted_decision_overview(&frame.id, wire_decision_overview(overview)) {
                    Ok(result) => Ok(success(&frame.id, &result)),
                    Err(code) => Ok(failure(&frame.id, code)),
                }
            }
            "decision.helperSettings" => {
                let params = params!(DecisionHelperSettingsParams);
                let helper = service
                    .helper_settings(caller(frame.id.clone()), params.project_id)
                    .await?;
                Ok(success(&frame.id, &wire_helper_settings(helper)))
            }
            "decision.setHelper" => {
                let params = params!(DecisionSetHelperParams);
                let change = parse_helper_change(params.change)?;
                let helper = service
                    .set_helper_settings(
                        caller(frame.id.clone()),
                        params.project_id,
                        change,
                        params.base_rev,
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &DecisionSetHelperResult {
                        helper: wire_helper_settings(helper),
                    },
                ))
            }
            "decision.helperQueue" => {
                let params = params!(DecisionHelperQueueParams);
                let queue = service
                    .helper_queue(caller(frame.id.clone()), params.project_id)
                    .await?;
                let raw = DecisionHelperQueueResult {
                    screening: queue.screening,
                    returned: queue
                        .returned
                        .into_iter()
                        .filter_map(wire_helper_return)
                        .collect(),
                    answered: queue
                        .answered
                        .into_iter()
                        .filter_map(wire_helper_answered)
                        .collect(),
                    truncated: queue.truncated,
                };
                match fitted_helper_queue(&frame.id, raw) {
                    Ok(result) => Ok(success(&frame.id, &result)),
                    Err(code) => Ok(failure(&frame.id, code)),
                }
            }
            "decision.showAnyway" => {
                let params = params!(DecisionShowAnywayParams);
                let id = conversation_id(&params.conversation_id)?;
                let ask = service
                    .show_decision_anyway(caller(frame.id.clone()), id, params.ask_id)
                    .await?;
                Ok(success(
                    &frame.id,
                    &DecisionShowAnywayResult { ask: wire_ask(ask) },
                ))
            }
            "decision.forgetNote" => {
                let params = params!(DecisionForgetNoteParams);
                let deleted = service
                    .forget_helper_note(caller(frame.id.clone()), params.note_id)
                    .await?;
                Ok(success(&frame.id, &DecisionForgetNoteResult { deleted }))
            }
            "project.rules" => {
                let params = params!(ProjectRulesParams);
                let read = service
                    .project_rules(
                        caller(frame.id.clone()),
                        params.project_id,
                        params.rule_id,
                        params.include_inactive.unwrap_or(false),
                        params.include_history.unwrap_or(false),
                    )
                    .await?;
                let result = ProjectRulesResult {
                    project_id: read.project_id,
                    rules: read.rules.into_iter().map(wire_project_rule).collect(),
                    proposals: read
                        .proposals
                        .into_iter()
                        .map(wire_project_rule_proposal)
                        .collect(),
                    truncated: false,
                };
                match fitted_project_rules(&frame.id, result) {
                    Ok(fitted) => Ok(success(&frame.id, &fitted)),
                    Err(code) => Ok(failure(&frame.id, code)),
                }
            }
            "rule.change" => {
                let params = params!(RuleChangeParams);
                let op = match params.action {
                    RuleChangeAction::Propose => RuleChangeOp::Propose,
                    RuleChangeAction::Confirm => RuleChangeOp::Confirm,
                    RuleChangeAction::Reject => RuleChangeOp::Reject,
                    RuleChangeAction::Edit => RuleChangeOp::Edit,
                    RuleChangeAction::Retire => RuleChangeOp::Retire,
                    RuleChangeAction::Decline => RuleChangeOp::Decline,
                    RuleChangeAction::AskQuestion => RuleChangeOp::AskQuestion,
                };
                let source = params.source.map(parse_rule_source).transpose()?;
                let outcome = service
                    .change_rule(
                        caller(frame.id.clone()),
                        RuleChangeRequest {
                            project_id: params.project_id,
                            op,
                            rule_id: params.rule_id,
                            proposal_id: params.proposal_id,
                            base_rev: params.base_rev,
                            text: params.text,
                            source,
                        },
                    )
                    .await?;
                let result = RuleChangeResult {
                    project_id: outcome.project_id,
                    rule: outcome.rule.map(wire_project_rule),
                    proposal: outcome.proposal.map(wire_project_rule_proposal),
                    ask_id: outcome.ask_id,
                    truncated: false,
                };
                match fitted_rule_change(&frame.id, result) {
                    Ok(fitted) => Ok(success(&frame.id, &fitted)),
                    Err(code) => Ok(failure(&frame.id, code)),
                }
            }
            "conversation.delete" => {
                let params = target_params!(
                    ConversationDeleteParams,
                    crate::conversation::application::AccessAction::Erase
                );
                let applied = service
                    .delete_with(
                        conversation_id(&params.conversation_id)?,
                        caller(params.request_id.clone()),
                        if params.delete_artifacts.unwrap_or(false) {
                            nessa_artifacts::application::ChatArtifacts::Delete
                        } else {
                            nessa_artifacts::application::ChatArtifacts::Keep
                        },
                    )
                    .await?;
                Ok(success(
                    &frame.id,
                    &ConversationMutationResult {
                        request_id: params.request_id,
                        applied,
                    },
                ))
            }
            _ => Ok(failure(
                &frame.id,
                ConversationErrorCode::UnknownMethod.as_str(),
            )),
        }
    }
    .await;
    result
}

/// A refused conversation command — any method, reads included — as one
/// warning in the gateway log, at the socket's answer to every request,
/// passive record reads included: admission, share commands, a check answering its own code, and an error
/// alike. Only the method and the wire code; the causes a code keeps only
/// one of are the line `trace_refusal_causes` writes beside it. A read's own
/// span may also have warned.
pub(super) fn trace_refused_command(method: &str, response: &OutgoingMessage) {
    if let OutgoingMessage::Response(ResponseFrame {
        ok: false,
        error: Some(error),
        ..
    }) = response
    {
        trace_refused(method, &error.code);
    }
}

pub(super) fn trace_refused(method: &str, code: &str) {
    if !method.starts_with("conversation.")
        && !method.starts_with("decision.")
        && !method.starts_with("project.")
        && !method.starts_with("rule.")
    {
        return;
    }
    tracing::warn!(method, code, "conversation command refused");
}

/// Every cause behind a refusal answered as an error, beside its
/// `conversation command refused` line: the wire code keeps only one.
fn trace_refusal_causes(method: &str, error: &ConversationError) {
    tracing::warn!(
        method,
        code = error_code(error).as_str(),
        causes = %refusal_causes(error),
        "conversation command refusal causes",
    );
}

/// Refuse a review's or a question's key that is not 32 lowercase hex
/// digits, as the view lists it.
fn interaction_key(key: &str) -> Result<(), ConversationError> {
    if nessa_protocol::conversation::view::is_interaction_key(key) {
        Ok(())
    } else {
        Err(ConversationError::InvalidInput)
    }
}

/// List and revoke remembered rules. Who may is the authenticated
/// membership, not the turn-initiation category admission used.
async fn dispatch_permission_rules(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let principal = match authenticated_rule_principal(state, session).await {
        Ok(principal) => principal,
        Err(code) => return failure(&frame.id, code),
    };
    let rules = match remembered_rules(state, &frame.id) {
        Ok(rules) => rules,
        Err(response) => return *response,
    };
    match frame.method.as_str() {
        "conversation.permissionRules" => {
            let Ok(params) =
                serde_json::from_value::<ConversationPermissionRulesParams>(frame.params)
            else {
                return failure(&frame.id, ConversationErrorCode::InvalidRequest.as_str());
            };
            match rules.list(principal) {
                Ok(listed) => success(
                    &frame.id,
                    &ConversationPermissionRulesResult {
                        request_id: params.request_id,
                        rules: listed.into_iter().filter_map(listed_rule).collect(),
                    },
                ),
                Err(error) => failure(&frame.id, catalog_code(error)),
            }
        }
        "conversation.revokePermissionRule" => {
            let Ok(params) =
                serde_json::from_value::<ConversationRevokePermissionRuleParams>(frame.params)
            else {
                return failure(&frame.id, ConversationErrorCode::InvalidRequest.as_str());
            };
            let Ok(actor) = caller(session, params.request_id.clone()).actor() else {
                return failure(&frame.id, ConversationErrorCode::InvalidRequest.as_str());
            };
            match rules.revoke(&params.rule_id, principal, &actor) {
                Ok(applied) => success(
                    &frame.id,
                    &ConversationRevokePermissionRuleResult {
                        request_id: params.request_id,
                        applied,
                    },
                ),
                Err(error) => failure(&frame.id, catalog_code(error)),
            }
        }
        _ => failure(&frame.id, ConversationErrorCode::UnknownMethod.as_str()),
    }
}

/// The membership Cedar's rule policy is asked about.
///
/// An admin is the local owner or one of that owner's surfaces. A member is
/// a grant, which the rule policy refuses. Admission maps every unpaired
/// session to an owner turn; that category is not this decision.
async fn authenticated_rule_principal(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<RulePrincipal, &'static str> {
    let snapshot = ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute(session)
    .await
    .map_err(super::socket::admission_code)?;
    Ok(match snapshot.membership.role() {
        MembershipRole::Admin => RulePrincipal::Owner,
        MembershipRole::Member => RulePrincipal::Grant,
    })
}

/// Who an answer is recorded as.
///
/// A remember choice needs the authenticated membership. Any other option
/// does not: a failed membership read must not refuse an ordinary once answer.
fn permission_caller_for_option(
    option_id: &str,
    principal: Result<RulePrincipal, &'static str>,
) -> Result<PermissionCaller, &'static str> {
    if !is_remember_option(option_id) {
        return Ok(PermissionCaller::Grant);
    }
    principal.map(noted_permission_caller)
}

fn noted_permission_caller(principal: RulePrincipal) -> PermissionCaller {
    match principal {
        RulePrincipal::Owner => PermissionCaller::Owner,
        RulePrincipal::Grant => PermissionCaller::Grant,
    }
}

/// The remembered rules, or the refusal when this gateway has none.
///
/// Who may read or change them is Cedar's answer, from the authenticated
/// membership. This does not decide that.
fn remembered_rules<'a>(
    state: &'a ProductRouteState,
    request_id: &str,
) -> Result<&'a dyn PermissionRuleCatalog, Box<OutgoingMessage>> {
    state
        .conversation
        .permission_rules
        .as_deref()
        .map(|rules| rules as &dyn PermissionRuleCatalog)
        .ok_or_else(|| {
            Box::new(failure(
                request_id,
                ConversationErrorCode::ConversationsNotConfigured.as_str(),
            ))
        })
}

fn catalog_code(error: RuleCatalogError) -> &'static str {
    match error {
        RuleCatalogError::Refused => "forbidden",
        RuleCatalogError::Unavailable => "temporarily_unavailable",
    }
}

fn listed_rule(rule: ListedPermissionRule) -> Option<PermissionRule> {
    let effect = match rule.effect {
        "allow" => PermissionRuleEffect::Allow,
        "deny" => PermissionRuleEffect::Deny,
        _ => return None,
    };
    Some(PermissionRule {
        id: rule.id,
        revision: rule.revision,
        workspace: rule.workspace,
        source: rule.source,
        tool: rule.tool,
        site: rule.site,
        effect,
    })
}

/// Registers the first-token clock for one freshly queued send.
///
/// `admitted` runs on the admission task, before the runner starts. The
/// clock is the time the send began, not the time the runner was started.
struct FirstTokenNotice {
    timings: Arc<super::turn_timing::TurnTimings>,
    conversation_id: String,
    execution_id: String,
    started_ms: u64,
}

impl AdmissionNotice for FirstTokenNotice {
    fn admitted(&self) {
        self.timings
            .sent(&self.conversation_id, &self.execution_id, self.started_ms);
    }
}

pub(super) struct ReadView {
    pub(super) view: WireConversationView,
    pub(super) cursor: Option<CommittedCursor>,
    pub(super) live_route: Option<PeerLiveRecordSelection>,
}

/// The view `conversation.read` answers, with where in the committed history
/// it was folded through. A subscription's frame is this same read
/// (`docs/design/record-subscriptions.md`), so there is one read path.
pub(super) async fn read_view(
    state: &ProductRouteState,
    service: &ConversationService,
    session: &AuthenticatedSession,
    id: &ConversationId,
    request_id: &str,
    opening: ReadOpening,
    granted: Option<&GrantedConversationRead>,
) -> Result<ReadView, ConversationError> {
    let replica = match granted {
        Some(_) => None,
        None => super::shared_chat::open_replica(state, session, id).await?,
    };
    if let Some(opened) = replica {
        state
            .local_timings
            .observe(&opened.view, state.clock.unix_milliseconds());
        // A replica with no transcript cursor is not a view. An empty
        // incarnation is not one the client will accept.
        if opened.cursor.incarnation.is_empty() {
            return Err(ConversationError::Unavailable);
        }
        // The grantor's model may not be installed here. The transcript still
        // renders; this gateway is not going to run that agent. A replica
        // with no selection is not given a passive view: there is no saved
        // agent to keep.
        let mut view = wire_view(state, opened.view, WithoutListing::Passive).await?;
        name_note_authors(state, session, &mut view).await;
        return Ok(ReadView {
            view,
            cursor: Some(opened.cursor),
            live_route: opened.live_route,
        });
    }
    let read = match granted {
        Some(admission) => service.read_granted_view(admission).await,
        None => {
            service
                .read_at(id.clone(), caller(session, request_id.to_owned()), opening)
                .await
        }
    };
    // After the service answers, so a refusal keeps the error it returned.
    // The subscriber is the gateway log; nothing here changes the frame the
    // caller is sent.
    trace_conversation_read(id, read.as_ref().err());
    let (view, cursor) = read?;
    state
        .local_timings
        .observe(&view, state.clock.unix_milliseconds());
    let mut view = if granted.is_some() {
        let mut fields = passive_view_fields(state, view)?;
        publish_retry(&mut fields, None);
        serde_json::from_value(Value::Object(fields)).map_err(|_| ConversationError::Unavailable)?
    } else {
        wire_view(state, view, WithoutListing::Unavailable).await?
    };
    name_note_authors(state, session, &mut view).await;
    Ok(ReadView {
        view,
        cursor,
        live_route: None,
    })
}

/// Each comment's author named from the reader's own organization registry,
/// as it holds them now. The registry is the one owner of a name; a person
/// it does not hold, or a registry that cannot be read, leaves the name off
/// and the window shows its fallback.
async fn name_note_authors(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    view: &mut WireConversationView,
) {
    let names = person_names(
        state,
        session,
        view.notes
            .iter()
            .filter_map(|note| note.author.person.as_deref())
            .chain(artifact_people(&view.artifacts)),
    )
    .await;
    name_notes(&mut view.notes, &names, session.context().principal_id());
    name_artifacts(&mut view.artifacts, &names);
}

async fn person_names<'a>(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    people: impl Iterator<Item = &'a str>,
) -> std::collections::BTreeMap<PrincipalId, nessa_auth::domain::PersonName> {
    let people: Vec<PrincipalId> = people
        .filter_map(|person| PrincipalId::new(person).ok())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    match (people.is_empty(), state.accounts.people.as_ref()) {
        (false, Some(registry)) => registry
            .names(session.context().organization_id(), &people)
            .await
            .unwrap_or_default(),
        _ => std::collections::BTreeMap::new(),
    }
}

fn artifact_people(artifacts: &[WireArtifact]) -> impl Iterator<Item = &str> {
    artifacts
        .iter()
        .filter(|artifact| matches!(artifact.actor.kind, ArtifactActorKind::Person))
        .map(|artifact| artifact.actor.person.as_str())
}

fn name_artifacts(
    artifacts: &mut [WireArtifact],
    names: &std::collections::BTreeMap<PrincipalId, nessa_auth::domain::PersonName>,
) {
    for artifact in artifacts {
        if !matches!(artifact.actor.kind, ArtifactActorKind::Person) {
            continue;
        }
        artifact.actor.person_name = PrincipalId::new(&artifact.actor.person)
            .ok()
            .and_then(|person| names.get(&person))
            .map(|name| name.as_str().to_owned());
    }
}

/// Each note's `personName` from `names`, by its author's principal, and
/// `you` on the notes `reader` left; a note whose author `names` does not
/// hold carries no name.
fn name_notes(
    notes: &mut [nessa_protocol::product::generated::ConversationNote],
    names: &std::collections::BTreeMap<PrincipalId, nessa_auth::domain::PersonName>,
    reader: &PrincipalId,
) {
    for note in notes {
        let person = note
            .author
            .person
            .as_deref()
            .and_then(|person| PrincipalId::new(person).ok());
        note.author.person_name = person
            .as_ref()
            .and_then(|person| names.get(person))
            .map(|name| name.as_str().to_owned());
        note.author.you = person
            .as_ref()
            .is_some_and(|person| person == reader)
            .then_some(true);
    }
}

/// The list `conversation.list` answers; a list subscription's frame is this
/// same read. Its callers have asked `read_access::admit_list`.
pub(super) async fn read_list(
    state: &ProductRouteState,
    service: &ConversationService,
    session: &AuthenticatedSession,
    archived: bool,
    request_id: &str,
    scope: &CatalogueReader,
) -> Result<(ConversationListResult, Option<CatalogueHead>), ConversationError> {
    let listed = service
        .list_for(
            caller(session, request_id.to_owned()),
            archived,
            &scope.reader,
            &scope.owner,
            scope.policy.as_deref(),
        )
        .await;
    // The desktop's index asks this list first. An incomplete list continues
    // as conversation.observe. The subject tells a list from a read.
    trace_conversation_index(listed.as_ref().err());
    let (listed, head) = listed?;
    let mut listed = list_result(listed, state.view_clock.unix_milliseconds());
    super::read_access::admit_index_rows(state, session, &listed.conversations).await?;
    if let Some(appended) = append_shared(
        state,
        session,
        &scope.reader,
        archived,
        &mut SharedPage {
            rows: &mut listed.conversations,
            complete: &mut listed.complete,
            limit: crate::conversation::application::MAX_LISTED_CONVERSATIONS,
            skip: 0,
            expected: None,
        },
    )
    .await?
    {
        listed.shared_conversation_ids = appended.shared_ids;
    }
    // The frame keeps the newest rows. A granted chat appended after the
    // local page would otherwise be the first row cut when the frame fills.
    listed.conversations.sort_by(|left, right| {
        right
            .updated_at_ms
            .cmp(&left.updated_at_ms)
            .then_with(|| left.conversation_id.cmp(&right.conversation_id))
    });
    Ok((listed, head))
}

/// One catalogue page shared chats may be appended to.
struct SharedPage<'a> {
    rows: &'a mut Vec<ConversationSummary>,
    complete: &'a mut bool,
    limit: usize,
    /// How many replicas an earlier page of this walk already returned.
    skip: usize,
    /// The replica-list fingerprint that `skip` was counted in. `None` on the
    /// first page of a walk.
    expected: Option<u32>,
}

/// The owner's list also names chats a peer granted, from the peer cache,
/// when Cedar's `owner.list` allows this caller that catalogue. Rows are
/// appended only when the local page is already complete. The shared ids are
/// still returned then, so an incomplete local page can drop a revoked grant.
/// Replicas that do not fit keep the page incomplete. The `Some` offset is
/// where the next page starts, and only when this page could not hold them.
/// A cache that cannot be read leaves the local rows in place and names no
/// shared ids.
async fn append_shared(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    reader: &Reader,
    archived: bool,
    page: &mut SharedPage<'_>,
) -> Result<Option<super::shared_chat::SharedAppend>, ConversationError> {
    if !matches!(reader, Reader::Owner) {
        return Ok(None);
    }
    if !super::shared_chat::catalogue_admitted(state, session, true).await? {
        return Ok(None);
    }
    let Some(chats) = super::shared_chat::source(state) else {
        return Ok(None);
    };
    match chats.list(archived).await {
        Ok(mut catalogue) => {
            let local = super::shared_chat::local_ids(state, &catalogue.rows).await?;
            catalogue.rows = super::shared_chat::omit_local(catalogue.rows, &local);
            let shared_ids = catalogue
                .complete
                .then(|| {
                    catalogue
                        .rows
                        .iter()
                        .map(|row| row.conversation_id.clone())
                        .collect()
                })
                .and_then(super::shared_chat::shared_membership);
            if !*page.complete {
                return Ok(Some(super::shared_chat::SharedAppend {
                    next: None,
                    fingerprint: super::shared_chat::replica_fingerprint(&catalogue.rows),
                    shared_ids,
                }));
            }
            let mut appended = super::shared_chat::append_catalogue(
                page.rows,
                catalogue,
                page.limit,
                page.complete,
                page.skip,
                page.expected,
            );
            appended.shared_ids = shared_ids;
            Ok(Some(appended))
        }
        Err(error) => {
            tracing::warn!(
                error = %error,
                "shared chats were left out of the conversation list"
            );
            *page.complete = false;
            Ok(None)
        }
    }
}

fn usage_limit_preference_facts(
    snapshot: &AccessSnapshot,
    gateway: &Resource,
) -> UsageLimitPreferenceFacts {
    UsageLimitPreferenceFacts {
        principal_id: snapshot.credential.principal_id().as_str().to_owned(),
        organization_id: snapshot.membership.organization_id().as_str().to_owned(),
        role: match snapshot.membership.role() {
            MembershipRole::Admin => "admin",
            MembershipRole::Member => "member",
        }
        .to_owned(),
        active: snapshot.membership.is_active(),
        grants: snapshot
            .credential
            .grants()
            .iter()
            .map(|grant| UsageLimitPreferenceGrant {
                action: grant.action().as_str().to_owned(),
                resource_id: grant.resource().id().as_str().to_owned(),
                organization_id: grant.resource().organization_id().as_str().to_owned(),
            })
            .collect(),
        gateway_id: gateway.id().as_str().to_owned(),
        gateway_organization: gateway.organization_id().as_str().to_owned(),
    }
}

/// Who sends a conversation command: the credential's verified identity.
/// The caller's optional client metadata is deliberately not used to
/// attribute SDK commands.
pub(super) fn caller(session: &AuthenticatedSession, request_id: String) -> ConversationCaller {
    let context = session.context();
    ConversationCaller {
        organization_id: context.organization_id().clone(),
        principal_id: context.principal_id().clone(),
        surface_id: context.credential_id().as_str().to_owned(),
        action_id: request_id,
        person: None,
    }
}

fn permission_answer_failure(
    request_id: &str,
    error: AgentError,
    selection: PermissionSelectionState,
) -> OutgoingMessage {
    let selection_state = match selection {
        PermissionSelectionState::Pending => ConversationPermissionSelectionState::Pending,
        PermissionSelectionState::Consumed => ConversationPermissionSelectionState::Consumed,
        PermissionSelectionState::Unknown => ConversationPermissionSelectionState::Unknown,
    };
    let details = ConversationPermissionAnswerErrorDetails { selection_state };
    failure_with_details(
        request_id,
        error_code(&ConversationError::Agent(error)).as_str(),
        serde_json::to_value(details).expect("generated error details serialize"),
    )
}

fn requested_conversation(
    params: &ConversationCreateParams,
) -> Result<RequestedConversation, ConversationError> {
    Ok(RequestedConversation {
        agent: requested_agent(params.agent.as_deref()),
        model: params.model.clone(),
        approval_mode: params.approval_mode.map(approval_mode),
        environment: params.environment.clone(),
        channel: requested_channel(params.channel_id.as_deref())?,
        fork: false,
    })
}
/// A channel id as asked: one that is not an id is an invalid request.
fn requested_channel(
    channel: Option<&str>,
) -> Result<Option<crate::conversation::domain::ChannelId>, ConversationError> {
    channel
        .map(crate::conversation::domain::ChannelId::new)
        .transpose()
        .map_err(|_| ConversationError::InvalidInput)
}
fn requested_conversation_from_receipt(
    params: &ConversationReceiptParams,
) -> Result<RequestedConversation, ConversationError> {
    if params.execution_id.is_some()
        || params.expected_ask_id.is_some()
        || params.returns_ask.is_some()
        || params.follow_up_of.is_some()
        || params.text.is_some()
        || params.attachments.is_some()
        || params.files.is_some()
        || params.uploads.is_some()
    {
        return Err(ConversationError::InvalidInput);
    }
    Ok(RequestedConversation {
        agent: requested_agent(params.agent.as_deref()),
        model: params.model.clone(),
        approval_mode: params.approval_mode.map(approval_mode),
        environment: params.environment.clone(),
        channel: requested_channel(params.channel_id.as_deref())?,
        fork: false,
    })
}
fn switch_result(
    request_id: String,
    mode: Option<ConversationApprovalMode>,
) -> ConversationSwitchAgentResult {
    ConversationSwitchAgentResult {
        request_id,
        applied: mode.is_some(),
        approval_mode: mode.map(wire_mode),
    }
}

fn wire_mode(mode: ConversationApprovalMode) -> WireApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => WireApprovalMode::Ask,
        ConversationApprovalMode::Auto => WireApprovalMode::Auto,
        ConversationApprovalMode::Full => WireApprovalMode::Full,
    }
}

fn approval_mode(mode: WireApprovalMode) -> ConversationApprovalMode {
    match mode {
        WireApprovalMode::Ask => ConversationApprovalMode::Ask,
        WireApprovalMode::Auto => ConversationApprovalMode::Auto,
        WireApprovalMode::Full => ConversationApprovalMode::Full,
    }
}
fn submitted_artifact(
    artifact: Option<&nessa_protocol::product::generated::ConversationArtifactReference>,
) -> Option<SubmittedArtifact> {
    artifact.map(|artifact| SubmittedArtifact {
        artifact: artifact.artifact_id.clone(),
        version: u32::try_from(artifact.version).unwrap_or(u32::MAX),
        quote: artifact.quote.clone(),
        comment: artifact.comment_id.clone(),
    })
}

async fn artifact_answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    service: &ConversationService,
    frame: RequestFrame,
) -> Result<OutgoingMessage, ConversationError> {
    async fn admitted(
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        conversation: &str,
        writes: bool,
    ) -> Result<Result<(ConversationId, CommentReader), &'static str>, ConversationError> {
        let id = conversation_id(conversation)?;
        if !writes {
            if let Err(code) = super::read_access::admit_conversation(state, session, &id).await {
                return Ok(Err(code));
            }
            return Ok(
                match super::read_access::peer_artifact_read(state, session, &id).await {
                    Ok(Some(())) => Ok((id, CommentReader::AdmittedByGrant)),
                    Ok(None) => Ok((id, CommentReader::Checked)),
                    Err(code) => Err(code),
                },
            );
        }
        if let Err(code) = super::read_access::admit_command_target(
            state,
            session,
            &id,
            crate::conversation::application::AccessAction::Act,
        )
        .await
        {
            return Ok(Err(code));
        }
        super::shared_chat::refuse_write(state, session, &id).await?;
        Ok(Ok((id, CommentReader::Checked)))
    }
    match frame.method.as_str() {
        "artifact.revise" => {
            let params: ArtifactReviseParams = serde_json::from_value(frame.params)
                .map_err(|_| ConversationError::InvalidInput)?;
            let id = match admitted(state, session, &params.conversation_id, true).await? {
                Ok((id, _)) => id,
                Err(code) => return Ok(failure(&frame.id, code)),
            };
            let artifact = ArtifactId::parse(&params.artifact_id)
                .map_err(|_| ConversationError::InvalidInput)?;
            let written = service
                .revise(
                    id,
                    caller(session, params.request_id.clone()),
                    ArtifactRevise {
                        artifact,
                        base_version: u32::try_from(params.base_version)
                            .map_err(|_| ConversationError::InvalidInput)?,
                        digest: params.upload.digest,
                        size: params.upload.size,
                        replace: params.replace,
                    },
                )
                .await?;
            Ok(success(
                &frame.id,
                &ArtifactWriteResult {
                    request_id: params.request_id,
                    artifact_id: written.id.to_string(),
                    version: u64::from(written.version),
                    change: written.change,
                },
            ))
        }
        _ => {
            let (conversation, artifact) = read_ask(&frame.method, frame.params)?;
            let conversation = conversation.ok_or(ConversationError::InvalidInput)?;
            let (id, reader) = match admitted(state, session, &conversation, false).await? {
                Ok(admitted) => admitted,
                Err(code) => return Ok(failure(&frame.id, code)),
            };
            let reach = ArtifactReach::Chat(id, reader);
            artifact_read(
                state,
                session,
                service,
                (&frame.id, &frame.method),
                &reach,
                artifact,
            )
            .await
        }
    }
}

pub(super) fn read_ask(
    method: &str,
    params: Value,
) -> Result<(Option<String>, ArtifactId), ConversationError> {
    let invalid = |_| ConversationError::InvalidInput;
    let (conversation, artifact) = if method == ProductMethod::ArtifactGet.as_str() {
        let params: ArtifactGetParams = serde_json::from_value(params).map_err(invalid)?;
        (params.conversation_id, params.artifact_id)
    } else {
        let params: ArtifactVersionsParams = serde_json::from_value(params).map_err(invalid)?;
        (params.conversation_id, params.artifact_id)
    };
    Ok((conversation, super::artifact_comments::artifact(&artifact)?))
}

pub(super) async fn artifact_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    service: &ConversationService,
    (frame_id, method): (&str, &str),
    reach: &ArtifactReach,
    artifact: ArtifactId,
) -> Result<OutgoingMessage, ConversationError> {
    let listing = service
        .artifact_versions(reach, &caller(session, frame_id.to_owned()), &artifact)
        .await?;
    let mut versions = listing
        .versions
        .iter()
        .map(|version| wire_artifact(&listing.artifact, version))
        .collect::<Result<Vec<_>, _>>()?;
    let names = person_names(state, session, artifact_people(&versions)).await;
    name_artifacts(&mut versions, &names);
    let change = listing.artifact.change;
    if method == ProductMethod::ArtifactGet.as_str() {
        let artifact = versions
            .into_iter()
            .last()
            .ok_or(ConversationError::ArtifactNotFound)?;
        return Ok(success(frame_id, &ArtifactGetResult { artifact, change }));
    }
    Ok(success(
        frame_id,
        &ArtifactVersionsResult {
            artifact_id: artifact.to_string(),
            versions,
            change,
        },
    ))
}

pub(super) fn named_chat(chat: Option<&str>) -> Result<ConversationId, ConversationError> {
    conversation_id(chat.ok_or(ConversationError::InvalidInput)?)
}

fn wire_artifact(
    artifact: &nessa_artifacts::application::Artifact,
    version: &nessa_artifacts::application::ArtifactVersion,
) -> Result<WireArtifact, ConversationError> {
    let viewed = crate::conversation::application::artifact_view(artifact, version);
    serde_json::to_value(viewed)
        .and_then(serde_json::from_value)
        .map_err(|_| ConversationError::Unavailable)
}

/// What `params` asks to send, with where it says it came from: `client`,
/// the connection's handshake client id, and whether it was spoken.
fn submitted_message(
    params: &ConversationSendParams,
    client: Option<&str>,
) -> Result<SubmittedMessage, ConversationError> {
    Ok(SubmittedMessage {
        expected_ask_id: params.expected_ask_id.clone(),
        returns_ask: params.returns_ask.unwrap_or(false),
        follow_up_of: params.follow_up_of.clone(),
        voice_grant_id: params.voice_grant_id.clone(),
        expected_selection: params
            .expected_selection
            .as_ref()
            .map(|selection| {
                Ok::<_, ConversationError>((
                    AgentId::parse(&selection.agent).ok_or(ConversationError::InvalidInput)?,
                    ConversationModelId::new(selection.model.clone())
                        .map_err(|_| ConversationError::InvalidInput)?,
                ))
            })
            .transpose()?,
        sent_from: client.map(|client| SentFrom {
            client: client.to_owned(),
            spoken: params.spoken.unwrap_or(false),
        }),
        uploads: params
            .uploads
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|file| SubmittedUpload {
                digest: file.digest.clone(),
                media_type: file.mime_type.clone(),
                size: file.size,
                name: file.name.clone(),
            })
            .collect(),
        text: params.text.clone(),
        images: params
            .attachments
            .iter()
            .map(|image| SubmittedImage {
                digest: image.digest.clone(),
                media_type: image.mime_type.clone(),
                size: image.size,
            })
            .collect(),
        files: params
            .files
            .iter()
            .map(|file| SubmittedFile {
                path: file.path.clone(),
            })
            .collect(),
        artifact: submitted_artifact(params.artifact.as_ref()),
    })
}
/// A creation's hints, its environment among them, name a creation; a receipt
/// for any other operation that carries one is malformed, not a lookup.
fn has_creation_hints(params: &ConversationReceiptParams) -> bool {
    params.agent.is_some()
        || params.model.is_some()
        || params.approval_mode.is_some()
        || params.environment.is_some()
}
fn submitted_message_from_receipt(
    params: &ConversationReceiptParams,
) -> Result<SubmittedMessage, ConversationError> {
    if has_creation_hints(params) {
        return Err(ConversationError::InvalidInput);
    }
    Ok(SubmittedMessage {
        expected_ask_id: params.expected_ask_id.clone(),
        returns_ask: params.returns_ask.unwrap_or(false),
        follow_up_of: params.follow_up_of.clone(),
        voice_grant_id: None,
        expected_selection: None,
        sent_from: None,
        uploads: params
            .uploads
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|file| SubmittedUpload {
                digest: file.digest.clone(),
                media_type: file.mime_type.clone(),
                size: file.size,
                name: file.name.clone(),
            })
            .collect(),
        text: params.text.clone().ok_or(ConversationError::InvalidInput)?,
        images: params
            .attachments
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|image| SubmittedImage {
                digest: image.digest.clone(),
                media_type: image.mime_type.clone(),
                size: image.size,
            })
            .collect(),
        files: params
            .files
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|file| SubmittedFile {
                path: file.path.clone(),
            })
            .collect(),
        artifact: submitted_artifact(params.artifact.as_ref()),
    })
}
/// Where a note stands, as the wire names it.
pub(super) fn note_state(state: &NoteState) -> ConversationMessageState {
    match state {
        NoteState::Recorded => ConversationMessageState::Recorded,
        NoteState::Pending => ConversationMessageState::Pending,
        NoteState::Assigned(_) => ConversationMessageState::Assigned,
        NoteState::Retired(_) => ConversationMessageState::Retired,
    }
}
/// The turn that took an assigned note.
pub(super) fn assigned_turn(state: &NoteState) -> Option<String> {
    match state {
        NoteState::Assigned(turn) => Some(turn.as_str().to_owned()),
        _ => None,
    }
}
/// Why a retired note was retired, as the wire names it.
pub(super) fn retired_reason(state: &NoteState) -> Option<ConversationMessageRetiredReason> {
    match state {
        NoteState::Retired(retirement) => Some(match retirement.reason {
            NoteRetirementReason::Expired => ConversationMessageRetiredReason::Expired,
            NoteRetirementReason::PermissionLost => {
                ConversationMessageRetiredReason::PermissionLost
            }
            NoteRetirementReason::Withdrawn => ConversationMessageRetiredReason::Withdrawn,
        }),
        _ => None,
    }
}

fn command_receipt(request_id: &str, receipt: &MutationReceipt) -> ConversationCommandReceipt {
    ConversationCommandReceipt {
        request_id: request_id.to_owned(),
        stage: match receipt.stage() {
            MutationStage::Accepted => ConversationCommandStage::Accepted,
            MutationStage::Attempted => ConversationCommandStage::Attempted,
            MutationStage::Settled => ConversationCommandStage::Settled,
        },
        outcome: receipt.outcome().map(|outcome| match outcome {
            MutationOutcome::Dispatched => ConversationCommandOutcome::Dispatched,
            MutationOutcome::Withdrawn => ConversationCommandOutcome::Withdrawn,
            MutationOutcome::Cancelled => ConversationCommandOutcome::Cancelled,
            MutationOutcome::AlreadyFinal => ConversationCommandOutcome::AlreadyFinal,
            MutationOutcome::NoEffect
            | MutationOutcome::RefusedBeforeAttempt
            | MutationOutcome::ModelChangedBeforeAttempt
            | MutationOutcome::AskChanged
            | MutationOutcome::AgentChangedBeforeAttempt => ConversationCommandOutcome::NoEffect,
            MutationOutcome::RefusedAfterSave => ConversationCommandOutcome::RefusedAfterSave,
            MutationOutcome::UnavailableAfterSave => {
                ConversationCommandOutcome::UnavailableAfterSave
            }
        }),
    }
}
fn command_receipt_from_creation(
    request_id: &str,
    receipt: &CreationReceipt,
) -> ConversationCommandReceipt {
    ConversationCommandReceipt {
        request_id: request_id.to_owned(),
        stage: match receipt.stage() {
            CreationStage::Accepted => ConversationCommandStage::Accepted,
            CreationStage::Attempted => ConversationCommandStage::Attempted,
            CreationStage::Ready => ConversationCommandStage::Ready,
        },
        outcome: None,
    }
}
pub(super) fn creation_failure(failure: CreationFailure<ConversationError>) -> ConversationError {
    match failure {
        CreationFailure::Target(error) => error,
        CreationFailure::Conflict => ConversationError::Agent(AgentError::SubmissionConflict),
        CreationFailure::Interrupted(_) => {
            ConversationError::Agent(AgentError::SubmissionUnresolved)
        }
        CreationFailure::Storage(CreationStorageError::Storage(error)) => {
            ConversationError::Storage(error)
        }
        CreationFailure::Storage(_) | CreationFailure::TaskFault(_) => {
            ConversationError::Unavailable
        }
    }
}
fn mutation_failure(failure: MutationFailure<ConversationError>) -> ConversationError {
    match failure {
        MutationFailure::Target(error) => error,
        MutationFailure::Conflict => ConversationError::Agent(AgentError::SubmissionConflict),
        MutationFailure::Interrupted(_) => {
            ConversationError::Agent(AgentError::SubmissionUnresolved)
        }
        MutationFailure::Storage(CreationStorageError::Storage(error)) => {
            ConversationError::Storage(error)
        }
        MutationFailure::Storage(_) | MutationFailure::TaskFault(_) => {
            ConversationError::Unavailable
        }
    }
}

pub(super) fn conversation_id(value: &str) -> Result<ConversationId, ConversationError> {
    ConversationId::new(value).map_err(|_| ConversationError::InvalidInput)
}

fn earlier_bounds(
    params: ConversationReadEarlierParams,
) -> Result<(ConversationBound, Option<ConversationBound>), ConversationError> {
    let turn = |value: u64| {
        usize::try_from(value)
            .map(ConversationBound::Turn)
            .map_err(|_| ConversationError::InvalidInput)
    };
    let before = match (params.before, params.before_turn) {
        (Some(before), None) => ConversationBound::Point(point(before)?),
        (None, Some(before)) => turn(before)?,
        _ => return Err(ConversationError::InvalidInput),
    };
    let after = match (params.after, params.from_turn) {
        (Some(after), None) => Some(ConversationBound::Point(point(after)?)),
        (None, Some(from)) => Some(turn(from)?),
        (None, None) => None,
        _ => return Err(ConversationError::InvalidInput),
    };
    Ok((before, after))
}

/// A point in a conversation's history, as a reader names it.
fn point(
    value: nessa_protocol::product::generated::ConversationPoint,
) -> Result<ConversationPoint, ConversationError> {
    let place = |value: u64| usize::try_from(value).map_err(|_| ConversationError::InvalidInput);
    Ok(ConversationPoint {
        execution_id: value.execution_id,
        at: value
            .at
            .map(|at| {
                Ok::<_, ConversationError>(ConversationPartPosition {
                    part: place(at.part)?,
                    byte: place(at.byte)?,
                })
            })
            .transpose()?,
    })
}

#[derive(Clone, Copy)]
enum WithoutListing {
    Passive,
    Unavailable,
}

/// The authenticated catalog owns display facts and preset descriptions. The
/// application view owns the committed selection; the wire joins them once.
///
/// It is stamped with the gateway's own time as `serverNowMs`, read from the
/// view clock as the view is made: the timeline each deadline's `dueAtMs` was
/// promised on, so a client measures the deadline against that rather than
/// its own clock (`a_view_carries_the_gateways_time_from_its_clock`).
async fn wire_view(
    state: &ProductRouteState,
    view: ApplicationConversationView,
    without_listing: WithoutListing,
) -> Result<WireConversationView, ConversationError> {
    let selection = view
        .selection
        .clone()
        .ok_or(ConversationError::Unavailable)?;
    let Some(listing) = state.agents_listing() else {
        return match without_listing {
            WithoutListing::Passive => passive_view(state, view).await,
            WithoutListing::Unavailable => Err(ConversationError::Unavailable),
        };
    };
    let model = listing
        .agents
        .iter()
        .find(|agent| agent.agent == selection.agent.name())
        .and_then(|agent| {
            agent
                .models
                .iter()
                .find(|model| model.model_id == selection.model)
        })
        .filter(|model| {
            model
                .approval_modes
                .iter()
                .any(|mode| mode.id.as_str() == selection.approval_mode.as_str())
        });
    let Some(model) = model else {
        return passive_view(state, view).await;
    };
    let conversation_id = view.conversation_id.clone();
    let mut value = serde_json::to_value(view).map_err(|_| ConversationError::Unavailable)?;
    let fields = value
        .as_object_mut()
        .ok_or(ConversationError::Unavailable)?;
    fields.insert(
        "serverNowMs".into(),
        json!(state.view_clock.unix_milliseconds()),
    );
    fields.insert(
        "approvalMode".into(),
        json!(selection.approval_mode.as_str()),
    );
    fields.insert("model".into(), json!(selection.model));
    fields.insert(
        "approvalModes".into(),
        serde_json::to_value(&model.approval_modes).map_err(|_| ConversationError::Unavailable)?,
    );
    if let Some(runtime) = fields.get_mut("runtime") {
        let runtime = runtime
            .as_object_mut()
            .ok_or(ConversationError::Unavailable)?;
        runtime.insert("agent".into(), json!(selection.agent.name()));
        runtime.insert("model".into(), json!(selection.model));
        runtime.insert("modelName".into(), json!(model.display_name));
        runtime.insert(
            "contextWindowTokens".into(),
            json!(model.max_context_window_tokens),
        );
        runtime.insert("reasoning".into(), Value::Bool(model.reasoning));
    }
    publish_service_facts(state, &conversation_id, fields).await?;
    serde_json::from_value(value).map_err(|_| ConversationError::Unavailable)
}

async fn publish_service_facts(
    state: &ProductRouteState,
    conversation_id: &str,
    fields: &mut serde_json::Map<String, Value>,
) -> Result<(), ConversationError> {
    if let Some(service) = state.conversation.service.as_ref() {
        let id =
            ConversationId::new(conversation_id).map_err(|_| ConversationError::InvalidInput)?;
        let snapshot = service.usage_limit_snapshot(&id).await?;
        fields.insert("usageLimitAutoContinue".into(), json!(snapshot.enabled));
        publish_retry(fields, service.failure_retry(&id));
        if let Some(open) = snapshot.open {
            if let Some(messages) = fields.get_mut("messages").and_then(Value::as_array_mut) {
                for message in messages {
                    let Some(object) = message.as_object_mut() else {
                        continue;
                    };
                    if object.get("executionId").and_then(Value::as_str)
                        != Some(open.causal_execution.as_str())
                    {
                        continue;
                    }
                    if let Some(limit) = object.get_mut("usageLimit").and_then(Value::as_object_mut)
                    {
                        limit.insert("autoResuming".into(), json!(true));
                    }
                }
            }
        }
    } else {
        publish_retry(fields, None);
    }
    Ok(())
}

/// Says a failure waits for a retry only while the retry loop will send it
/// (`failure_retry`), on the turn the history says is owed: the newest one,
/// since only the newest chain waits. Any other owed mark is the history's
/// eligibility alone, which promises nothing, so it is taken off.
fn publish_retry(fields: &mut serde_json::Map<String, Value>, retry: Option<FailureRetry>) {
    let Some(messages) = fields.get_mut("messages").and_then(Value::as_array_mut) else {
        return;
    };
    let mut waiting = retry;
    for message in messages.iter_mut().rev() {
        let Some(object) = message.as_object_mut() else {
            continue;
        };
        if object.get("retryOwed") != Some(&Value::Bool(true)) {
            continue;
        }
        match waiting.take() {
            Some(FailureRetry { at_ms: Some(at_ms) }) => {
                object.insert("retryAtMs".into(), json!(at_ms));
            }
            Some(FailureRetry { at_ms: None }) => {}
            None => {
                object.remove("retryOwed");
            }
        }
    }
}

async fn passive_view(
    state: &ProductRouteState,
    view: ApplicationConversationView,
) -> Result<WireConversationView, ConversationError> {
    let conversation_id = view.conversation_id.clone();
    let mut fields = passive_view_fields(state, view)?;
    publish_service_facts(state, &conversation_id, &mut fields).await?;
    serde_json::from_value(Value::Object(fields)).map_err(|_| ConversationError::Unavailable)
}

fn passive_view_fields(
    state: &ProductRouteState,
    view: ApplicationConversationView,
) -> Result<serde_json::Map<String, Value>, ConversationError> {
    let selection = view
        .selection
        .clone()
        .ok_or(ConversationError::Unavailable)?;
    let Value::Object(mut fields) =
        serde_json::to_value(view).map_err(|_| ConversationError::Unavailable)?
    else {
        return Err(ConversationError::Unavailable);
    };
    fields.insert(
        "serverNowMs".into(),
        json!(state.view_clock.unix_milliseconds()),
    );
    fields.insert(
        "approvalMode".into(),
        json!(selection.approval_mode.as_str()),
    );
    fields.insert("model".into(), json!(selection.model));
    fields.insert("approvalModes".into(), passive_approval_modes()?);
    // The catalog's context window and display name are not known here.
    fields.remove("runtime");
    Ok(fields)
}

/// Every persisted approval mode, so a saved selection stays a choice the
/// client accepts. The set is [`ConversationApprovalMode::ALL`].
fn passive_approval_modes() -> Result<Value, ConversationError> {
    let choices = ConversationApprovalMode::ALL
        .iter()
        .copied()
        .map(|mode| ApprovalModeChoice {
            id: match mode {
                ConversationApprovalMode::Ask => WireApprovalMode::Ask,
                ConversationApprovalMode::Auto => WireApprovalMode::Auto,
                ConversationApprovalMode::Full => WireApprovalMode::Full,
            },
            name: match mode {
                ConversationApprovalMode::Ask => "Ask",
                ConversationApprovalMode::Auto => "Auto",
                ConversationApprovalMode::Full => "Full",
            }
            .to_owned(),
            description: match mode {
                ConversationApprovalMode::Ask => "The provider asks before it acts.",
                ConversationApprovalMode::Auto => "The provider proceeds where it can.",
                ConversationApprovalMode::Full => "The provider proceeds without asking.",
            }
            .to_owned(),
        })
        .collect::<Vec<_>>();
    serde_json::to_value(choices).map_err(|_| ConversationError::Unavailable)
}

/// The agent a creation names, if it names one.
///
/// A name no adapter exists for is carried inward rather than refused here. It
/// is still refused — a misspelling is not the installation fact the service's
/// "not configured for that agent" states, so it keeps its own code — but only
/// at the point the name would be used, which is never for a conversation that
/// already exists. The wire says as much: `agent` is "Ignored when the
/// conversation already exists". Refusing it here made one stale remembered
/// name fail every send, close, reorder and permission answer in every
/// conversation on the machine, because the panel sends it on all of them.
pub(super) fn requested_agent(value: Option<&str>) -> Option<RequestedAgent> {
    value.map(|name| AgentId::parse(name).map_or(RequestedAgent::Unknown, RequestedAgent::Known))
}

/// The list cut, newest first, to what fits one response frame, and marked
/// incomplete when anything was cut: the caller walks `conversation.observe`
/// for the rest, as for any incomplete list. Five hundred rows are more than
/// one frame holds, and a response past the frame closes the socket, so an
/// uncut list of a few hundred conversations would take the caller's socket
/// with it (`a_list_longer_than_a_frame_is_cut_and_says_so`). A list
/// subscription's frame is cut the same way (`subscription::target::fitted`).
/// Compact JSON is the sum of its parts, so each row is measured once.
fn fitted_list(mut list: ConversationListResult, request_id: &str) -> ConversationListResult {
    let empty = ConversationListResult {
        conversations: Vec::new(),
        complete: false,
        shared_conversation_ids: list.shared_conversation_ids.clone(),
        server_now_ms: list.server_now_ms,
    };
    let keep = rows_within_frame(request_id, &empty, &list.conversations);
    if keep < list.conversations.len() {
        list.conversations.truncate(keep);
        list.complete = false;
    }
    list
}

fn rows_within_frame<T: serde::Serialize>(
    request_id: &str,
    empty: &T,
    rows: &[ConversationSummary],
) -> usize {
    let Ok(empty) = success(request_id, empty).to_wire_text() else {
        return rows.len();
    };
    let budget = MAX_PAYLOAD_BYTES as usize;
    let mut size = empty.len();
    let mut keep = 0;
    for (index, row) in rows.iter().enumerate() {
        let Ok(row) = serde_json::to_string(row) else {
            break;
        };
        // A comma before every row but the first.
        size += row.len() + usize::from(index > 0);
        if size > budget {
            break;
        }
        keep += 1;
    }
    keep
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObserveRoom {
    Send,
    Retry(usize),
    Unfinished,
}

fn observe_room(room: usize, rows: usize, fitting: usize) -> ObserveRoom {
    if fitting >= rows {
        ObserveRoom::Send
    } else if room <= 1 {
        ObserveRoom::Unfinished
    } else {
        ObserveRoom::Retry(fitting.clamp(1, room - 1))
    }
}

/// A list as the wire carries it, saying whether the bound left any out
/// (`a_cut_list_says_so_on_the_wire`).
fn list_result(listed: ConversationList, server_now_ms: u64) -> ConversationListResult {
    ConversationListResult {
        conversations: listed.conversations.into_iter().map(wire_summary).collect(),
        complete: listed.complete,
        shared_conversation_ids: None,
        server_now_ms,
    }
}

pub(super) fn wire_summary(
    entry: nessa_protocol::conversation::view::ConversationListEntry,
) -> ConversationSummary {
    ConversationSummary {
        conversation_id: entry.conversation_id,
        title: entry.title,
        preview: entry.preview,
        created_at_ms: entry.created_at_ms,
        updated_at_ms: entry.updated_at_ms,
        running: entry.running,
        running_since_ms: entry.running_since_ms,
        plan: entry.plan.map(wire_plan),
        archived: entry.archived,
        channel_id: entry.channel_id,
        ask: entry.ask.map(wire_ask),
        questions: wire_questions(entry.questions),
    }
}

/// The questions a row lists, on the wire only when there are some.
fn wire_questions(
    questions: Vec<nessa_protocol::conversation::view::ConversationQuestionEntry>,
) -> Option<Vec<nessa_protocol::product::generated::ConversationQuestionEntry>> {
    (!questions.is_empty()).then(|| {
        questions
            .into_iter()
            .map(
                |entry| nessa_protocol::product::generated::ConversationQuestionEntry {
                    question: entry.question,
                    message: entry.message,
                },
            )
            .collect()
    })
}

fn wire_plan(plan: nessa_protocol::conversation::view::ListedPlan) -> ConversationPlanProgress {
    ConversationPlanProgress {
        completed: plan.completed.into(),
        in_progress: plan.in_progress.into(),
        total: plan.total.into(),
    }
}

fn clone_observe_cursor(cursor: &ConversationObserveCursor) -> ConversationObserveCursor {
    ConversationObserveCursor {
        incarnation: cursor.incarnation.clone(),
        boundary: cursor.boundary.clone(),
        creation: cursor.creation.clone(),
        id: cursor.id.clone(),
        owner: cursor.owner.as_ref().map(|owner| WorkOwner {
            kind: owner.kind.clone(),
            id: owner.id.clone(),
        }),
    }
}

/// An agent's question to the owner as a list row carries it.
fn wire_ask(ask: nessa_protocol::conversation::view::OwnerAsk) -> OwnerAsk {
    OwnerAsk {
        ask_id: ask.ask_id,
        question: ask.question,
        choices: ask
            .choices
            .into_iter()
            .map(|choice| OwnerAskChoice {
                label: choice.label,
                consequence: choice.consequence,
                undo: choice.undo.map(|word| word.as_str().to_owned()),
                effort: choice.effort.map(|word| word.as_str().to_owned()),
                pros: (!choice.pros.is_empty()).then_some(choice.pros),
                cons: (!choice.cons.is_empty()).then_some(choice.cons),
                detail: choice.detail,
            })
            .collect(),
        recommended: u64::from(ask.recommended),
        reason: ask.reason,
        asked_at_ms: ask.asked_at_ms,
        shown_at_ms: ask.shown_at_ms,
        call_pause_ended_at_ms: ask.call_pause_ended_at_ms,
        access: ask.access.map(|access| OwnerAskAccess {
            mode: access.mode().as_str().to_owned(),
            grants: access.grants().map(str::to_owned).to_vec(),
        }),
        summary: ask.summary,
        auto_pick: ask.auto_pick.map(|word| word.as_str().to_owned()),
        background: ask.background,
        steps: (!ask.steps.is_empty()).then_some(ask.steps),
        assumptions: (!ask.assumptions.is_empty()).then(|| {
            ask.assumptions
                .into_iter()
                .map(|assumption| OwnerAskAssumption {
                    text: assumption.text,
                    basis: assumption.basis.as_str().to_owned(),
                    rule: assumption
                        .basis
                        .rule_ref()
                        .map(|(id, rev)| OwnerAskRuleRef {
                            id: id.to_owned(),
                            rev,
                        }),
                })
                .collect()
        }),
        asked_of: ask.asked_of,
        kind: (ask.kind == nessa_protocol::conversation::view::OwnerAskKind::Rule)
            .then(|| "rule".to_owned()),
        screening_deadline_ms: ask.screening_deadline_ms,
        stakes: ask.stakes,
        why_you: ask.why_you,
    }
}

fn wire_decision_outcome(
    outcome: nessa_protocol::conversation::view::OwnerDecisionOutcome,
) -> OwnerDecisionOutcome {
    use nessa_protocol::conversation::view::OwnerDecisionOutcome as Outcome;
    match outcome {
        Outcome::Decided {
            text,
            choice,
            at_ms,
            settled_by,
        } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Decided,
            text: Some(text),
            reason: None,
            choice: choice.map(u64::from),
            by: None,
            settled_by: Some(settled_by.as_str().to_owned()),
            at_ms,
        },
        Outcome::Returned {
            reason,
            at_ms,
            settled_by,
        } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Returned,
            text: None,
            reason: Some(reason),
            choice: None,
            by: None,
            settled_by: Some(settled_by.as_str().to_owned()),
            at_ms,
        },
        Outcome::Replaced { by, at_ms } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Replaced,
            text: None,
            reason: None,
            choice: None,
            by: Some(by),
            settled_by: None,
            at_ms,
        },
        Outcome::Withdrawn { at_ms } => OwnerDecisionOutcome {
            state: OwnerDecisionState::Withdrawn,
            text: None,
            reason: None,
            choice: None,
            by: None,
            settled_by: None,
            at_ms,
        },
    }
}

/// A decision as `conversation.decisions` lists it.
fn wire_decision(decision: nessa_protocol::conversation::view::OwnerDecision) -> OwnerDecision {
    OwnerDecision {
        ask: wire_ask(decision.ask),
        outcome: decision.outcome.map(wire_decision_outcome),
        auto_pick_paused: decision.auto_pick_paused.then_some(true),
        auto_pick_due_at_ms: decision.auto_pick_due_at_ms,
        can_show_anyway: decision.can_show_anyway.then_some(true),
    }
}

fn wire_decision_log_row(
    entry: crate::conversation::application::DecisionLogEntry,
) -> DecisionLogRow {
    let row = entry.row;
    let ask_id = row.ask.ask_id.clone();
    let helper_reason = row.helper_answer().map(|(_, reason)| reason.to_owned());
    DecisionLogRow {
        ask_id,
        project_id: row.project_id,
        conversation_id: Some(row.conversation_id.to_string()),
        ask: wire_ask(row.ask),
        outcome: row.outcome.map(wire_decision_outcome),
        against_recommendation: entry.against_recommendation,
        reason: row.reason,
        explained_at_ms: row.explained_at_ms,
        helper_reason,
        changes: row
            .changes
            .into_iter()
            .map(|change| DecisionChangeNote {
                text: change.text,
                at_ms: change.at_ms,
            })
            .collect(),
        asked_at_ms: row.asked_at_ms,
        shown_at_ms: row.shown_at_ms,
        decided_at_ms: row.settled_at_ms,
    }
}

fn wire_overview_totals(
    totals: crate::conversation::application::DecisionOverviewTotals,
) -> DecisionOverviewTotals {
    DecisionOverviewTotals {
        decided: totals.decided,
        by_you: totals.by_you,
        by_helper: totals.by_helper,
        against: totals.against,
        sent_back: totals.sent_back,
        guessed: totals.guessed,
        predicted: totals.predicted,
        rules: totals.rules,
    }
}

fn wire_decision_overview(
    overview: crate::conversation::application::DecisionOverview,
) -> DecisionOverviewResult {
    use crate::conversation::application::DecisionRecentActor as AppActor;
    DecisionOverviewResult {
        project_id: overview.project_id,
        days: overview
            .days
            .into_iter()
            .map(|day| DecisionDayBucket {
                day_ms: day.day_ms,
                by_you: day.by_you,
                by_helper: day.by_helper,
            })
            .collect(),
        totals: wire_overview_totals(overview.totals),
        projects: overview
            .projects
            .into_iter()
            .map(|project| DecisionProjectSummary {
                project_id: project.project_id,
                name: project.name,
                totals: wire_overview_totals(project.totals),
                vision: project.vision,
            })
            .collect(),
        recent: overview
            .recent
            .into_iter()
            .map(|item| DecisionRecentRow {
                ask_id: item.ask_id,
                question: item.question,
                answer: item.answer,
                by: match item.by {
                    AppActor::You => DecisionRecentActor::You,
                    AppActor::Helper => DecisionRecentActor::Helper,
                    AppActor::SentBack => DecisionRecentActor::SentBack,
                },
                against: item.against,
                taught: item.taught,
                conversation_id: item.conversation_id.map(|id| id.to_string()),
                can_show_anyway: item.can_show_anyway,
            })
            .collect(),
        proposals: overview
            .proposals
            .into_iter()
            .map(wire_project_rule_proposal)
            .collect(),
        guesses: overview
            .guesses
            .into_iter()
            .map(|guess| DecisionAgentGuess {
                text: guess.text,
                count: guess.count,
            })
            .collect(),
        next_question: overview.next_question.map(|question| DecisionRuleQuestion {
            conversation_id: question.conversation_id.to_string(),
            ask_id: question.ask_id,
            question: question.question,
        }),
        helper: wire_helper_settings(overview.helper),
        notes: overview
            .notes
            .into_iter()
            .map(|note| DecisionHelperNote {
                id: note.note_id,
                text: note.text,
                source: note.source,
                project_id: Some(note.project_id),
                rule_id: note.rule_id,
                rule_rev: note.rule_rev,
            })
            .collect(),
        truncated: overview.truncated,
        notes_truncated: overview.notes_truncated,
    }
}

fn wire_rule_source(source: StoredRuleSource) -> ProjectRuleSource {
    ProjectRuleSource {
        kind: source.kind,
        label: source.label,
        ask_id: source.ask_id,
        assumption: source.assumption.map(u64::from),
        vision_url: source.vision_url,
        content_hash: source.content_hash,
    }
}

fn parse_rule_source(source: ProjectRuleSource) -> Result<StoredRuleSource, ConversationError> {
    let assumption = source
        .assumption
        .map(|value| u8::try_from(value).map_err(|_| ConversationError::InvalidInput))
        .transpose()?;
    Ok(StoredRuleSource {
        kind: source.kind,
        label: source.label,
        ask_id: source.ask_id,
        assumption,
        vision_url: source.vision_url,
        content_hash: source.content_hash,
    })
}

fn wire_project_rule(rule: StoredProjectRule) -> ProjectRuleRecord {
    let history = (!rule.history.is_empty()).then(|| {
        rule.history
            .into_iter()
            .map(|entry| ProjectRuleHistoryEntry {
                rev: entry.rev,
                action: entry.action,
                actor: entry.actor_id,
                at_ms: entry.at_ms,
                text: entry.text,
            })
            .collect()
    });
    ProjectRuleRecord {
        id: rule.id,
        project_id: rule.project_id,
        text: rule.text,
        state: rule.state.as_str().to_owned(),
        rev: rule.rev,
        source: wire_rule_source(rule.source),
        updated_at_ms: rule.updated_at_ms,
        history,
    }
}

fn wire_project_rule_proposal(view: ProjectRuleProposalView) -> ProjectRuleProposal {
    ProjectRuleProposal {
        id: view.proposal.id,
        project_id: view.proposal.project_id,
        text: view.proposal.proposed_text,
        proposer: view.proposal.proposer,
        source: wire_rule_source(view.proposal.source),
        rule_id: view.proposal.rule_id,
        base_rev: view.proposal.base_rev,
        stale: view.stale,
        created_at_ms: view.proposal.created_at_ms,
    }
}

fn wire_helper_flags(
    flags: crate::conversation::application::HelperSettingsFlags,
) -> DecisionHelperFlags {
    DecisionHelperFlags {
        screen: flags.screen,
        send_back: flags.send_back,
        easy_choices: flags.easy_choices.name().to_owned(),
        easy_after_seconds: u64::from(flags.easy_after_seconds),
        ask_why: flags.ask_why,
        rule_questions: flags.rule_questions,
        agent: flags.agent,
        model: flags.model,
    }
}

fn wire_helper_settings(helper: StoredHelperSettings) -> DecisionHelperSettingsState {
    DecisionHelperSettingsState {
        defaults: wire_helper_flags(helper.defaults),
        own: helper.own.map(wire_helper_flags),
        rev: helper.rev,
    }
}

fn parse_helper_change(
    change: nessa_protocol::product::generated::DecisionHelperChange,
) -> Result<HelperSettingsChange, ConversationError> {
    let nessa_protocol::product::generated::DecisionHelperChange {
        kind,
        key,
        value,
        easy_choices,
        easy_after_seconds,
        agent,
        model,
    } = change;
    match (
        kind.as_str(),
        (key.as_deref(), value),
        (easy_choices.as_deref(), easy_after_seconds),
        (agent, model),
    ) {
        ("set", (Some(key), Some(value)), (None, None), (None, None)) => {
            let key = match key {
                "screen" => HelperSettingsKey::Screen,
                "sendBack" => HelperSettingsKey::SendBack,
                "askWhy" => HelperSettingsKey::AskWhy,
                "ruleQuestions" => HelperSettingsKey::RuleQuestions,
                _ => return Err(ConversationError::InvalidInput),
            };
            Ok(HelperSettingsChange::Set { key, value })
        }
        ("setEasyChoices", (None, None), (Some(level), Some(after_seconds)), (None, None)) => {
            Ok(HelperSettingsChange::SetEasyChoices {
                level: EasyChoices::named(level).ok_or(ConversationError::InvalidInput)?,
                after_seconds: u32::try_from(after_seconds)
                    .map_err(|_| ConversationError::InvalidInput)?,
            })
        }
        ("inherit", (None, None), (None, None), (None, None)) => Ok(HelperSettingsChange::Inherit),
        ("own", (None, None), (None, None), (None, None)) => Ok(HelperSettingsChange::Own),
        ("setModel", (None, None), (None, None), (Some(agent), Some(model))) => {
            Ok(HelperSettingsChange::SetModel { agent, model })
        }
        ("clearModel", (None, None), (None, None), (None, None)) => {
            Ok(HelperSettingsChange::ClearModel)
        }
        _ => Err(ConversationError::InvalidInput),
    }
}

fn fitted_decision_log(
    request_id: &str,
    page: crate::conversation::application::DecisionLogPageResult,
) -> Result<DecisionLogResult, &'static str> {
    let limit = MAX_PAYLOAD_BYTES as usize;
    if page.rows.is_empty() {
        let result = DecisionLogResult {
            rows: Vec::new(),
            cursor: page.next_cursor,
        };
        let wire_len = success(request_id, &result)
            .to_wire_text()
            .map_err(|_| "internal_error")?
            .len();
        if wire_len > limit {
            return Err("response_too_large");
        }
        return Ok(result);
    }

    let empty = DecisionLogResult {
        rows: Vec::new(),
        cursor: None,
    };
    let mut size = success(request_id, &empty)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    let total = page.rows.len();
    let mut rows = Vec::with_capacity(total);
    let mut last_rowid = None;
    let next_cursor_bytes = match page.next_cursor.as_deref() {
        Some(next) => {
            r#","cursor":"#.len()
                + serde_json::to_string(next)
                    .map_err(|_| "internal_error")?
                    .len()
        }
        None => 0,
    };

    for (index, entry) in page.rows.into_iter().enumerate() {
        let rowid = entry.row.rowid;
        let wire_row = wire_decision_log_row(entry);
        let row_bytes = serde_json::to_string(&wire_row)
            .map_err(|_| "internal_error")?
            .len();
        let next_size = size
            .saturating_add(usize::from(!rows.is_empty()))
            .saturating_add(row_bytes);
        let cursor_bytes = if index + 1 < total {
            let row_cursor = rowid.to_string();
            r#","cursor":"#.len()
                + serde_json::to_string(&row_cursor)
                    .map_err(|_| "internal_error")?
                    .len()
        } else {
            next_cursor_bytes
        };
        if next_size.saturating_add(cursor_bytes) > limit {
            break;
        }
        size = next_size;
        rows.push(wire_row);
        last_rowid = Some(rowid);
    }

    if rows.is_empty() {
        return Err("response_too_large");
    }
    let cursor = if rows.len() < total {
        last_rowid.map(|rowid| rowid.to_string())
    } else {
        page.next_cursor
    };
    Ok(DecisionLogResult { rows, cursor })
}

fn fitted_decision_overview(
    request_id: &str,
    mut result: DecisionOverviewResult,
) -> Result<DecisionOverviewResult, &'static str> {
    let limit = MAX_PAYLOAD_BYTES as usize;
    let projects = std::mem::take(&mut result.projects);
    let recent = std::mem::take(&mut result.recent);
    let proposals = std::mem::take(&mut result.proposals);
    let guesses = std::mem::take(&mut result.guesses);
    let notes = std::mem::take(&mut result.notes);
    let mut size = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if size > limit {
        return Err("response_too_large");
    }

    let selected_pos = result.project_id.as_deref().and_then(|target| {
        projects
            .iter()
            .position(|project| project.project_id == target)
    });
    let mut selected_entry = None;
    let mut remaining_projects = Vec::with_capacity(projects.len());
    for (index, project) in projects.into_iter().enumerate() {
        if Some(index) == selected_pos {
            selected_entry = Some((index, project));
        } else {
            remaining_projects.push((index, project));
        }
    }

    let mut kept_selected = None;
    let mut kept_projects_count = 0usize;
    if let Some((index, project)) = selected_entry {
        let row_bytes = serde_json::to_string(&project)
            .map_err(|_| "internal_error")?
            .len();
        if size.saturating_add(row_bytes) <= limit {
            size = size.saturating_add(row_bytes);
            kept_selected = Some((index, project));
            kept_projects_count = 1;
        } else {
            result.truncated = true;
        }
    }

    let mut before_selected = Vec::new();
    let mut after_selected = Vec::new();
    let mut projects_iter = remaining_projects.into_iter();
    let mut recent_iter = recent.into_iter();
    let mut proposals_iter = proposals.into_iter();
    let mut guesses_iter = guesses.into_iter();
    let mut notes_iter = notes.into_iter();
    let mut projects_done = false;
    let mut recent_done = false;
    let mut proposals_done = false;
    let mut guesses_done = false;
    let mut notes_done = false;

    while !projects_done || !recent_done || !proposals_done || !guesses_done || !notes_done {
        if !projects_done {
            match projects_iter.next() {
                Some((index, project)) => {
                    let row_bytes = serde_json::to_string(&project)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(kept_projects_count > 0));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        kept_projects_count += 1;
                        if selected_pos.is_some_and(|pos| index < pos) {
                            before_selected.push(project);
                        } else {
                            after_selected.push(project);
                        }
                    } else {
                        result.truncated = true;
                        projects_done = true;
                    }
                }
                None => projects_done = true,
            }
        }
        if !recent_done {
            match recent_iter.next() {
                Some(item) => {
                    let row_bytes = serde_json::to_string(&item)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(!result.recent.is_empty()));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        result.recent.push(item);
                    } else {
                        result.truncated = true;
                        recent_done = true;
                    }
                }
                None => recent_done = true,
            }
        }
        if !proposals_done {
            match proposals_iter.next() {
                Some(item) => {
                    let row_bytes = serde_json::to_string(&item)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(!result.proposals.is_empty()));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        result.proposals.push(item);
                    } else {
                        result.truncated = true;
                        proposals_done = true;
                    }
                }
                None => proposals_done = true,
            }
        }
        if !guesses_done {
            match guesses_iter.next() {
                Some(item) => {
                    let row_bytes = serde_json::to_string(&item)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(!result.guesses.is_empty()));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        result.guesses.push(item);
                    } else {
                        result.truncated = true;
                        guesses_done = true;
                    }
                }
                None => guesses_done = true,
            }
        }
        if !notes_done {
            match notes_iter.next() {
                Some(item) => {
                    let row_bytes = serde_json::to_string(&item)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(!result.notes.is_empty()));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        result.notes.push(item);
                    } else {
                        result.notes_truncated = true;
                        notes_done = true;
                    }
                }
                None => notes_done = true,
            }
        }
    }

    result.projects.reserve(kept_projects_count);
    result.projects.extend(before_selected);
    if let Some((_, project)) = kept_selected {
        result.projects.push(project);
    }
    result.projects.extend(after_selected);
    Ok(result)
}

fn wire_helper_return(
    row: nessa_conversation::application::StoredDecisionLogRow,
) -> Option<DecisionHelperReturn> {
    let Some(nessa_protocol::conversation::view::OwnerDecisionOutcome::Returned {
        reason,
        at_ms,
        ..
    }) = row.outcome
    else {
        return None;
    };
    Some(DecisionHelperReturn {
        conversation_id: row.conversation_id.to_string(),
        ask_id: row.ask.ask_id,
        question: row.ask.question,
        why: reason,
        at_ms,
    })
}

fn wire_helper_answered(
    row: nessa_conversation::application::StoredDecisionLogRow,
) -> Option<DecisionHelperAnswered> {
    let (choice, reason) = row.helper_answer()?;
    Some(DecisionHelperAnswered {
        choice: choice.to_owned(),
        reason: reason.to_owned(),
        conversation_id: row.conversation_id.to_string(),
        at_ms: row.settled_at_ms?,
        ask_id: row.ask.ask_id,
        question: row.ask.question,
    })
}

enum QueueRow {
    Answered(DecisionHelperAnswered),
    Returned(DecisionHelperReturn),
}

fn fitted_helper_queue(
    request_id: &str,
    mut result: DecisionHelperQueueResult,
) -> Result<DecisionHelperQueueResult, &'static str> {
    let limit = MAX_PAYLOAD_BYTES as usize;
    let returned = std::mem::take(&mut result.returned);
    let answered = std::mem::take(&mut result.answered);
    let mut size = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if size > limit {
        return Err("response_too_large");
    }
    let mut returned = returned.into_iter().peekable();
    let mut answered = answered.into_iter().peekable();
    loop {
        let answered_is_newer = match (returned.peek(), answered.peek()) {
            (None, None) => break,
            (back, Some(done)) => back.is_none_or(|back| done.at_ms >= back.at_ms),
            (Some(_), None) => false,
        };
        let next = if answered_is_newer {
            answered.next().map(QueueRow::Answered)
        } else {
            returned.next().map(QueueRow::Returned)
        };
        let Some(next) = next else { break };
        let bytes = match &next {
            QueueRow::Answered(row) => serde_json::to_string(row),
            QueueRow::Returned(row) => serde_json::to_string(row),
        }
        .map_err(|_| "internal_error")?
        .len()
        .saturating_add(1);
        if size.saturating_add(bytes) > limit {
            result.truncated = true;
            break;
        }
        size = size.saturating_add(bytes);
        match next {
            QueueRow::Answered(row) => result.answered.push(row),
            QueueRow::Returned(row) => result.returned.push(row),
        }
    }
    let final_len = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if final_len > limit {
        return Err("response_too_large");
    }
    Ok(result)
}

fn fitted_project_rules(
    request_id: &str,
    mut result: ProjectRulesResult,
) -> Result<ProjectRulesResult, &'static str> {
    let limit = MAX_PAYLOAD_BYTES as usize;
    let rules = std::mem::take(&mut result.rules);
    let proposals = std::mem::take(&mut result.proposals);
    result.truncated = false;
    let mut size = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if size > limit {
        return Err("response_too_large");
    }

    let mut pending_histories: Vec<Vec<ProjectRuleHistoryEntry>> = Vec::with_capacity(rules.len());
    let mut rules_iter = rules.into_iter();
    let mut proposals_iter = proposals.into_iter();
    let mut rules_done = false;
    let mut proposals_done = false;

    while !rules_done || !proposals_done {
        if !rules_done {
            match rules_iter.next() {
                Some(mut rule) => {
                    let history = rule.history.take().unwrap_or_default();
                    let row_bytes = serde_json::to_string(&rule)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(!result.rules.is_empty()));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        result.rules.push(rule);
                        pending_histories.push(history);
                    } else {
                        result.truncated = true;
                        rules_done = true;
                    }
                }
                None => rules_done = true,
            }
        }
        if !proposals_done {
            match proposals_iter.next() {
                Some(proposal) => {
                    let row_bytes = serde_json::to_string(&proposal)
                        .map_err(|_| "internal_error")?
                        .len()
                        .saturating_add(usize::from(!result.proposals.is_empty()));
                    if size.saturating_add(row_bytes) <= limit {
                        size = size.saturating_add(row_bytes);
                        result.proposals.push(proposal);
                    } else {
                        result.truncated = true;
                        proposals_done = true;
                    }
                }
                None => proposals_done = true,
            }
        }
    }

    if fit_rule_histories(&mut result.rules, &mut pending_histories, &mut size, limit)? {
        result.truncated = true;
    }

    let wire_len = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if wire_len > limit {
        return Err("response_too_large");
    }
    Ok(result)
}

fn fit_rule_histories(
    rules: &mut [ProjectRuleRecord],
    pending_histories: &mut [Vec<ProjectRuleHistoryEntry>],
    size: &mut usize,
    limit: usize,
) -> Result<bool, &'static str> {
    let history_wrapper_bytes = r#","history":[]"#.len();
    let mut truncated = false;
    let mut active_indices: Vec<usize> = pending_histories
        .iter()
        .enumerate()
        .filter_map(|(index, entries)| (!entries.is_empty()).then_some(index))
        .collect();
    while !active_indices.is_empty() {
        let mut next_active = Vec::with_capacity(active_indices.len());
        for index in active_indices {
            let Some(entry) = pending_histories[index].pop() else {
                continue;
            };
            let entry_bytes = serde_json::to_string(&entry)
                .map_err(|_| "internal_error")?
                .len();
            let first_entry = rules[index].history.is_none();
            let added_bytes = if first_entry {
                history_wrapper_bytes.saturating_add(entry_bytes)
            } else {
                entry_bytes.saturating_add(1)
            };
            if size.saturating_add(added_bytes) <= limit {
                *size = size.saturating_add(added_bytes);
                rules[index]
                    .history
                    .get_or_insert_with(Vec::new)
                    .push(entry);
                if !pending_histories[index].is_empty() {
                    next_active.push(index);
                }
            } else {
                truncated = true;
            }
        }
        active_indices = next_active;
    }

    for rule in rules {
        if let Some(history) = rule.history.as_mut() {
            history.reverse();
        }
    }

    Ok(truncated)
}

fn fitted_rule_change(
    request_id: &str,
    mut result: RuleChangeResult,
) -> Result<RuleChangeResult, &'static str> {
    let limit = MAX_PAYLOAD_BYTES as usize;
    result.truncated = false;
    let raw_len = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if raw_len <= limit {
        return Ok(result);
    }

    let Some(rule) = result.rule.as_mut() else {
        return Err("response_too_large");
    };
    let mut history = rule.history.take().unwrap_or_default();
    if history.is_empty() {
        return Err("response_too_large");
    }
    result.truncated = true;
    let mut size = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if size > limit {
        return Err("response_too_large");
    }

    let mut truncated = true;
    let pending_history = history.split_off(1);
    if !pending_history.is_empty() {
        let mut pending = [pending_history];
        if let Some(rule) = result.rule.as_mut() {
            truncated |=
                fit_rule_histories(std::slice::from_mut(rule), &mut pending, &mut size, limit)?;
        }
    }
    result.truncated = truncated;

    let wire_len = success(request_id, &result)
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    if wire_len > limit {
        return Err("response_too_large");
    }
    Ok(result)
}

fn observation_cursor(
    cursor: ConversationObserveCursor,
) -> Result<ConversationObservationCursor, ConversationError> {
    Ok(ConversationObservationCursor {
        incarnation: cursor.incarnation,
        boundary: decimal_u64(&cursor.boundary).map_err(|_| ConversationError::InvalidInput)?,
        creation: decimal_u64(&cursor.creation).map_err(|_| ConversationError::InvalidInput)?,
        id: conversation_id(&cursor.id)?.to_string(),
        owner: match cursor.owner {
            None => None,
            Some(owner) => Some(match owner.kind.as_str() {
                "person" => OwnerRef::Person(
                    PrincipalId::new(owner.id).map_err(|_| ConversationError::InvalidInput)?,
                ),
                "group" => OwnerRef::Group(
                    GroupId::new(owner.id).map_err(|_| ConversationError::InvalidInput)?,
                ),
                _ => return Err(ConversationError::InvalidInput),
            }),
        },
    })
}

fn observe_result(observed: ConversationObservation) -> ConversationObserveResult {
    ConversationObserveResult {
        conversations: observed
            .conversations
            .into_iter()
            .map(|entry| ConversationSummary {
                conversation_id: entry.conversation_id,
                title: entry.title,
                preview: entry.preview,
                created_at_ms: entry.created_at_ms,
                updated_at_ms: entry.updated_at_ms,
                running: entry.running,
                running_since_ms: entry.running_since_ms,
                plan: entry.plan.map(wire_plan),
                archived: entry.archived,
                channel_id: entry.channel_id,
                ask: entry.ask.map(wire_ask),
                questions: wire_questions(entry.questions),
            })
            .collect(),
        complete: observed.complete,
        cursor: observed.cursor.map(|cursor| ConversationObserveCursor {
            incarnation: cursor.incarnation,
            boundary: cursor.boundary.to_string(),
            creation: cursor.creation.to_string(),
            id: cursor.id,
            owner: cursor.owner.map(|owner| WorkOwner {
                kind: owner.kind().to_owned(),
                id: owner.id().to_owned(),
            }),
        }),
    }
}

/// A `conversation.read` on the process tracing subscriber.
///
/// The ask is a debug event on a `conversation.read` span. A watched
/// conversation is read every poll, so the ask stays out of the default
/// gateway log; the span is info, and a refusal is a warning on it, so that
/// log keeps the conversation, the wire code, and a hint the code collapses
/// — busy, a socket — and never the error's text.
fn trace_conversation_read(id: &ConversationId, error: Option<&ConversationError>) {
    let span = tracing::info_span!(
        "conversation.read",
        conversation_id = %id,
        method = "conversation.read",
        subject = "conversation",
    );
    let _entered = span.enter();
    tracing::debug!("conversation read asked");
    let Some(error) = error else {
        return;
    };
    tracing::warn!(
        conversation_id = %id,
        method = "conversation.read",
        subject = "conversation",
        code = error_code(error).as_str(),
        hint = read_refusal_hint(error),
        "conversation read refused",
    );
}

/// A `conversation.list` — the desktop's index — on the same subscriber.
pub(super) fn trace_conversation_index(error: Option<&ConversationError>) {
    let span = tracing::info_span!(
        "conversation.list",
        method = "conversation.list",
        subject = "index",
    );
    let _entered = span.enter();
    tracing::debug!("conversation index asked");
    let Some(error) = error else {
        return;
    };
    tracing::warn!(
        method = "conversation.list",
        subject = "index",
        code = error_code(error).as_str(),
        hint = read_refusal_hint(error),
        "conversation index refused",
    );
}

/// A `conversation.observe` page — the rest of the desktop's index — on the
/// same subscriber. The list span stays the bounded newest-first read.
fn trace_conversation_observe(error: Option<&ConversationError>) {
    let span = tracing::info_span!(
        "conversation.observe",
        method = "conversation.observe",
        subject = "index",
    );
    let _entered = span.enter();
    tracing::debug!("conversation index page asked");
    let Some(error) = error else {
        return;
    };
    tracing::warn!(
        method = "conversation.observe",
        subject = "index",
        code = error_code(error).as_str(),
        hint = read_refusal_hint(error),
        "conversation index page refused",
    );
}

/// A static hint already on the error, where the wire code collapses several
/// causes into one. Absent when the code itself is the whole story. Never a
/// `Display` string: those carry transport text.
fn read_refusal_hint(error: &ConversationError) -> Option<&'static str> {
    match error {
        ConversationError::Unavailable => Some("unavailable"),
        ConversationError::TurnRunning => Some("turn-running"),
        ConversationError::Capacity => Some("capacity"),
        ConversationError::Agent(error) => agent_read_hint(error),
        _ => None,
    }
}

fn agent_read_hint(error: &AgentError) -> Option<&'static str> {
    match error {
        AgentError::Busy => Some("busy"),
        AgentError::Transport(_) => Some("socket"),
        AgentError::Closed => Some("closed"),
        AgentError::Deadline | AgentError::StartupDeadline(_) => Some("deadline"),
        AgentError::Backpressure => Some("backpressure"),
        AgentError::AttachmentUnavailable(_) => Some("attachment"),
        _ => None,
    }
}

#[cfg(test)]
mod permission_caller {
    use super::{permission_caller_for_option, RulePrincipal};
    use nessa_sdk::application::agent_execution::permissions::{PermissionCaller, REMEMBER_ALLOW};

    #[test]
    fn an_ordinary_answer_does_not_need_the_membership_read() {
        assert_eq!(
            permission_caller_for_option("allow", Err("temporarily_unavailable")),
            Ok(PermissionCaller::Grant)
        );
    }

    #[test]
    fn a_remember_answer_still_needs_the_membership_read() {
        assert_eq!(
            permission_caller_for_option(REMEMBER_ALLOW, Err("temporarily_unavailable")),
            Err("temporarily_unavailable")
        );
        assert_eq!(
            permission_caller_for_option(REMEMBER_ALLOW, Ok(RulePrincipal::Owner)),
            Ok(PermissionCaller::Owner)
        );
        assert_eq!(
            permission_caller_for_option(REMEMBER_ALLOW, Ok(RulePrincipal::Grant)),
            Ok(PermissionCaller::Grant)
        );
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/read_trace.rs"]
mod read_trace;
#[cfg(test)]
#[path = "../../tests/conversation/wire_errors.rs"]
mod tests;
#[cfg(test)]
#[path = "../../tests/conversation/wire_list.rs"]
mod wire_list;
#[cfg(test)]
#[path = "../../tests/conversation/wire_model_changes.rs"]
mod wire_model_changes;
#[cfg(test)]
#[path = "../../tests/conversation/wire_observe_room.rs"]
mod wire_observe_room;
#[cfg(test)]
mod sent_from {
    use super::submitted_message;
    use nessa_protocol::product::generated::ConversationSendParams;

    fn params(spoken: Option<bool>) -> ConversationSendParams {
        serde_json::from_value(serde_json::json!({
            "conversationId": "00000000-0000-4000-8000-000000000001",
            "requestId": "r",
            "executionId": "e",
            "text": "hello",
            "attachments": [],
            "files": [],
            "spoken": spoken,
        }))
        .unwrap()
    }

    #[test]
    fn a_send_naming_an_artifact_keeps_it_on_the_submitted_message() {
        assert_eq!(
            submitted_message(&params(None), None).unwrap().artifact,
            None
        );
        let mut asked = params(None);
        asked.artifact = Some(
            serde_json::from_value(serde_json::json!({
                "artifactId": "0123456789abcdef0123456789abcdef",
                "version": 2,
                "quote": "One.",
            }))
            .unwrap(),
        );
        assert_eq!(
            submitted_message(&asked, None).unwrap().artifact,
            Some(nessa_conversation::application::SubmittedArtifact {
                artifact: "0123456789abcdef0123456789abcdef".into(),
                version: 2,
                quote: Some("One.".into()),
                comment: None,
            })
        );
    }

    /// A send keeps the client its connection named and whether it was
    /// spoken; a send with no connection's client keeps neither.
    #[test]
    fn a_send_keeps_its_client_and_whether_it_was_spoken() {
        let spoken = submitted_message(&params(Some(true)), Some("nessa-browser"))
            .unwrap()
            .sent_from
            .unwrap();
        assert_eq!(spoken.client, "nessa-browser");
        assert!(spoken.spoken);
        let typed = submitted_message(&params(None), Some("nessa-cli"))
            .unwrap()
            .sent_from
            .unwrap();
        assert_eq!(typed.client, "nessa-cli");
        assert!(!typed.spoken);
        assert!(submitted_message(&params(Some(true)), None)
            .unwrap()
            .sent_from
            .is_none());
    }
}

#[cfg(test)]
mod note_names {
    use super::{artifact_people, name_artifacts, name_notes};
    use nessa_auth::domain::{PersonName, PrincipalId};
    use nessa_protocol::product::generated::{
        ConversationArtifact, ConversationMessageDelivery, ConversationMessageState,
        ConversationNote, ConversationNoteAuthor, ConversationNoteAuthorKind,
    };
    use std::collections::BTreeMap;

    fn note(person: Option<&str>, stale: Option<&str>) -> ConversationNote {
        ConversationNote {
            message_id: "n".into(),
            text: "t".into(),
            accepted_at_ms: 1,
            delivery: ConversationMessageDelivery::RecordOnly,
            delivery_state: ConversationMessageState::Recorded,
            execution_id: None,
            retired_reason: None,
            after_execution_id: None,
            author: ConversationNoteAuthor {
                kind: ConversationNoteAuthorKind::Grant,
                surface: "desktop".into(),
                person: person.map(Into::into),
                person_name: stale.map(Into::into),
                you: stale.map(|_| true),
                agent: None,
            },
        }
    }

    #[test]
    fn each_comment_carries_the_name_the_registry_holds_and_no_other() {
        let names = BTreeMap::from([(
            PrincipalId::new("kai").unwrap(),
            PersonName::new("Kai Moreno").unwrap(),
        )]);
        let mut notes = vec![
            note(Some("kai"), None),
            note(Some("gone"), Some("an old name")),
            note(None, Some("not a person")),
        ];
        name_notes(&mut notes, &names, &PrincipalId::new("gone").unwrap());
        let shown: Vec<_> = notes
            .iter()
            .map(|note| (note.author.person_name.as_deref(), note.author.you))
            .collect();
        assert_eq!(
            shown,
            vec![(Some("Kai Moreno"), None), (None, Some(true)), (None, None)]
        );
    }

    #[test]
    fn spec_plugin_010_an_app_saved_version_names_its_person_from_the_registry() {
        let names = BTreeMap::from([(
            PrincipalId::new("kai").unwrap(),
            PersonName::new("Kai Moreno").unwrap(),
        )]);
        let artifact = |kind: &str, source: serde_json::Value, person: &str| {
            serde_json::from_value::<ConversationArtifact>(serde_json::json!({
                "artifactId": "0f".repeat(16),
                "version": 1,
                "source": source,
                "actor": {"kind": kind, "person": person, "surface": "app"},
                "recordedAt": 1,
                "name": "Cells.md",
                "digest": format!("sha256:{}", "0f".repeat(32)),
                "mimeType": "text/markdown",
                "size": 8
            }))
            .unwrap()
        };
        let mut artifacts = vec![
            artifact(
                "person",
                serde_json::json!({"kind": "app", "app": "notes"}),
                "kai",
            ),
            artifact("person", serde_json::json!({"kind": "person"}), "gone"),
            artifact(
                "agent",
                serde_json::json!({"kind": "lease", "lease": "l"}),
                "kai",
            ),
        ];
        assert_eq!(
            artifact_people(&artifacts).collect::<Vec<_>>(),
            ["kai", "gone"]
        );
        name_artifacts(&mut artifacts, &names);
        let shown: Vec<_> = artifacts
            .iter()
            .map(|artifact| artifact.actor.person_name.as_deref())
            .collect();
        assert_eq!(shown, vec![Some("Kai Moreno"), None, None]);
    }
}

#[cfg(test)]
mod decision_frame_fit {
    use super::{
        fitted_decision_log, fitted_decision_overview, fitted_project_rules, fitted_rule_change,
        success,
    };
    use crate::conversation::application::{
        DecisionLogEntry, DecisionLogPageResult, StoredDecisionLogRow,
    };
    use nessa_protocol::conversation::domain::ConversationId;
    use nessa_protocol::conversation::view::{
        AskUndo, DecisionActor, OwnerAsk as AppOwnerAsk, OwnerAskChoice as AppOwnerAskChoice,
        OwnerDecisionOutcome as AppOwnerDecisionOutcome,
    };
    use nessa_protocol::product::generated::{
        product_event, DecisionDayBucket, DecisionOverviewResult, DecisionOverviewTotals,
        DecisionProjectSummary, DecisionRecentActor, DecisionRecentRow, ProjectRuleHistoryEntry,
        ProjectRuleProposal, ProjectRuleRecord, ProjectRuleSource, ProjectRulesResult,
        RuleChangeResult, RuleChanged,
    };
    use nessa_protocol::protocol::{EventFrame, OutgoingMessage, MAX_PAYLOAD_BYTES};

    fn wide_log_entry(rowid: i64, background_len: usize) -> DecisionLogEntry {
        let ask_id = format!("{rowid:032x}");
        DecisionLogEntry {
            row: StoredDecisionLogRow {
                rowid,
                conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001")
                    .unwrap(),
                organization_id: "org".into(),
                project_id: "payments".into(),
                asked_of: Some("owner".into()),
                ask: AppOwnerAsk {
                    ask_id,
                    question: "Which rollout strategy should we use?".into(),
                    summary: Some("Rollout summary".into()),
                    background: Some("b".repeat(background_len)),
                    steps: Vec::new(),
                    assumptions: Vec::new(),
                    choices: vec![
                        AppOwnerAskChoice {
                            label: "Canary".into(),
                            consequence: "Slower".into(),
                            undo: Some(AskUndo::Easy),
                            effort: None,
                            pros: Vec::new(),
                            cons: Vec::new(),
                            detail: None,
                        },
                        AppOwnerAskChoice {
                            label: "Full".into(),
                            consequence: "Faster".into(),
                            undo: Some(AskUndo::Costly),
                            effort: None,
                            pros: Vec::new(),
                            cons: Vec::new(),
                            detail: None,
                        },
                    ],
                    recommended: 0,
                    reason: "Safer default".into(),
                    auto_pick: None,
                    access: None,
                    asked_of: Some("owner".into()),
                    asked_at_ms: 1_000,
                    shown_at_ms: Some(1_000),
                    call_pause_ended_at_ms: None,
                    kind: nessa_protocol::conversation::view::OwnerAskKind::Decision,
                    screening_deadline_ms: None,
                    stakes: None,
                    why_you: None,
                },
                outcome: Some(AppOwnerDecisionOutcome::Decided {
                    text: "Canary".into(),
                    choice: Some(0),
                    at_ms: 2_000,
                    settled_by: DecisionActor::Pill,
                }),
                settled_by_principal: Some("owner".into()),
                settled_at_ms: Some(2_000),
                reason: Some("Keep rollout small".into()),
                explained_at_ms: Some(2_500),
                changes: Vec::new(),
                asked_at_ms: 1_000,
                shown_at_ms: Some(1_000),
                prediction_choice: None,
                surface_cause: None,
                reopened_ask_id: None,
            },
            against_recommendation: false,
        }
    }

    #[test]
    fn decision_log_fits_wide_rows_within_frame_and_emits_last_kept_rowid_cursor() {
        let rows: Vec<DecisionLogEntry> = (0..50_i64)
            .map(|offset| wide_log_entry(1000 - offset, 2_000))
            .collect();
        let page = DecisionLogPageResult {
            rows,
            next_cursor: Some("950".into()),
        };

        let fitted = fitted_decision_log("req-decision-log", page)
            .expect("decision.log should fit a non-empty prefix");
        assert!(!fitted.rows.is_empty());
        assert!(fitted.rows.len() < 50);
        let expected_last_rowid = 1000 - (fitted.rows.len() as i64) + 1;
        assert_eq!(
            fitted.cursor.as_deref(),
            Some(expected_last_rowid.to_string().as_str())
        );
        let wire = success("req-decision-log", &fitted).to_wire_text().unwrap();
        assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
    }

    #[test]
    fn decision_log_refuses_indivisible_oversized_single_row() {
        let page = DecisionLogPageResult {
            rows: vec![wide_log_entry(42, MAX_PAYLOAD_BYTES as usize)],
            next_cursor: None,
        };
        assert_eq!(
            fitted_decision_log("req-oversized", page).err(),
            Some("response_too_large")
        );
    }

    #[test]
    fn decision_log_exact_max_payload_bytes_and_final_row_without_cursor_boundaries() {
        let base_single = fitted_decision_log(
            "req-exact",
            DecisionLogPageResult {
                rows: vec![wide_log_entry(42, 0)],
                next_cursor: None,
            },
        )
        .expect("empty-background row should fit");
        let base_single_len = success("req-exact", &base_single)
            .to_wire_text()
            .unwrap()
            .len();
        let exact_bg_len = (MAX_PAYLOAD_BYTES as usize) - base_single_len;

        let exact_fit = fitted_decision_log(
            "req-exact",
            DecisionLogPageResult {
                rows: vec![wide_log_entry(42, exact_bg_len)],
                next_cursor: None,
            },
        )
        .expect("single row at exact MAX_PAYLOAD_BYTES should fit");
        assert_eq!(exact_fit.rows.len(), 1);
        assert_eq!(exact_fit.cursor, None);
        assert_eq!(
            success("req-exact", &exact_fit)
                .to_wire_text()
                .unwrap()
                .len(),
            MAX_PAYLOAD_BYTES as usize
        );

        assert_eq!(
            fitted_decision_log(
                "req-exact",
                DecisionLogPageResult {
                    rows: vec![wide_log_entry(42, exact_bg_len + 1)],
                    next_cursor: None,
                },
            )
            .err(),
            Some("response_too_large")
        );

        let base_pair = fitted_decision_log(
            "req-final",
            DecisionLogPageResult {
                rows: vec![wide_log_entry(42, 0), wide_log_entry(41, 0)],
                next_cursor: None,
            },
        )
        .expect("two small rows should fit");
        let base_pair_len = success("req-final", &base_pair)
            .to_wire_text()
            .unwrap()
            .len();
        let final_bg_len = (MAX_PAYLOAD_BYTES as usize) - base_pair_len;

        let fitted_final = fitted_decision_log(
            "req-final",
            DecisionLogPageResult {
                rows: vec![wide_log_entry(42, 0), wide_log_entry(41, final_bg_len)],
                next_cursor: None,
            },
        )
        .expect("final row without next_cursor should fit at exact MAX_PAYLOAD_BYTES");
        assert_eq!(fitted_final.rows.len(), 2);
        assert_eq!(fitted_final.cursor, None);
        assert_eq!(
            success("req-final", &fitted_final)
                .to_wire_text()
                .unwrap()
                .len(),
            MAX_PAYLOAD_BYTES as usize
        );

        let fitted_with_cursor = fitted_decision_log(
            "req-final",
            DecisionLogPageResult {
                rows: vec![wide_log_entry(42, 0), wide_log_entry(41, final_bg_len)],
                next_cursor: Some("40".into()),
            },
        )
        .expect("first row should fit with cursor when final row plus cursor exceeds limit");
        assert_eq!(fitted_with_cursor.rows.len(), 1);
        assert_eq!(fitted_with_cursor.cursor.as_deref(), Some("42"));
    }

    fn wide_overview(project_id: Option<&str>) -> DecisionOverviewResult {
        let days: Vec<DecisionDayBucket> = (0..14_u64)
            .map(|index| DecisionDayBucket {
                day_ms: 1_700_000_000_000 + index * 86_400_000,
                by_you: index + 1,
                by_helper: index % 3,
            })
            .collect();
        let totals = DecisionOverviewTotals {
            decided: 140,
            by_you: 120,
            by_helper: 20,
            against: 15,
            sent_back: 7,
            guessed: 0,
            predicted: 0,
            rules: 0,
        };
        let projects: Vec<DecisionProjectSummary> = (0..256_usize)
            .map(|index| DecisionProjectSummary {
                project_id: format!("proj-{index:03}"),
                name: format!("{}-{index:03}", "決".repeat(40)),
                totals: DecisionOverviewTotals {
                    decided: (256 - index) as u64,
                    by_you: (256 - index) as u64,
                    by_helper: 0,
                    against: 0,
                    sent_back: 0,
                    guessed: 0,
                    predicted: 0,
                    rules: 0,
                },
                vision: false,
            })
            .collect();
        let recent: Vec<DecisionRecentRow> = (0..20_usize)
            .map(|index| DecisionRecentRow {
                ask_id: format!("{index:032x}"),
                conversation_id: Some("00000000-0000-4000-8000-000000000001".into()),
                can_show_anyway: false,
                question: "q".repeat(500),
                answer: "a".repeat(500),
                by: DecisionRecentActor::You,
                against: false,
                taught: Some("t".repeat(500)),
            })
            .collect();
        DecisionOverviewResult {
            project_id: project_id.map(ToOwned::to_owned),
            days,
            totals,
            projects,
            recent,
            proposals: Vec::new(),
            guesses: Vec::new(),
            next_question: None,
            helper: super::DecisionHelperSettingsState {
                defaults: super::DecisionHelperFlags {
                    screen: true,
                    send_back: false,
                    easy_choices: "wait".into(),
                    easy_after_seconds: 300,
                    ask_why: true,
                    rule_questions: true,
                    agent: None,
                    model: None,
                },
                own: None,
                rev: 1,
            },
            notes: Vec::new(),
            truncated: false,
            notes_truncated: false,
        }
    }

    #[test]
    fn helper_queue_and_overview_notes_fit_within_max_payload_bytes() {
        let wide_returns: Vec<super::DecisionHelperReturn> = (0..64_usize)
            .map(|i| super::DecisionHelperReturn {
                conversation_id: "00000000-0000-4000-8000-000000000001".into(),
                ask_id: format!("{i:032x}"),
                question: "q".repeat(160),
                why: "w".repeat(1024),
                at_ms: 1_000 + i as u64,
            })
            .collect();
        let fitted = super::fitted_helper_queue(
            "req-queue",
            super::DecisionHelperQueueResult {
                screening: 3,
                returned: wide_returns,
                answered: Vec::new(),
                truncated: false,
            },
        )
        .expect("helperQueue must fit");
        let wire = super::success("req-queue", &fitted)
            .to_wire_text()
            .expect("serialize");
        assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted.truncated);
        assert!(!fitted.returned.is_empty());

        let already_cut = super::fitted_helper_queue(
            "req-queue",
            super::DecisionHelperQueueResult {
                screening: 0,
                returned: fitted.returned.into_iter().take(1).collect(),
                answered: Vec::new(),
                truncated: true,
            },
        )
        .expect("one row fits");
        assert!(already_cut.truncated);

        let both = super::fitted_helper_queue(
            "req-queue",
            super::DecisionHelperQueueResult {
                screening: 0,
                returned: (0..64_usize)
                    .map(|i| super::DecisionHelperReturn {
                        conversation_id: "00000000-0000-4000-8000-000000000001".into(),
                        ask_id: format!("{i:032x}"),
                        question: "q".repeat(160),
                        why: "w".repeat(1024),
                        at_ms: 1_000 - i as u64,
                    })
                    .collect(),
                answered: (0..64_usize)
                    .map(|i| super::DecisionHelperAnswered {
                        conversation_id: "00000000-0000-4000-8000-000000000001".into(),
                        ask_id: format!("{:032x}", 100 + i),
                        question: "q".repeat(160),
                        choice: "c".repeat(80),
                        reason: "r".repeat(1024),
                        at_ms: 2_000 - i as u64,
                    })
                    .collect(),
                truncated: false,
            },
        )
        .expect("both lists must fit");
        let wire = super::success("req-queue", &both)
            .to_wire_text()
            .expect("serialize");
        assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(both.truncated);
        assert!(!both.answered.is_empty());
        assert!(both.returned.is_empty(), "the newest rows are kept");
        assert_eq!(both.answered[0].at_ms, 2_000);

        let mut overview = wide_overview(None);
        overview.notes = (0..64_usize)
            .map(|i| super::DecisionHelperNote {
                id: format!("note_{i:02}"),
                text: "n".repeat(240),
                source: "s".repeat(120),
                project_id: Some("payments".into()),
                rule_id: None,
                rule_rev: None,
            })
            .collect();
        let fitted_ov =
            super::fitted_decision_overview("req-ov", overview).expect("overview must fit");
        let ov_wire = super::success("req-ov", &fitted_ov)
            .to_wire_text()
            .expect("serialize");
        assert!(ov_wire.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted_ov.notes_truncated);
    }

    #[test]
    fn decision_overview_fits_wide_projects_and_recent_within_frame() {
        let overview = wide_overview(None);
        let fitted = fitted_decision_overview("req-overview-all", overview)
            .expect("unfiltered overview should fit");
        let wire = success("req-overview-all", &fitted).to_wire_text().unwrap();
        assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted.truncated);
        assert_eq!(fitted.days.len(), 14);
        assert_eq!(fitted.totals.decided, 140);
        assert_eq!(fitted.totals.by_you, 120);
        assert_eq!(fitted.totals.by_helper, 20);
        assert_eq!(fitted.totals.against, 15);
        assert_eq!(fitted.totals.sent_back, 7);
        assert!(!fitted.projects.is_empty());
        assert!(!fitted.recent.is_empty());
        assert!(fitted.projects.len() < 256 || fitted.recent.len() < 20);

        let filtered = wide_overview(Some("proj-250"));
        let fitted_filtered = fitted_decision_overview("req-overview-proj", filtered)
            .expect("filtered overview should fit");
        let wire_filtered = success("req-overview-proj", &fitted_filtered)
            .to_wire_text()
            .unwrap();
        assert!(wire_filtered.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted_filtered.truncated);
        assert_eq!(fitted_filtered.project_id.as_deref(), Some("proj-250"));
        assert_eq!(fitted_filtered.days.len(), 14);
        assert_eq!(fitted_filtered.totals.decided, 140);
        assert!(fitted_filtered
            .projects
            .iter()
            .any(|project| project.project_id == "proj-250"));
        assert!(!fitted_filtered.recent.is_empty());

        let huge_id = "x".repeat(MAX_PAYLOAD_BYTES as usize);
        assert_eq!(
            fitted_decision_overview(&huge_id, wide_overview(None)).err(),
            Some("response_too_large")
        );
    }

    fn rule_with_history(index: usize, history_len: usize, text_len: usize) -> ProjectRuleRecord {
        let statement = format!("r{index:02}-{}", "x".repeat(text_len.saturating_sub(4)));
        let history = (history_len > 0).then(|| {
            (1..=history_len as u64)
                .map(|rev| ProjectRuleHistoryEntry {
                    rev,
                    action: if rev == 1 {
                        "confirm".into()
                    } else {
                        "edit".into()
                    },
                    actor: "owner".into(),
                    at_ms: 1_700_000_000_000 + rev * 1_000,
                    text: format!(
                        "r{index:02}-v{rev:02}-{}",
                        "h".repeat(text_len.saturating_sub(8))
                    ),
                })
                .collect()
        });
        ProjectRuleRecord {
            id: format!("rul_{index:02}"),
            project_id: "payments".into(),
            text: statement,
            state: "confirmed".into(),
            rev: (history_len.max(1)) as u64,
            source: ProjectRuleSource {
                kind: "manual".into(),
                label: "Project rule".into(),
                ask_id: None,
                assumption: None,
                vision_url: None,
                content_hash: None,
            },
            updated_at_ms: 1_700_000_100_000,
            history,
        }
    }

    #[test]
    fn project_rules_fits_rich_history_and_worst_case_within_frame() {
        let small = ProjectRulesResult {
            project_id: "payments".into(),
            rules: vec![rule_with_history(0, 3, 40)],
            proposals: vec![ProjectRuleProposal {
                id: "prp_00".into(),
                project_id: "payments".into(),
                text: "Keep retries idempotent".into(),
                proposer: "decision-helper".into(),
                source: ProjectRuleSource {
                    kind: "decision_ask".into(),
                    label: "Proposed".into(),
                    ask_id: None,
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                },
                rule_id: Some("rul_00".into()),
                base_rev: 3,
                stale: false,
                created_at_ms: 1_700_000_200_000,
            }],
            truncated: false,
        };
        let fitted_small =
            fitted_project_rules("req-rules-small", small).expect("small response fits completely");
        assert!(!fitted_small.truncated);
        assert_eq!(fitted_small.rules.len(), 1);
        assert_eq!(
            fitted_small.rules[0]
                .history
                .as_ref()
                .map(|h| h.iter().map(|e| e.rev).collect::<Vec<_>>()),
            Some(vec![1, 2, 3])
        );
        assert_eq!(fitted_small.proposals.len(), 1);

        let four_rules_full_history = ProjectRulesResult {
            project_id: "payments".into(),
            rules: (0..4).map(|i| rule_with_history(i, 64, 240)).collect(),
            proposals: Vec::new(),
            truncated: false,
        };
        let raw_len = success("req-rules-4x64", &four_rules_full_history)
            .to_wire_text()
            .unwrap()
            .len();
        assert!(raw_len > MAX_PAYLOAD_BYTES as usize);

        let fitted_4x64 = fitted_project_rules("req-rules-4x64", four_rules_full_history)
            .expect("4x64 rules with 240B history fits within frame");
        let wire_4x64 = success("req-rules-4x64", &fitted_4x64)
            .to_wire_text()
            .unwrap();
        assert!(wire_4x64.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted_4x64.truncated);
        assert_eq!(fitted_4x64.rules.len(), 4);
        for rule in &fitted_4x64.rules {
            let history = rule
                .history
                .as_ref()
                .expect("every rule keeps recent history entries");
            assert!(!history.is_empty());
            assert_eq!(history.last().map(|e| e.rev), Some(64));
            assert!(history
                .windows(2)
                .all(|pair| pair[0].rev + 1 == pair[1].rev));
        }

        let single_rule_full_history = ProjectRulesResult {
            project_id: "payments".into(),
            rules: vec![rule_with_history(0, 64, 240)],
            proposals: Vec::new(),
            truncated: false,
        };
        let fitted_single = fitted_project_rules("req-rules-single", single_rule_full_history)
            .expect("single rule with 64 history entries fits completely");
        assert!(!fitted_single.truncated);
        assert_eq!(
            fitted_single.rules[0].history.as_ref().map(Vec::len),
            Some(64)
        );
        assert!(
            success("req-rules-single", &fitted_single)
                .to_wire_text()
                .unwrap()
                .len()
                <= MAX_PAYLOAD_BYTES as usize
        );

        let worst_case = ProjectRulesResult {
            project_id: "payments".into(),
            rules: (0..64).map(|i| rule_with_history(i, 64, 240)).collect(),
            proposals: (0..64)
                .map(|i| ProjectRuleProposal {
                    id: format!("prp_{i:02}"),
                    project_id: "payments".into(),
                    text: "p".repeat(240),
                    proposer: "a".repeat(128),
                    source: ProjectRuleSource {
                        kind: "decision_ask".into(),
                        label: "Proposed".into(),
                        ask_id: None,
                        assumption: None,
                        vision_url: None,
                        content_hash: None,
                    },
                    rule_id: Some(format!("rul_{i:02}")),
                    base_rev: 64,
                    stale: false,
                    created_at_ms: 1_700_000_200_000,
                })
                .collect(),
            truncated: false,
        };
        let fitted_worst = fitted_project_rules("req-rules-64x64", worst_case)
            .expect("worst-case 64x64 rules and 64 proposals fits within frame");
        let wire_worst = success("req-rules-64x64", &fitted_worst)
            .to_wire_text()
            .unwrap();
        assert!(wire_worst.len() <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted_worst.truncated);
        assert!(!fitted_worst.rules.is_empty());
        assert!(!fitted_worst.proposals.is_empty());

        let huge_id = "x".repeat(MAX_PAYLOAD_BYTES as usize);
        assert_eq!(
            fitted_project_rules(
                &huge_id,
                ProjectRulesResult {
                    project_id: "payments".into(),
                    rules: Vec::new(),
                    proposals: Vec::new(),
                    truncated: false,
                },
            )
            .err(),
            Some("response_too_large")
        );
    }

    fn escaped_rule_with_history(history_len: usize) -> ProjectRuleRecord {
        let escaped_text = "\"".repeat(240);
        let escaped_actor = "\\".repeat(256);
        let history = (history_len > 0).then(|| {
            (1..=history_len as u64)
                .map(|rev| ProjectRuleHistoryEntry {
                    rev,
                    action: if rev == 1 {
                        "confirm".into()
                    } else {
                        "edit".into()
                    },
                    actor: escaped_actor.clone(),
                    at_ms: 1_700_000_000_000 + rev * 1_000,
                    text: escaped_text.clone(),
                })
                .collect()
        });
        ProjectRuleRecord {
            id: format!("rul_{}", "q".repeat(60)),
            project_id: "payments".into(),
            text: escaped_text,
            state: "confirmed".into(),
            rev: history_len.max(1) as u64,
            source: ProjectRuleSource {
                kind: "decision_ask".into(),
                label: "\"".repeat(120),
                ask_id: Some("a".repeat(64)),
                assumption: Some(0),
                vision_url: Some(format!("https://example.com/{}", "v".repeat(200))),
                content_hash: Some("c".repeat(64)),
            },
            updated_at_ms: 1_700_000_100_000,
            history,
        }
    }

    #[test]
    fn rule_change_fits_escaped_history_within_frame() {
        let small = RuleChangeResult {
            project_id: "payments".into(),
            rule: Some(rule_with_history(0, 3, 40)),
            proposal: None,
            ask_id: None,
            truncated: false,
        };
        let fitted_small =
            fitted_rule_change("req-change-small", small).expect("small rule.change fits");
        assert!(!fitted_small.truncated);
        assert_eq!(
            fitted_small
                .rule
                .as_ref()
                .and_then(|r| r.history.as_ref())
                .map(|h| h.iter().map(|e| e.rev).collect::<Vec<_>>()),
            Some(vec![1, 2, 3])
        );
        assert!(
            success("req-change-small", &fitted_small)
                .to_wire_text()
                .unwrap()
                .len()
                <= MAX_PAYLOAD_BYTES as usize
        );

        let escaped_edit = RuleChangeResult {
            project_id: "payments".into(),
            rule: Some(escaped_rule_with_history(64)),
            proposal: None,
            ask_id: None,
            truncated: false,
        };
        let raw_edit_len = success("req-change-edit", &escaped_edit)
            .to_wire_text()
            .unwrap()
            .len();
        assert!(raw_edit_len > MAX_PAYLOAD_BYTES as usize);

        let fitted_edit = fitted_rule_change("req-change-edit", escaped_edit)
            .expect("escaped 64-history edit fits within frame");
        assert!(fitted_edit.truncated);
        let wire_edit_len = success("req-change-edit", &fitted_edit)
            .to_wire_text()
            .unwrap()
            .len();
        assert!(wire_edit_len <= MAX_PAYLOAD_BYTES as usize);
        let edit_history = fitted_edit
            .rule
            .as_ref()
            .and_then(|r| r.history.as_ref())
            .expect("escaped edit keeps newest history suffix");
        assert!(!edit_history.is_empty());
        assert!(edit_history.len() < 64);
        assert_eq!(edit_history.last().map(|e| e.rev), Some(64));
        assert!(edit_history
            .windows(2)
            .all(|pair| pair[0].rev + 1 == pair[1].rev));

        let max_request_id = "\u{0001}".repeat(256);
        let escaped_confirm = RuleChangeResult {
            project_id: "payments".into(),
            rule: Some(escaped_rule_with_history(64)),
            proposal: Some(ProjectRuleProposal {
                id: format!("prp_{}", "p".repeat(60)),
                project_id: "payments".into(),
                text: "\"".repeat(240),
                proposer: "\\".repeat(256),
                source: ProjectRuleSource {
                    kind: "decision_ask".into(),
                    label: "\"".repeat(120),
                    ask_id: Some("a".repeat(64)),
                    assumption: Some(0),
                    vision_url: Some(format!("https://example.com/{}", "v".repeat(200))),
                    content_hash: Some("c".repeat(64)),
                },
                rule_id: Some(format!("rul_{}", "q".repeat(60))),
                base_rev: 63,
                stale: false,
                created_at_ms: 1_700_000_200_000,
            }),
            ask_id: None,
            truncated: false,
        };
        let raw_confirm_len = success(&max_request_id, &escaped_confirm)
            .to_wire_text()
            .unwrap()
            .len();
        assert!(raw_confirm_len > MAX_PAYLOAD_BYTES as usize);

        let fitted_confirm = fitted_rule_change(&max_request_id, escaped_confirm)
            .expect("escaped 64-history confirm with proposal and max request_id fits");
        assert!(fitted_confirm.truncated);
        let wire_confirm_len = success(&max_request_id, &fitted_confirm)
            .to_wire_text()
            .unwrap()
            .len();
        assert!(wire_confirm_len <= MAX_PAYLOAD_BYTES as usize);
        assert!(fitted_confirm.proposal.is_some());
        let confirm_history = fitted_confirm
            .rule
            .as_ref()
            .and_then(|r| r.history.as_ref())
            .expect("escaped confirm keeps newest history suffix");
        assert!(!confirm_history.is_empty());
        assert!(confirm_history.len() < 64);
        assert_eq!(confirm_history.last().map(|e| e.rev), Some(64));
        assert!(confirm_history
            .windows(2)
            .all(|pair| pair[0].rev + 1 == pair[1].rev));

        let boundary_result = RuleChangeResult {
            project_id: "payments".into(),
            rule: Some(rule_with_history(0, 3, 40)),
            proposal: None,
            ask_id: None,
            truncated: false,
        };
        let boundary_base_len = success("req-b", &boundary_result)
            .to_wire_text()
            .unwrap()
            .len();
        let one_byte_over_id =
            "b".repeat((MAX_PAYLOAD_BYTES as usize) - boundary_base_len + "req-b".len() + 1);
        let fitted_boundary = fitted_rule_change(&one_byte_over_id, boundary_result)
            .expect("one-byte-over history trims oldest entry and discloses truncation");
        assert!(fitted_boundary.truncated);
        assert_eq!(
            fitted_boundary
                .rule
                .as_ref()
                .and_then(|r| r.history.as_ref())
                .map(|h| h.iter().map(|e| e.rev).collect::<Vec<_>>()),
            Some(vec![2, 3])
        );
        assert!(
            success(&one_byte_over_id, &fitted_boundary)
                .to_wire_text()
                .unwrap()
                .len()
                <= MAX_PAYLOAD_BYTES as usize
        );

        let mut tight_base_rule = escaped_rule_with_history(64);
        tight_base_rule.history = None;
        let tight_base_len = success(
            "req-tight",
            &RuleChangeResult {
                project_id: "payments".into(),
                rule: Some(tight_base_rule),
                proposal: None,
                ask_id: None,
                truncated: true,
            },
        )
        .to_wire_text()
        .unwrap()
        .len();
        let tight_id =
            "z".repeat((MAX_PAYLOAD_BYTES as usize) - tight_base_len + "req-tight".len());
        let zero_history = fitted_rule_change(
            &tight_id,
            RuleChangeResult {
                project_id: "payments".into(),
                rule: Some(escaped_rule_with_history(64)),
                proposal: None,
                ask_id: None,
                truncated: false,
            },
        )
        .expect("rule.change drops all history when zero entries fit");
        assert!(zero_history.truncated);
        assert!(zero_history
            .rule
            .as_ref()
            .and_then(|r| r.history.as_ref())
            .is_none());
        assert_eq!(
            success(&tight_id, &zero_history)
                .to_wire_text()
                .unwrap()
                .len(),
            MAX_PAYLOAD_BYTES as usize
        );

        let huge_id = "x".repeat(MAX_PAYLOAD_BYTES as usize);
        assert_eq!(
            fitted_rule_change(
                &huge_id,
                RuleChangeResult {
                    project_id: "payments".into(),
                    rule: Some(rule_with_history(0, 3, 40)),
                    proposal: None,
                    ask_id: None,
                    truncated: false,
                },
            )
            .err(),
            Some("response_too_large")
        );
    }

    #[test]
    fn rule_changed_push_event_stays_bounded_within_frame() {
        let worst_event = EventFrame::push(
            product_event::RULE_CHANGED,
            &RuleChanged {
                project_id: "\"".repeat(128),
                rule_id: Some("\"".repeat(64)),
                rev: 9_007_199_254_740_991,
            },
            u64::MAX,
            0,
        )
        .expect("rule.changed event encodes");
        let wire_len = OutgoingMessage::Event(worst_event)
            .to_wire_text()
            .unwrap()
            .len();
        assert!(wire_len < 1_024);
        assert!(wire_len <= MAX_PAYLOAD_BYTES as usize);
    }
}
