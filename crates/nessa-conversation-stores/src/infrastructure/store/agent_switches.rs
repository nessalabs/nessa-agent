//! Durable switches to another agent and the atomic commit of the agent and
//! model they leave the conversation on.
use super::{
    failed, model_changes, next_revision, read, read_mode_request, stored_time, time, unreadable,
    LocalConversationStore,
};
use crate::application::{
    ConversationAgentSwitch, ConversationAgentSwitchState, ConversationError, ConversationFuture,
    ConversationModelRequestState, SelectionRecord, SettledChoice, SwitchOrigin,
};
use crate::domain::Conversation;
use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use nessa_data::local::OpenError;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;

/// Opening refuses a file whose `agent_switches` is not the current shape.
pub(super) fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    connection
        .prepare("SELECT conversation_id,request_id,initiator,surface,prior_agent,prior_model,requested_agent,requested_model,state,requested_at_ms,origin,prior_mode,target_mode,failure_code,prior_provider,prior_context,catalog_provider,catalog_context,requested_provider,requested_context FROM agent_switches LIMIT 0")
        .map_err(|error| OpenError::Damaged(format!("conversation metadata lacks the current agent-switch shape: {error}")))?;
    let pending_index: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_index_list('agent_switches') WHERE name='one_pending_agent_switch' AND \"unique\"=1 AND partial=1)",
            [],
            |row| row.get(0),
        )
        .map_err(OpenError::Database)?;
    if !pending_index {
        return Err(OpenError::Damaged(
            "conversation metadata lacks the current pending-switch constraint".into(),
        ));
    }
    Ok(())
}

/// The switch `request` names, or the pending one when it names none.
pub(super) fn read_switch(
    connection: &Connection,
    id: &ConversationId,
    request: Option<&str>,
) -> Result<Option<ConversationAgentSwitch>, ConversationError> {
    let query = "SELECT s.request_id,s.initiator,s.surface,s.prior_agent,s.prior_model,s.requested_agent,s.requested_model,s.state,s.requested_at_ms,c.organization_id,s.origin,s.prior_mode,s.target_mode,s.failure_code,s.prior_provider,s.prior_context,s.catalog_provider,s.catalog_context,s.requested_provider,s.requested_context FROM agent_switches s JOIN conversations c ON c.id=s.conversation_id WHERE s.conversation_id=?1 AND ((?2 IS NULL AND s.state='pending') OR s.request_id=?2)";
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
                row.get::<_, String>(7)?,
                row.get::<_, i64>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, String>(12)?,
                row.get::<_, Option<String>>(13)?,
                row.get::<_, String>(14)?,
                row.get::<_, String>(15)?,
                row.get::<_, String>(16)?,
                row.get::<_, String>(17)?,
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
                prior_agent,
                prior_model,
                requested_agent,
                requested_model,
                state,
                requested_at,
                organization,
                origin,
                prior_mode,
                target_mode,
                failure_code,
                prior_provider,
                prior_context,
                catalog_provider,
                catalog_context,
                requested_provider,
                requested_context,
            )| {
                let invalid = || unreadable("agent_switches", &id.to_string());
                let request = ConversationAgentSwitch {
                    origin: match origin.as_str() {
                        "switch_agent" => SwitchOrigin::SwitchAgent,
                        "set_model_direct" => SwitchOrigin::SetModelDirect,
                        "set_model_fallback" => SwitchOrigin::SetModelFallback,
                        _ => return Err(invalid()),
                    },
                    prior_mode: ConversationApprovalMode::parse(&prior_mode).ok_or_else(invalid)?,
                    target_mode: ConversationApprovalMode::parse(&target_mode)
                        .ok_or_else(invalid)?,
                    failure_code: parse_code(failure_code)?,
                    conversation_id: id.clone(),
                    organization_id: OrganizationId::new(organization).map_err(|_| invalid())?,
                    request_id,
                    initiator_principal_id: PrincipalId::new(initiator).map_err(|_| invalid())?,
                    initiator_surface_id: surface,
                    prior_identity: ProviderIdentity::new(
                        prior_provider,
                        &prior_model,
                        prior_context,
                    )
                    .map_err(|_| invalid())?,
                    catalog_identity: ProviderIdentity::new(
                        catalog_provider,
                        &requested_model,
                        catalog_context,
                    )
                    .map_err(|_| invalid())?,
                    requested_identity: match (requested_provider, requested_context) {
                        (Some(name), Some(context)) => Some(
                            ProviderIdentity::new(name, &requested_model, context)
                                .map_err(|_| invalid())?,
                        ),
                        (None, None) => None,
                        _ => return Err(invalid()),
                    },
                    prior_agent: AgentId::parse(&prior_agent).ok_or_else(invalid)?,
                    prior_model: ConversationModelId::new(prior_model).map_err(|_| invalid())?,
                    requested_agent: AgentId::parse(&requested_agent).ok_or_else(invalid)?,
                    requested_model: ConversationModelId::new(requested_model)
                        .map_err(|_| invalid())?,
                    state: match state.as_str() {
                        "pending" => ConversationAgentSwitchState::Pending,
                        "applied" => ConversationAgentSwitchState::Applied,
                        "not_applied" => ConversationAgentSwitchState::NotApplied,
                        _ => return Err(invalid()),
                    },
                    requested_at_ms: time(requested_at).ok_or_else(invalid)?,
                };
                if !request.valid_target()
                    || (request.failure_code.is_some()
                        && request.state == ConversationAgentSwitchState::Applied)
                    || request.request_id.is_empty()
                    || request.initiator_surface_id.is_empty()
                {
                    return Err(invalid());
                }
                Ok(request)
            },
        )
        .transpose()
}

pub(super) fn begin(
    store: &LocalConversationStore,
    request: ConversationAgentSwitch,
    transfer: bool,
) -> ConversationFuture<'_, ConversationAgentSwitch> {
    store.run(move |connection| {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let id = &request.conversation_id;
        let current = read(&transaction, id)?.ok_or(ConversationError::NotFound)?;
        if current.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        if transfer != (request.origin == SwitchOrigin::SetModelFallback) {
            return Err(ConversationError::RequestConflict);
        }
        match selection(&transaction, id, &request.request_id)? {
            Some(SelectionRecord::Switch(existing, _))
                if existing.same_request(&request)
                    && (!transfer
                        || (existing.prior_mode == request.prior_mode
                            && existing.target_mode == request.target_mode
                            && existing.requested_at_ms == request.requested_at_ms
                            && existing.prior_model == request.prior_model)) =>
            {
                return Ok(existing)
            }
            Some(SelectionRecord::Native(model))
                if transfer
                    && model.state == ConversationModelRequestState::Pending
                    && request.agrees_with(&model) =>
            {
                transaction.execute("UPDATE model_requests SET state='handed_off' WHERE conversation_id=?1 AND request_id=?2 AND state='pending' AND application='refused'",params![id.to_string(),request.request_id]).map_err(failed)?;
            }
            None if !transfer => {}
            _ => return Err(ConversationError::RequestConflict),
        }
        if request.state != ConversationAgentSwitchState::Pending
            || current.organization() != &request.organization_id
            || current.agent() != Some(request.prior_agent)
            || current.model() != &request.prior_model
            || !request.valid_target()
            || request.failure_code.is_some()
            || current.approval_mode() != request.prior_mode
        {
            return Err(ConversationError::RequestConflict);
        }
        if read_switch(&transaction, id, None)?.is_some()
            || model_changes::read_request(&transaction, id, None)?.is_some()
            || read_mode_request(&transaction, id, None)?.is_some()
        {
            return Err(ConversationError::RequestConflict);
        }
        transaction
                .execute(
                    "INSERT INTO agent_switches(conversation_id,request_id,initiator,surface,prior_agent,prior_model,requested_agent,requested_model,state,requested_at_ms,origin,prior_mode,target_mode,prior_provider,prior_context,catalog_provider,catalog_context,requested_provider,requested_context) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'pending',?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
                    params![
                        id.to_string(),
                        request.request_id,
                        request.initiator_principal_id.as_str(),
                        request.initiator_surface_id,
                        request.prior_agent.name(),
                        request.prior_model.as_str(),
                        request.requested_agent.name(),
                        request.requested_model.as_str(),
                        stored_time(request.requested_at_ms)?,
                        request.origin.as_str(),
                        request.prior_mode.as_str(),
                        request.target_mode.as_str(),
                        request.prior_identity.name(),
                        request.prior_identity.context(),
                        request.catalog_identity.name(),
                        request.catalog_identity.context(),
                        request.requested_identity.as_ref().map(ProviderIdentity::name),
                        request.requested_identity.as_ref().map(ProviderIdentity::context),
                    ],
                )
                .map_err(failed)?;
        let saved = read_switch(&transaction, id, Some(&request.request_id))?
            .ok_or(ConversationError::Metadata)?;
        if saved != request {
            return Err(ConversationError::Metadata);
        }
        transaction.commit().map_err(failed)?;
        Ok(saved)
    })
}

pub(super) fn bind_target(
    store: &LocalConversationStore,
    bound: ConversationAgentSwitch,
) -> ConversationFuture<'_, ()> {
    store.run(move |connection| {
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(failed)?;
        let current = selection(&tx, &bound.conversation_id, &bound.request_id)?
            .and_then(SelectionRecord::switch).ok_or(ConversationError::Metadata)?;
        let target = bound.requested_identity.as_ref().ok_or(ConversationError::Metadata)?;
        if current.bind_target(target.clone())? != bound {
            return Err(ConversationError::RequestConflict);
        }
        if current.requested_identity.is_none() {
            let written = tx.execute(
                "UPDATE agent_switches SET requested_provider=?1,requested_context=?2 WHERE conversation_id=?3 AND request_id=?4 AND state='pending' AND requested_provider IS NULL AND requested_context IS NULL",
                params![target.name(),target.context(),bound.conversation_id.to_string(),bound.request_id],
            ).map_err(failed)?;
            if written != 1 {
                return Err(ConversationError::Metadata);
            }
        }
        tx.commit().map_err(failed)
    })
}

pub(super) fn finish<'a>(
    store: &'a LocalConversationStore,
    id: &ConversationId,
    request_id: &str,
    state: ConversationAgentSwitchState,
) -> ConversationFuture<'a, ConversationAgentSwitch> {
    let id = id.clone();
    let request_id = request_id.to_owned();
    let changes = store.changes.clone();
    store.run(move |connection| {
        if state == ConversationAgentSwitchState::Pending {
            return Err(ConversationError::InvalidInput);
        }
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let request = selection(&transaction, &id, &request_id)?
            .and_then(SelectionRecord::switch)
            .ok_or(ConversationError::NotFound)?;
        if request.state != ConversationAgentSwitchState::Pending {
            return if request.state == state {
                Ok(request)
            } else {
                Err(ConversationError::RequestConflict)
            };
        }
        let current = read(&transaction, &id)?.ok_or(ConversationError::NotFound)?;
        if state == ConversationAgentSwitchState::Applied {
            if request.requested_identity.is_none()
                || current.approval_mode() != request.prior_mode
                || current.agent() != Some(request.prior_agent)
                || current.model() != &request.prior_model
            {
                return Err(ConversationError::Metadata);
            }
            let revision = next_revision(&transaction, current.owner(), false)?;
            transaction
                    .execute(
                        "UPDATE conversations SET agent=?1,model=?2,change_revision=?3,approval_mode=?7 WHERE id=?4 AND agent=?5 AND model=?6 AND approval_mode=?8",
                        params![
                            request.requested_agent.name(),
                            request.requested_model.as_str(),
                            revision,
                            id.to_string(),
                            request.prior_agent.name(),
                            request.prior_model.as_str(),
                            request.target_mode.as_str(),
                            request.prior_mode.as_str(),
                        ],
                    )
                    .map_err(failed)?;
        }
        let terminal = match state {
            ConversationAgentSwitchState::Applied => "applied",
            ConversationAgentSwitchState::NotApplied => "not_applied",
            ConversationAgentSwitchState::Pending => unreachable!(),
        };
        transaction
                .execute(
                    "UPDATE agent_switches SET state=?1,failure_code=CASE WHEN ?1='applied' THEN NULL ELSE failure_code END WHERE conversation_id=?2 AND request_id=?3 AND state='pending'",
                    params![terminal, id.to_string(), request_id],
                )
                .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        if state == ConversationAgentSwitchState::Applied {
            changes.publish(current.owner());
        }
        Ok(ConversationAgentSwitch {
            state,
            failure_code: if state == ConversationAgentSwitchState::Applied {
                None
            } else {
                request.failure_code
            },
            ..request
        })
    })
}

pub(super) fn parse_code(
    text: Option<String>,
) -> Result<Option<SessionErrorCode>, ConversationError> {
    text.map(|code| {
        serde_json::from_value(serde_json::Value::String(code))
            .map_err(|_| ConversationError::Metadata)
    })
    .transpose()
}

pub(super) fn selection(
    db: &Connection,
    id: &ConversationId,
    request: &str,
) -> Result<Option<SelectionRecord>, ConversationError> {
    SelectionRecord::resolve(
        model_changes::read_request(db, id, Some(request))?,
        read_switch(db, id, Some(request))?,
    )
}

pub(super) fn note_failure<'a>(
    store: &'a LocalConversationStore,
    id: &ConversationId,
    request: &str,
    code: SessionErrorCode,
) -> ConversationFuture<'a, ()> {
    let id = id.to_string();
    let request = request.to_owned();
    store.run(move |db| {
        let written=db.execute("UPDATE agent_switches SET failure_code=?1 WHERE conversation_id=?2 AND request_id=?3 AND state='pending'",params![code.as_str(),id,request]).map_err(failed)?;
        if written != 1 {
            return Err(ConversationError::Metadata);
        }
        Ok(())
    })
}

pub(super) fn settle_choice<'a>(
    store: &'a LocalConversationStore,
    id: &ConversationId,
    choice: SettledChoice,
) -> ConversationFuture<'a, Conversation> {
    let id = id.clone();
    let changes = store.changes.clone();
    store.run(move |connection| {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let current = read(&transaction, &id)?.ok_or(ConversationError::NotFound)?;
        if current.deletion().is_some() {
            return Err(ConversationError::Deleted);
        }
        let is_pending = read_switch(&transaction, &id, None)?.is_some()
            || model_changes::read_request(&transaction, &id, None)?.is_some()
            || read_mode_request(&transaction, &id, None)?.is_some();
        if is_pending {
            return Err(ConversationError::RequestConflict);
        }
        let settled = current
            .clone()
            .with_agent_selection(choice.agent, choice.model)
            .with_approval_mode(choice.approval_mode);
        if settled == current {
            return Ok(settled);
        }
        let revision = next_revision(&transaction, current.owner(), false)?;
        transaction
            .execute(
                "UPDATE conversations SET agent=?1,model=?2,approval_mode=?3,change_revision=?4 WHERE id=?5",
                params![
                    choice.agent.name(),
                    settled.model().as_str(),
                    choice.approval_mode.as_str(),
                    revision,
                    id.to_string(),
                ],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        changes.publish(current.owner());
        Ok(settled)
    })
}
