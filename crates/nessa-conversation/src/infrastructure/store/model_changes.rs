//! Durable native-model intents and atomic committed selections.
use super::agent_switches::{parse_code, selection};
use super::{
    failed, next_revision, read, read_mode_request, stored_time, time, unreadable,
    LocalConversationStore,
};
use crate::application::{
    ConversationError, ConversationFuture, ConversationModelApplication, ConversationModelRequest,
    ConversationModelRequestState, ConversationModelSelection,
};
use crate::application::{ModelRecovery, SelectionRecord};
use crate::domain::Conversation;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::selection::Cause;
use nessa_conversation_core::ConversationId;
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use nessa_local_database::OpenError;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::providers::ProviderIdentity;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::ConversationModelChangeEffect;
use nessa_types::agents::AgentId;

/// Current contract only: opening refuses an earlier alpha shape before any
/// service can issue SQL against it. A version 7 file may already have held
/// `model_requests` when it was brought to 8 (`schema_upgrades/7.sql`); this
/// checks that the table it kept is the current one.
pub(super) fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    connection.prepare("SELECT conversation_id,request_id,initiator,surface,prior_provider,prior_context,requested_provider,requested_context,prior_model,prior_mode,requested_model,state,application,applied_mode,effect,requested_at_ms,agent,failure_cause,recovery,terminal_failure_code FROM model_requests LIMIT 0")
        .map_err(|error| OpenError::Damaged(format!("conversation metadata lacks the required current model-request shape: {error}")))?;
    let pending_index: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_index_list('model_requests') WHERE name='one_pending_model_request' AND \"unique\"=1 AND partial=1)",
        [], |row|row.get(0),
    ).map_err(OpenError::Database)?;
    if !pending_index {
        return Err(OpenError::Damaged(
            "conversation metadata lacks the current pending-model constraint".into(),
        ));
    }
    Ok(())
}

pub(super) fn read_request(
    connection: &Connection,
    id: &ConversationId,
    request: Option<&str>,
) -> Result<Option<ConversationModelRequest>, ConversationError> {
    let query = "SELECT m.request_id,m.initiator,m.surface,m.prior_model,m.prior_mode,m.requested_model,m.state,m.requested_at_ms,m.application,m.applied_mode,m.effect,c.organization_id,m.prior_provider,m.prior_context,m.requested_provider,m.requested_context,m.agent,m.failure_cause,m.recovery,m.terminal_failure_code FROM model_requests m JOIN conversations c ON c.id=m.conversation_id WHERE m.conversation_id=?1 AND ((?2 IS NULL AND m.state='pending') OR m.request_id=?2)";
    connection
        .query_row(query, params![id.to_string(), request], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, String>(12)?,
                row.get::<_, String>(13)?,
                row.get::<_, String>(14)?,
                row.get::<_, String>(15)?,
                row.get::<_, String>(16)?,
                row.get::<_, Option<String>>(17)?,
                row.get::<_, Option<String>>(18)?,
                row.get::<_, Option<String>>(19)?,
            ))
        })
        .optional()
        .map_err(failed)?
        .map(
            |(
                request_id,
                initiator,
                surface,
                prior,
                prior_mode,
                requested,
                state,
                requested_at,
                application,
                applied_mode,
                effect,
                organization,
                prior_provider,
                prior_context,
                requested_provider,
                requested_context,
                agent,
                cause,
                recovery,
                terminal_code,
            )| {
                let invalid = || unreadable("model_requests", &id.to_string());
                let model = ConversationModelId::new(requested).map_err(|_| invalid())?;
                let prior_model = ConversationModelId::new(prior).map_err(|_| invalid())?;
                let prior_identity =
                    ProviderIdentity::new(prior_provider, prior_model.as_str(), prior_context)
                        .map_err(|_| invalid())?;
                let requested_identity =
                    ProviderIdentity::new(requested_provider, model.as_str(), requested_context)
                        .map_err(|_| invalid())?;
                if prior_identity.name() != requested_identity.name() {
                    return Err(invalid());
                }
                let cause = cause
                    .map(|text| {
                        CAUSES
                            .iter()
                            .find(|(_, name)| *name == text)
                            .map(|(cause, _)| *cause)
                            .ok_or_else(invalid)
                    })
                    .transpose()?;
                let recovery = match (recovery.as_deref(), application.as_deref()) {
                    (None, _) => None,
                    (Some("prior_verified"), Some("refused")) => Some(ModelRecovery::PriorVerified),
                    (Some("requested_committed"), Some("applied")) => {
                        Some(ModelRecovery::RequestedCommitted)
                    }
                    _ => return Err(invalid()),
                };
                let terminal_failure_code = parse_code(terminal_code)?;
                if cause.is_some()
                    != matches!(application.as_deref(), Some("refused" | "uncertain"))
                    || (terminal_failure_code.is_some() && state != "not_applied")
                {
                    return Err(invalid());
                }
                let application = match (
                    application.as_deref(),
                    applied_mode.as_deref(),
                    effect.as_deref(),
                ) {
                    (None, None, None) => None,
                    (Some("refused"), None, None) => Some(ConversationModelApplication::Refused(
                        cause.ok_or_else(invalid)?,
                    )),
                    (Some("uncertain"), None, None) => Some(
                        ConversationModelApplication::Uncertain(cause.ok_or_else(invalid)?),
                    ),
                    (Some("applied"), Some(mode), Some(effect)) => Some(
                        ConversationModelApplication::Applied(ConversationModelSelection {
                            model: model.clone(),
                            approval_mode: ConversationApprovalMode::parse(mode)
                                .ok_or_else(invalid)?,
                            effect: match effect {
                                "subsequent_responses" => {
                                    ConversationModelChangeEffect::SubsequentResponses
                                }
                                "next_turn" => ConversationModelChangeEffect::NextTurn,
                                _ => return Err(invalid()),
                            },
                        }),
                    ),
                    _ => return Err(invalid()),
                };
                let state = match state.as_str() {
                    "pending" => ConversationModelRequestState::Pending,
                    "handed_off" => ConversationModelRequestState::HandedOff,
                    "applied" => ConversationModelRequestState::Applied,
                    "not_applied" => ConversationModelRequestState::NotApplied,
                    _ => return Err(invalid()),
                };
                if model == prior_model
                    || request_id.is_empty()
                    || request_id.len() > Conversation::MAX_CREATOR_CONTEXT_BYTES
                    || surface.is_empty()
                    || surface.len() > Conversation::MAX_CREATOR_CONTEXT_BYTES
                    || (state != ConversationModelRequestState::Pending && application.is_none())
                    || (state == ConversationModelRequestState::Applied
                        && !matches!(application, Some(ConversationModelApplication::Applied(_))))
                    || (matches!(
                        state,
                        ConversationModelRequestState::NotApplied
                            | ConversationModelRequestState::HandedOff
                    ) && !matches!(application, Some(ConversationModelApplication::Refused(_))))
                {
                    return Err(invalid());
                }
                Ok(ConversationModelRequest {
                    conversation_id: id.clone(),
                    organization_id: OrganizationId::new(organization).map_err(|_| invalid())?,
                    request_id,
                    initiator_principal_id: PrincipalId::new(initiator).map_err(|_| invalid())?,
                    initiator_surface_id: surface,
                    agent: AgentId::parse(&agent).ok_or_else(invalid)?,
                    recovery,
                    terminal_failure_code,
                    prior_identity,
                    requested_identity,
                    prior_model,
                    prior_approval_mode: ConversationApprovalMode::parse(&prior_mode)
                        .ok_or_else(invalid)?,
                    requested_model: model,
                    state,
                    application,
                    requested_at_ms: time(requested_at).ok_or_else(invalid)?,
                })
            },
        )
        .transpose()
}

pub(super) fn begin(
    store: &LocalConversationStore,
    request: ConversationModelRequest,
) -> ConversationFuture<'_, ConversationModelRequest> {
    store.run(move |connection| {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let current =
            read(&transaction, &request.conversation_id)?.ok_or(ConversationError::NotFound)?;
        if current.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        if let Some(saved) = selection(&transaction, &request.conversation_id, &request.request_id)? {
            let SelectionRecord::Native(existing) = saved else {
                return Err(ConversationError::RequestConflict);
            };
            if existing.agent != request.agent
                || existing.organization_id != request.organization_id
                || existing.initiator_principal_id != request.initiator_principal_id
                || existing.initiator_surface_id != request.initiator_surface_id
                || existing.requested_model != request.requested_model
                || existing.requested_identity != request.requested_identity
            {
                return Err(ConversationError::RequestConflict);
            }
            return Ok(existing);
        }
        if read_request(&transaction, &request.conversation_id, None)?.is_some()
            || read_mode_request(&transaction, &request.conversation_id, None)?.is_some()
            || super::agent_switches::read_switch(&transaction, &request.conversation_id, None)?
                .is_some()
            || current.agent() != Some(request.agent)
            || current.model() != &request.prior_model
            || current.approval_mode() != request.prior_approval_mode
            || current.organization() != &request.organization_id
            || request.state != ConversationModelRequestState::Pending
            || request.application.is_some()
            || request.recovery.is_some()
            || request.terminal_failure_code.is_some()
            || request.prior_model == request.requested_model
            || request.prior_identity.model_id() != request.prior_model.as_str()
            || request.requested_identity.model_id() != request.requested_model.as_str()
            || request.prior_identity.name() != request.requested_identity.name()
        {
            return Err(ConversationError::ModelChangeUncertain);
        }
        let insert = "INSERT INTO model_requests(conversation_id,request_id,initiator,surface,prior_model,prior_mode,requested_model,state,requested_at_ms,prior_provider,prior_context,requested_provider,requested_context,agent) VALUES(?1,?2,?3,?4,?5,?6,?7,'pending',?8,?9,?10,?11,?12,?13)";
        transaction
            .execute(
                insert,
                params![
                    request.conversation_id.to_string(),
                    request.request_id,
                    request.initiator_principal_id.as_str(),
                    request.initiator_surface_id,
                    request.prior_model.as_str(),
                    request.prior_approval_mode.as_str(),
                    request.requested_model.as_str(),
                    stored_time(request.requested_at_ms)?,
                    request.prior_identity.name(),
                    request.prior_identity.context(),
                    request.requested_identity.name(),
                    request.requested_identity.context(),
                    request.agent.name(),
                ],
            )
            .map_err(failed)?;
        let saved = read_request(
            &transaction,
            &request.conversation_id,
            Some(&request.request_id),
        )?
        .ok_or(ConversationError::Metadata)?;
        if saved != request {
            return Err(ConversationError::Metadata);
        }
        transaction.commit().map_err(failed)?;
        Ok(saved)
    })
}

pub(super) fn observe<'a>(
    store: &'a LocalConversationStore,
    id: &ConversationId,
    request_id: &str,
    application: ConversationModelApplication,
) -> ConversationFuture<'a, ConversationModelRequest> {
    let id = id.clone();
    let request_id = request_id.to_owned();
    store.run(move |connection| {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let request = selection(&transaction, &id, &request_id)?
            .and_then(SelectionRecord::native)
            .ok_or(ConversationError::NotFound)?;
        if request.state != ConversationModelRequestState::Pending {
            return Err(ConversationError::RequestConflict);
        }
        let observed = request.observed(application.clone())?;
        let recovery = observed.recovery.map(|value| match value {
            ModelRecovery::PriorVerified => "prior_verified",
            ModelRecovery::RequestedCommitted => "requested_committed",
        });
        let (state, mode, effect, cause) = match &application {
            ConversationModelApplication::Applied(selection) => {
                if selection.model != request.requested_model {
                    return Err(ConversationError::RequestConflict);
                }
                let effect = match selection.effect {
                    ConversationModelChangeEffect::SubsequentResponses => "subsequent_responses",
                    ConversationModelChangeEffect::NextTurn => "next_turn",
                };
                (
                    "applied",
                    Some(selection.approval_mode.as_str()),
                    Some(effect),
                    None,
                )
            }
            ConversationModelApplication::Refused(cause) => {
                ("refused", None, None, Some(cause_name(*cause)))
            }
            ConversationModelApplication::Uncertain(cause) => {
                ("uncertain", None, None, Some(cause_name(*cause)))
            }
        };
        let update = "UPDATE model_requests SET application=?1,applied_mode=?2,effect=?3,failure_cause=?6,recovery=?7 WHERE conversation_id=?4 AND request_id=?5 AND state='pending'";
        transaction
            .execute(
                update,
                params![
                    state,
                    mode,
                    effect,
                    id.to_string(),
                    request_id,
                    cause,
                    recovery
                ],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(observed)
    })
}

pub(super) fn finish<'a>(
    store: &'a LocalConversationStore,
    id: &ConversationId,
    request_id: &str,
    state: ConversationModelRequestState,
    terminal_failure_code: Option<ConversationErrorCode>,
) -> ConversationFuture<'a, ConversationModelRequest> {
    let id = id.clone();
    let request_id = request_id.to_owned();
    let changes = store.changes.clone();
    store.run(move |connection| {
        if !matches!(
            state,
            ConversationModelRequestState::Applied | ConversationModelRequestState::NotApplied
        ) || (terminal_failure_code.is_some() && state != ConversationModelRequestState::NotApplied)
        {
            return Err(ConversationError::InvalidInput);
        }
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let request = selection(&transaction, &id, &request_id)?
            .and_then(SelectionRecord::native)
            .ok_or(ConversationError::NotFound)?;
        if request.application.is_none()
            || (state == ConversationModelRequestState::Applied
                && !matches!(
                    request.application,
                    Some(ConversationModelApplication::Applied(_))
                ))
            || (matches!(
                state,
                ConversationModelRequestState::NotApplied | ConversationModelRequestState::HandedOff
            ) && !matches!(
                request.application,
                Some(ConversationModelApplication::Refused(_))
            ))
        {
            return Err(ConversationError::ModelChangeUncertain);
        }
        if request.state != ConversationModelRequestState::Pending {
            return if request.state == state && request.terminal_failure_code == terminal_failure_code {
                Ok(request)
            } else {
                Err(ConversationError::RequestConflict)
            };
        }
        let current = read(&transaction, &id)?.ok_or(ConversationError::NotFound)?;
        if current.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        if current.agent() != Some(request.agent)
            || current.model() != &request.prior_model
            || current.approval_mode() != request.prior_approval_mode
        {
            return Err(ConversationError::ModelChangeUncertain);
        }
        if state == ConversationModelRequestState::Applied {
            let Some(ConversationModelApplication::Applied(selection)) = &request.application else {
                return Err(ConversationError::ModelChangeUncertain);
            };
            let revision = next_revision(&transaction, current.owner(), false)?;
            let update = "UPDATE conversations SET model=?1,approval_mode=?2,change_revision=?3 WHERE id=?4 AND model=?5 AND approval_mode=?6";
            transaction
                .execute(
                    update,
                    params![
                        selection.model.as_str(),
                        selection.approval_mode.as_str(),
                        revision,
                        id.to_string(),
                        request.prior_model.as_str(),
                        request.prior_approval_mode.as_str()
                    ],
                )
                .map_err(failed)?;
        }
        let terminal = match state {
            ConversationModelRequestState::Applied => "applied",
            ConversationModelRequestState::NotApplied => "not_applied",
            ConversationModelRequestState::Pending | ConversationModelRequestState::HandedOff => {
                unreachable!()
            }
        };
        transaction.execute("UPDATE model_requests SET state=?1,terminal_failure_code=?4 WHERE conversation_id=?2 AND request_id=?3 AND state='pending'", params![terminal, id.to_string(), request_id,terminal_failure_code.map(ConversationErrorCode::as_str)]).map_err(failed)?;
        transaction.commit().map_err(failed)?;
        if state == ConversationModelRequestState::Applied {
            changes.publish(current.owner());
        }
        Ok(ConversationModelRequest {
            state,
            terminal_failure_code,
            ..request
        })
    })
}

const CAUSES: &[(Cause, &str)] = &[
    (Cause::LiveChangeUnsupported, "live_change_unsupported"),
    (Cause::ProviderDeclined, "provider_declined"),
    (Cause::ProviderAnswer, "provider_answer"),
    (Cause::Audit, "audit"),
    (Cause::UnstartedWork, "unstarted_work"),
    (Cause::InvalidConfiguration, "invalid_configuration"),
    (Cause::OtherContext, "other_context"),
    (Cause::ToolsUnsupported, "tools_unsupported"),
    (Cause::Persistence, "persistence"),
    (Cause::Interrupted, "interrupted"),
];

pub(in crate::infrastructure) fn cause_name(cause: Cause) -> &'static str {
    CAUSES
        .iter()
        .find(|(value, _)| *value == cause)
        .expect("native model cause")
        .1
}
