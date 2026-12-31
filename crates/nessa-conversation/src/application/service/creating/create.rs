use super::super::ending::parking::ParkWhen;
use super::super::moving::channels::{AgentBrief, AgentPlace};
use super::super::records::SelectionHeld;
use super::super::{
    supervised, ConversationCaller, ConversationService, Halt, LiveConversation, RequestedAgent,
    RequestedConversation, Slot,
};
use super::other_machines::PlaceOfChat;
use crate::application::environment::AgentEnd;
use crate::application::mcp_apps::{McpAppError, McpAppInitiator};
use crate::application::metadata_target::{load_conversation, validate_target};
use crate::application::{ConversationError, SavedStartProblem, StopFailure};
use crate::domain::{Conversation, Creation};
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_engine::handles::ReviewError;
use nessa_auth_ports::domain::Owner;
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct CreationPlace<'a>(&'a AtomicUsize);

impl<'a> CreationPlace<'a> {
    fn take(creating: &'a AtomicUsize, live: usize, max: usize) -> Result<Self, ConversationError> {
        if live + creating.load(Ordering::SeqCst) >= max {
            return Err(ConversationError::Capacity);
        }
        creating.fetch_add(1, Ordering::SeqCst);
        Ok(Self(creating))
    }
}

impl Drop for CreationPlace<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ConversationService {
    pub async fn create(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            service
                .create_admitted(id, caller, requested, false)
                .await
                .map(|_| ())
        })
        .await
    }

    pub(in crate::application::service) async fn create_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
        new_only: bool,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        let service = self.clone();
        let actor = caller.actor()?;
        if service.inner.retirement.get().is_some() {
            return Err(ConversationError::Unavailable);
        }
        let requested_at_ms = service.inner.clock.unix_milliseconds();
        let creation_guard = service.inner.records.creation().lock(&id).await;
        if let Some(record) = load_conversation(service.inner.metadata.as_ref(), &id).await? {
            service.access().admit(&record, &caller).map_err(|cause| {
                if new_only {
                    ConversationError::ChildCreationRefused(Box::new(cause.into()))
                } else {
                    ConversationError::from(cause)
                }
            })?;
            if new_only {
                return Err(ConversationError::ChildCreationRefused(Box::new(
                    ConversationError::RequestConflict,
                )));
            }
            drop(creation_guard);
            service.reconcile_creation_audit(&record).await?;
            if caller.action_id != record.creation().action() {
                let _creation = service.inner.records.creation().lock(&id).await;
                let current = load_conversation(service.inner.metadata.as_ref(), &id)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                service.access().admit(&current, &caller)?;
                service
                    .inner
                    .creating
                    .creation_audit
                    .record(crate::application::ConversationCreationAuditRecord {
                        conversation_id: record.id().clone(),
                        owner: record.owner().clone(),
                        before: crate::application::ConversationOwnershipState::Owned,
                        after: crate::application::ConversationOwnershipState::Owned,
                        cause: crate::application::ConversationCreationCause::IdempotentReopen,
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        correlation_id: caller.action_id.clone(),
                        requested_at_ms,
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
            }
            return service.resolve(&id, &caller).await;
        }
        let channel = match (&requested.channel, &requested.begun_by) {
            (Some(_), Some(_)) => return Err(ConversationError::InvalidInput),
            (None, Some(app)) => service.project_of_app(&caller, app).await?,
            (channel, None) => {
                service
                    .channel_for_creation(&caller, channel.as_ref())
                    .await?
            }
        };
        if let Some(asked) = requested.environment.as_deref() {
            if requested.fork || (!new_only && channel.is_some()) {
                return Err(ConversationError::InvalidInput);
            }
            if asked != "here" && !new_only {
                return Err(ConversationError::EnvironmentNotConfigured);
            }
        }
        if requested.base.is_some() && (requested.fork || new_only) {
            return Err(ConversationError::InvalidInput);
        }
        let says = channel.as_ref().filter(|_| requested.begun_by.is_none());
        let defaults = says.map(|channel| channel.defaults());
        let chosen = match requested.starts_with.as_ref() {
            Some(_) if requested.fork || new_only => return Err(ConversationError::InvalidInput),
            Some(asked) => Some(service.chosen_start(&caller, asked).await?),
            None => None,
        };
        let agent_request = match requested.agent {
            Some(RequestedAgent::Known(agent)) => Some(agent),
            Some(RequestedAgent::Unknown) => return Err(ConversationError::InvalidInput),
            None => chosen.as_ref().and_then(|chosen| chosen.agent),
        };
        let agent = service.agent_to_start(agent_request, says)?;
        let approval_mode = Self::starting_mode(requested.approval_mode, channel.as_ref());
        let its_own = chosen
            .as_ref()
            .filter(|chosen| chosen.agent.is_none_or(|its| its == agent));
        let inherited = its_own.and_then(|chosen| chosen.effort.clone());
        let model = requested.model.clone();
        let model = model.or_else(|| its_own.and_then(|chosen| chosen.model.clone()));
        let model = model.or_else(|| {
            defaults
                .filter(|defaults| defaults.agent == agent)
                .map(|defaults| defaults.model.as_str().to_owned())
        });
        let saved = chosen.as_ref().map(|chosen| chosen.start.clone());
        let place = AgentBrief {
            place: channel.as_ref().map(AgentPlace::of),
            job: None,
            style: None,
            account: None,
            initiator: caller.actor().ok(),
            conversation: Some(id.clone()),
            is_decision_helper: false,
            team: channel
                .as_ref()
                .is_some_and(|channel| service.profiles_govern(channel.owner())),
            steps: None,
            effort: None,
            saved: service.told(saved.clone()).await?,
        };
        let configured = match model.as_deref() {
            Some(model) => {
                service
                    .inner
                    .agents
                    .resolve_for(agent, model, approval_mode, &place)
                    .await?
            }
            None => {
                let default = service.inner.agents.resolve(agent).await?;
                if approval_mode == ConversationApprovalMode::Ask
                    && place.place.is_none()
                    && place.saved.is_none()
                {
                    default
                } else {
                    service
                        .inner
                        .agents
                        .resolve_for(
                            agent,
                            default.provider.identity().model_id(),
                            approval_mode,
                            &place,
                        )
                        .await?
                }
            }
        };
        let limits = configured.provider.capabilities();
        let runs = |level: &EffortLevel| {
            let levels = limits.effort_levels();
            level.starts() && levels.is_some_and(|levels| levels.contains(level))
        };
        let effort = match (requested.effort.clone(), inherited) {
            (Some(level), _) if !runs(&level) => return Err(ConversationError::InvalidInput),
            (Some(level), _) => Some(level),
            (None, Some(level)) if runs(&level) => Some(level),
            (None, Some(_)) if requested.model.is_none() => {
                return Err(ConversationError::SavedStart(SavedStartProblem::NotUsable))
            }
            (None, _) => None,
        };
        let selected_model = configured.provider.identity();
        let proposed_under = |owner: Owner| {
            Ok::<_, ConversationError>(Conversation::new(
                id.clone(),
                Creation::new(
                    owner,
                    caller.principal_id.clone(),
                    caller.surface_id.clone(),
                    caller.action_id.clone(),
                    requested_at_ms,
                )
                .map_err(|_| ConversationError::InvalidInput)?,
                agent,
                ConversationModelId::new(selected_model.model_id())
                    .map_err(|_| ConversationError::InvalidInput)?,
                approval_mode,
            ))
        };
        let place = loop {
            let owners = service.inner.conversations.lock().await;
            if service.inner.retirement.get().is_some() {
                return Err(ConversationError::Unavailable);
            }
            if owners.contains_key(&id) {
                break None;
            }
            match CreationPlace::take(
                &service.inner.creating.creating,
                owners.len(),
                service.inner.limits.max_conversations,
            ) {
                Ok(place) => break Some(place),
                Err(ConversationError::Capacity) => {
                    drop(owners);
                    if !service.make_room(&id).await {
                        return Err(ConversationError::Capacity);
                    }
                }
                Err(error) => return Err(error),
            }
        };
        let _principal = service.admit_principal(&caller, None).await?;
        let elsewhere = requested.environment.as_deref();
        if new_only
            && elsewhere.is_some_and(|place| place != "here")
            && service.placed_thread(&id)?.is_none()
        {
            return Err(ConversationError::Unavailable);
        }
        let admitted = async || {
            let steady = service.inner.owner_moves.steady().await;
            let owner = match channel.as_ref() {
                Some(channel) => service.channel_owner_now(channel, &steady).await?,
                None => service.unplaced_owner(&caller, proposed_under)?,
            };
            let proposed = proposed_under(owner)?
                .in_project_made_for(channel.as_ref().and_then(|c| c.made_for_app().cloned()))
                .beside(requested.side_of.clone());
            service.refuse_hosted_person_work(&proposed, &caller)?;
            service
                .access()
                .admit(&proposed, &caller)
                .map_err(ConversationError::from)?;
            Ok::<_, ConversationError>((proposed, steady))
        };
        let base = requested.base.clone();
        if !requested.is_placed && (base.is_some() || service.has_own_copy(&id)?) {
            drop(admitted().await?);
            let ask = PlaceOfChat {
                base,
                channel: channel.as_ref(),
                started_by: None,
                about: requested.about.clone(),
            };
            service.start_from(&id, ask, &caller).await?;
        }
        let (proposed, steady) = admitted().await?;
        let beside = match &requested.side_of {
            Some(source) => Some(service.hold_beside(source, &caller).await?),
            None => None,
        };
        service.place_in_channel(&id, channel.as_ref()).await?;
        service
            .pin_reply_style(&id, &caller, channel.as_ref(), effort, saved)
            .await?;
        let outcome = service.inner.metadata.create(proposed.clone()).await?;
        drop(steady);
        drop(beside);
        let record = &outcome.conversation;
        validate_target(&id, record)?;
        service.access().admit(record, &caller).map_err(|cause| {
            if new_only
                && outcome.disposition
                    == crate::application::ConversationCreationDisposition::Existing
            {
                ConversationError::ChildCreationRefused(Box::new(cause.into()))
            } else {
                ConversationError::from(cause)
            }
        })?;
        if new_only
            && outcome.disposition == crate::application::ConversationCreationDisposition::Existing
        {
            return Err(ConversationError::ChildCreationRefused(Box::new(
                ConversationError::RequestConflict,
            )));
        }
        if outcome.disposition == crate::application::ConversationCreationDisposition::Created
            && record != &proposed
        {
            return Err(ConversationError::Metadata);
        }
        let record = &outcome.conversation;
        service.reconcile_creation_audit(record).await?;
        if outcome.disposition == crate::application::ConversationCreationDisposition::Existing
            && caller.action_id != record.creation().action()
        {
            service
                .inner
                .creating
                .creation_audit
                .record(crate::application::ConversationCreationAuditRecord {
                    conversation_id: record.id().clone(),
                    owner: record.owner().clone(),
                    before: crate::application::ConversationOwnershipState::Owned,
                    after: crate::application::ConversationOwnershipState::Owned,
                    cause: crate::application::ConversationCreationCause::IdempotentReopen,
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    correlation_id: caller.action_id.clone(),
                    requested_at_ms,
                    observed_at_ms: service.inner.clock.unix_milliseconds(),
                })
                .await
                .map_err(|_| ConversationError::Audit)?;
        }
        let slot = loop {
            let mut owners = service.inner.conversations.lock().await;
            if service.inner.retirement.get().is_some() {
                return Err(ConversationError::Unavailable);
            }
            if place.is_none()
                && !owners.contains_key(&id)
                && owners.len() + service.inner.creating.creating.load(Ordering::SeqCst)
                    >= service.inner.limits.max_conversations
            {
                drop(owners);
                if !service.make_room(&id).await {
                    return Err(ConversationError::Capacity);
                }
                continue;
            }
            let slot = match owners.entry(id.clone()) {
                std::collections::hash_map::Entry::Occupied(_) if new_only => {
                    return Err(ConversationError::ChildCreationRefused(Box::new(
                        ConversationError::RequestConflict,
                    )));
                }
                std::collections::hash_map::Entry::Occupied(entry) => entry.get().clone(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let slot = Arc::new(Slot::new(self.inner.clock.unix_milliseconds()));
                    let owned_preparation = if new_only {
                        service
                            .claim_owned_preparation(&id, &actor, slot.clone())
                            .await?
                    } else {
                        None
                    };
                    entry.insert(slot.clone());
                    service.start_slot(
                        id.clone(),
                        slot.clone(),
                        actor.clone(),
                        owned_preparation,
                        true,
                        None,
                    );
                    slot
                }
            };
            slot.touch(service.inner.clock.unix_milliseconds());
            drop(place);
            break slot;
        };
        drop(creation_guard);
        service.wait_for_slot(&id, slot).await
    }

    pub(in crate::application::service) async fn reconcile_creation_audit(
        &self,
        record: &Conversation,
    ) -> Result<(), ConversationError> {
        self.inner
            .creating
            .creation_audit
            .record(crate::application::ConversationCreationAuditRecord {
                conversation_id: record.id().clone(),
                owner: record.creation().owner().clone(),
                before: crate::application::ConversationOwnershipState::Absent,
                after: crate::application::ConversationOwnershipState::Owned,
                cause: crate::application::ConversationCreationCause::CallerRequested,
                initiator_principal_id: record.creation().creator().clone(),
                initiator_surface_id: record.creation().surface().to_owned(),
                correlation_id: record.creation().action().to_owned(),
                requested_at_ms: record.creation().requested_at_ms(),
                observed_at_ms: self.inner.clock.unix_milliseconds(),
            })
            .await
            .map_err(|_| ConversationError::Audit)
    }

    pub(in crate::application::service) async fn resolve(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        Ok(self
            .resolve_opening(id, caller, true)
            .await
            .map(|(_, live)| live)?)
    }

    pub(in crate::application::service) async fn resolve_holding_reviews(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        if self.inner.metadata.pending_mode_change(id).await?.is_some()
            || self
                .inner
                .metadata
                .pending_model_change(id)
                .await?
                .is_some()
        {
            return self
                .live_now(id, caller)
                .await?
                .ok_or_else(|| ConversationError::Review(ReviewError::NotWaiting));
        }
        match self.resolve_opening(id, caller, false).await {
            Ok((_, live)) => Ok(live),
            Err(Halt::Failed(ConversationError::McpApp(McpAppError::Cancelled))) => {
                Err(ConversationError::Review(ReviewError::NotWaiting))
            }
            Err(halt) => Err(halt.into()),
        }
    }

    pub(in crate::application::service) async fn resolve_opening(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        open: bool,
    ) -> Result<(Arc<Slot>, Arc<LiveConversation>), Halt> {
        if self.inner.metadata.pending_mode_change(id).await?.is_some() {
            return Err(ConversationError::ApprovalModeUncertain.into());
        }
        self.resolve_unchecked_opening(id, caller, open, None).await
    }

    pub(in crate::application::service) async fn resolve_unchecked(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        Ok(self
            .resolve_unchecked_opening(id, caller, true, None)
            .await
            .map(|(_, live)| live)?)
    }

    pub(in crate::application::service) async fn resolve_unchecked_opening(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        open: bool,
        switch: Option<super::super::moving::handoffs::SwitchOpening>,
    ) -> Result<(Arc<Slot>, Arc<LiveConversation>), Halt> {
        let actor = match &switch {
            Some(authorization) => authorization.actor()?,
            None => caller.actor()?,
        };
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access()
            .admit(&record, caller)
            .map_err(ConversationError::from)?;
        let slot = loop {
            let mut owners = self.inner.conversations.lock().await;
            if self.inner.retirement.get().is_some() {
                return Err(Halt::Retired);
            }
            let slot = if let Some(slot) = owners.get(id) {
                if open
                    && matches!(slot.value.get(), Some(Err(_)))
                    && slot.acquisition.has_prepared()
                {
                    let failed = slot.clone();
                    drop(owners);
                    self.stop_and_release(
                        id,
                        failed,
                        &actor,
                        &McpAppInitiator::System,
                        LeaseEndCause::Closed,
                        AgentEnd::Close,
                    )
                    .await
                    .map_err(|stop| match stop {
                        StopFailure::Failed(error) => ConversationError::AgentKept(error),
                        StopFailure::OverBudget => ConversationError::Unavailable,
                    })?;
                    continue;
                }
                slot.clone()
            } else if !open {
                return Err(ConversationError::McpApp(McpAppError::Cancelled).into());
            } else {
                if switch.is_none()
                    && self
                        .inner
                        .metadata
                        .pending_agent_switch(id)
                        .await?
                        .is_some()
                {
                    return Err(ConversationError::RequestConflict.into());
                }
                if owners.len() + self.inner.creating.creating.load(Ordering::SeqCst)
                    >= self.inner.limits.max_conversations
                {
                    drop(owners);
                    if !self.make_room(id).await {
                        return Err(ConversationError::Capacity.into());
                    }
                    continue;
                }
                let slot = Arc::new(Slot::new(self.inner.clock.unix_milliseconds()));
                owners.insert(id.clone(), slot.clone());
                self.start_slot(id.clone(), slot.clone(), actor.clone(), None, false, switch);
                slot
            };
            slot.touch(self.inner.clock.unix_milliseconds());
            break slot;
        };
        let live = self.wait_for_slot(id, slot.clone()).await?;
        Ok((slot, live))
    }

    pub(in crate::application::service) async fn make_room(&self, keep: &ConversationId) -> bool {
        let mut owners: Vec<(u64, ConversationId, Arc<Slot>)> = self
            .inner
            .conversations
            .lock()
            .await
            .iter()
            .filter(|(id, slot)| *id != keep && !slot.stopping.load(Ordering::SeqCst))
            .map(|(id, slot)| {
                (
                    slot.touched.load(Ordering::SeqCst),
                    id.clone(),
                    slot.clone(),
                )
            })
            .collect();
        owners.sort_by_key(|(touched, _, _)| *touched);
        for (touched, id, slot) in owners {
            let Some(submissions) = self.inner.records.mode_changes().try_lock(&id) else {
                continue;
            };
            if self
                .park_held(
                    &id,
                    slot,
                    ParkWhen::UnusedSince(touched),
                    SelectionHeld::of_guard(&submissions),
                )
                .await
            {
                return true;
            }
        }
        false
    }
}
