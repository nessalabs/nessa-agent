use super::super::ending::parking::ParkWhen;
use super::super::moving::channels::{AgentBrief, AgentPlace};
use super::super::records::SelectionHeld;
use super::super::{
    supervised, ConversationCaller, ConversationService, Halt, LiveConversation, RequestedAgent,
    RequestedConversation, Slot,
};
use crate::application::environment::AgentEnd;
use crate::application::mcp_apps::{McpAppError, McpAppInitiator};
use crate::application::metadata_target::{load_conversation, validate_target};
use crate::application::{ConversationError, StopFailure};
use crate::domain::{Conversation, Creation};
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_engine::handles::ReviewError;
use nessa_auth::domain::Owner;
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct CreationPlace<'a>(&'a AtomicUsize);

impl<'a> CreationPlace<'a> {
    /// Take a place, or refuse when the live conversations and the other
    /// creations' places fill `max`. Called under the `conversations` lock.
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
    /// Persist ownership before opening a provider. Repeating the same UUID never changes its owner.
    ///
    /// `agent` is the agent the conversation runs on for the rest of its life;
    /// `None` takes this server's configured default. It is only consulted for
    /// a conversation that does not exist yet: repeating a UUID reopens the
    /// conversation on record, on the agent it was created with, whatever this
    /// caller asked for.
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

    // The caller retains this service's original admission guard through the
    // complete command, including receipt persistence after provider opening.
    pub(in crate::application::service) async fn create_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
        new_only: bool,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        let service = self.clone();
        // Asked of every creation, not only the ones that build a
        // conversation, and before the record is loaded so neither branch
        // can record a caller nobody validated. A reopen writes this
        // caller's surface and action into its own audit record, so the
        // same context has to be fit to record on both branches.
        let actor = caller.actor()?;
        if service.inner.retirement.get().is_some() {
            return Err(ConversationError::Unavailable);
        }
        let requested_at_ms = service.inner.clock.unix_milliseconds();
        // Serialize create/reopen decisions without holding the live-owner map
        // across repository or audit I/O. Existing ownership is checked before
        // this request can reserve capacity or open a provider.
        let creation_guard = service.inner.records.creation().lock(&id).await;
        if let Some(record) = load_conversation(service.inner.metadata.as_ref(), &id).await? {
            // A deleted conversation is not created again under its
            // identity, whoever asks; only its owner is told why
            // (`a_deleted_conversation_refuses_every_command_on_it`).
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
            // Acknowledge the original creation from its stored creator
            // evidence before attributing this reopen to its caller, and
            // before any provider opening. An unavailable audit sink
            // therefore refuses the reopen instead of leaving an opened
            // conversation with no record of who reopened it.
            service.reconcile_creation_audit(&record).await?;
            if caller.action_id != record.creation().action() {
                // Asked again, and the reopen written, under the creation
                // lock a delete writes its tombstone under: a delete that
                // finished since the check above leaves no reopen
                // recorded after its deletion
                // (`a_reopen_racing_a_delete_is_not_recorded_after_the_deletion`).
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
        // Only now does the agent this caller asked for matter. Checking it
        // before the record above would have refused to reopen somebody's
        // existing Claude conversation because the panel's remembered choice
        // names an agent this server is no longer configured for — a
        // conversation that does not need that agent at all. The same is
        // true of a name no adapter exists for, which is why that one is
        // carried this far instead of being refused where it was parsed.
        let channel = match (&requested.channel, &requested.begun_by) {
            (Some(_), Some(_)) => return Err(ConversationError::InvalidInput),
            (None, Some(app)) => service.newest_project_made_for(&caller, app).await?,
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
        // What the caller left out starts as its channel says. The channel's
        // model is its agent's, so it is the default only on that agent.
        let says = channel.as_ref().filter(|_| requested.begun_by.is_none());
        let defaults = says.map(|channel| channel.defaults());
        let agent_request = match requested.agent {
            Some(RequestedAgent::Known(agent)) => Some(agent),
            Some(RequestedAgent::Unknown) => return Err(ConversationError::InvalidInput),
            None => None,
        };
        let agent = service.agent_to_start(agent_request, says)?;
        let approval_mode = Self::starting_mode(requested.approval_mode, channel.as_ref());
        let model = requested.model.clone().or_else(|| {
            defaults
                .filter(|defaults| defaults.agent == agent)
                .map(|defaults| defaults.model.as_str().to_owned())
        });
        // Only the model it would start on is asked here: the prompt it is
        // told is built when it opens.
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
                if approval_mode == ConversationApprovalMode::Ask && place.place.is_none() {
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
        if let Some(level) = requested.effort.as_ref() {
            let limits = configured.provider.capabilities();
            if !level.starts()
                || !limits
                    .effort_levels()
                    .is_some_and(|levels| levels.contains(level))
            {
                return Err(ConversationError::InvalidInput);
            }
        }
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
        // Past the cap, an idle agent is let go to make room; only when
        // every live agent is at work is the creation refused.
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
        // A governed principal's new conversation is admitted under its
        // gate, held until its record is written: the next create it makes,
        // and a fence, find this one by its record (`principals`). A repeat of a create
        // that already took effect was answered above, from its record.
        let _principal = service.admit_principal(&caller, None).await?;
        let elsewhere = requested.environment.as_deref();
        if new_only
            && elsewhere.is_some_and(|place| place != "here")
            && service.placed_thread(&id)?.is_none()
        {
            return Err(ConversationError::Unavailable);
        }
        // A conversation in a channel is the channel owner's, a group's
        // included, read and written with no owner move in between: a
        // transfer waits, then finds it in the channel and moves it too.
        let steady = service.inner.owner_moves.steady().await;
        let owner = match channel.as_ref() {
            Some(channel) => service.channel_owner_now(channel, &steady).await?,
            None => service.unplaced_owner(&caller, proposed_under)?,
        };
        let proposed = proposed_under(owner)?
            .in_project_made_for(channel.as_ref().and_then(|c| c.made_for_app().cloned()));
        service.refuse_hosted_person_work(&proposed, &caller)?;
        // Decided on the owner just read, before anything is written: a
        // channel moved to someone the caller does not reach takes no row.
        service
            .access()
            .admit(&proposed, &caller)
            .map_err(ConversationError::from)?;
        service.place_in_channel(&id, channel.as_ref()).await?;
        // How its agent talks is fixed now, before it exists.
        service
            .pin_reply_style(&id, &caller, channel.as_ref(), requested.effort.clone())
            .await?;
        let outcome = service.inner.metadata.create(proposed.clone()).await?;
        drop(steady);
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
        // Created acknowledges this exact admitted proposal. Existing alone
        // retains another creator's historical evidence. The regressions are
        // `creation_created_acknowledgement_preserves_the_admitted_origin` and
        // `creation_mislabeled_historical_created_refuses_before_audit_and_recovers`.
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
            // This creation's own place, taken above, is the one its slot
            // fills; without one (its owner was live then and has gone since)
            // it is checked as any other.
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
                    // Audit and admission checks already passed. From this
                    // transfer through publication/start there is no fallible
                    // I/O and no unowned slot can supply this preparation.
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

    /// Acknowledge the original creation from stored creator evidence.
    ///
    /// Caller-requested creation records are idempotent by conversation
    /// identity, so every entry point can reconcile the same evidence before it
    /// opens a provider without inventing a second creation.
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

    /// The conversation live now, for an answer to what its agent holds (a
    /// review). One with no agent live holds nothing to answer, so it is not
    /// opened, which past `limits.liveConversations` could be refused
    /// `conversation_capacity` or park another: the answer is stale.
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

    /// [`Self::resolve`]; with `open` false, only a conversation live now:
    /// one with none is refused `mcp_cancelled`, and not opened. The gateway
    /// retiring is [`Halt::Retired`]; an opening that failed is its own
    /// error, whatever it was. With the agent, the slot it was found in: what
    /// a submission asks whether the agent still takes work ([`Slot::stopping`]).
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

    /// Park the agent used longest ago that could be parked now
    /// (`service/parking.rs`), so one more conversation can open past the
    /// bound on live agents rather than being refused. Nothing of it is
    /// lost: its records and owed work stay, and the next read or message
    /// opens it again on its provider session. An agent at work, followed,
    /// waiting on an app's review, or unable to resume is never parked.
    /// Answers whether one was.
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
            // A submission or read holds this while it uses the agent; one
            // held now is a use. Never waited for: two openings at the bound
            // would each wait for the other's.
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
