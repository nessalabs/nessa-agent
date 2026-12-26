use super::super::{
    lifecycle_view, provider_approval_mode, report_opening_failure, AttachmentOwner,
    ConversationService, LiveConversation, ModelBudget, OpenPreparation, OpeningFailure, Slot,
};
use crate::application::background_tasks::BackgroundTarget;
use crate::application::drive_tools::{checked_source, AdmittedPolicies, DriveToolHook};
use crate::application::environment::{
    issue, open_lease, AgentEnd, LeaseIssueError, LeaseRequest, LiveLease,
};
use crate::application::mcp_apps::McpAppInitiator;
use crate::application::metadata_target::load_conversation;
use crate::application::session_key::conversation_session;
use crate::application::{callers_run, ConversationError, SwitchAuditPhase};
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::leases::{
    AgentWork, EnvironmentRef, LeaseEndCause, SandboxProfile,
};
use nessa_agent_engine::agent_execution::hooks::InvocationHook;
use nessa_agent_engine::agent_execution::sessions::LeaseCommit;
use nessa_agent_engine::handles::{Agent, AgentParts, Phase, StartFault};
use nessa_agent_ports::agent_execution::agents::OwnedLifetime;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::providers::OperationCapabilities;
use nessa_agent_ports::agent_execution::sessions::PostRecordError;
use nessa_conversation_core::ConversationId;
use nessa_projection::{IntoView, Projection};
use nessa_session_view::view::{
    ConversationCapabilities, ConversationRuntime, ConversationSelectionView,
};
use nessa_types::agents::AgentId;
use std::collections::HashSet;
use std::future::pending;
use std::mem;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use tokio::sync::{oneshot, Mutex};
use uuid::Uuid;

/// Ends an opening of a conversation's machine as `end` when dropped, so a
/// task that stops early still ends it (`SetupSteps::end`).
struct SetupEnding {
    steps: Arc<crate::application::SetupSteps>,
    id: ConversationId,
    opening: crate::application::SetupOpening,
    end: crate::application::SetupEnd,
}

impl Drop for SetupEnding {
    fn drop(&mut self) {
        self.steps.end(&self.id, self.opening, self.end);
    }
}

impl ConversationService {
    /// Install the fetch that runs before a serving session is opened.
    /// A second call is ignored; startup installs it once.
    pub fn set_open_preparation(&self, preparation: Arc<dyn OpenPreparation>) {
        let _ = self.inner.creating.before_open.set(preparation);
    }

    pub(in crate::application::service) fn start_slot(
        &self,
        id: ConversationId,
        slot: Arc<Slot>,
        actor: ActionContext,
        owned_preparation: Option<Arc<dyn OwnedLifetime>>,
        // Opened by a chat's creation, for no message yet.
        for_creation: bool,
        switch: Option<super::super::moving::handoffs::SwitchOpening>,
    ) {
        let service = self.clone();
        let owner = slot.clone();
        if !slot.started.swap(true, Ordering::SeqCst) {
            self.inner.live_changes.publish(&id);
            nessa_telemetry::spawn(async move {
                let owes = service.marked(&id).is_some();
                // Getting its machine ready, if it has one, is this
                // opening's; ended with it, below and in the attachment
                // owner.
                let setup_opening = service
                    .inner
                    .setup
                    .get()
                    .map(|steps| (steps.clone(), steps.begin(&id, for_creation)));
                // The pending switch this opening carries on, if it does:
                // settled once the opening has ended (`handoffs`).
                let carried = std::sync::Mutex::new(None);
                let result = owner
                    .value
                    .get_or_init(|| async {
                        let preparation = async {
                            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                                .await
                                .map_err(|cause| OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                })?
                                .ok_or(OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::NotFound,
                                    holds: false,
                                })?;
                            // Asked again here, after this slot was published:
                            // a delete writes its tombstone before it looks for
                            // slots to stop, so a slot it did not see reads the
                            // tombstone now and opens nothing
                            // (`a_create_racing_a_delete_cannot_republish_it`).
                            if record.deletion().is_some() {
                                return Err(OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Deleted,
                                    holds: false,
                                });
                            }
                            service.reconcile_creation_audit(&record).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            // A thread its agent closed stays closed whatever
                            // opens it, a read or a restart's resumption, until
                            // a new message opens it again: this agent is
                            // parked once idle, as the one that closed it was.
                            service.refresh_closing(&id, &owner).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            // A record naming an agent this build has no
                            // adapter for is read, listed, and deletable,
                            // and never opened on some other agent. A
                            // pending switch opens the agent it asked for.
                            let plan = service.opening_plan(&record, switch).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            let agent = plan.agent;
                            let opened_agent = agent;
                            *carried.lock().expect("carried switch") = plan.switch.clone();
                            let mut place = service.agent_brief(&id).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            place.initiator = Some(actor.clone());
                            let mut stops = service.inner.stops.subscribe();
                            let configured = tokio::select! {
                                resolved = service.inner.agents.resolve_for(
                                    agent,
                                    plan.model.as_str(),
                                    plan.approval_mode,
                                    &place,
                                ) => {
                                    resolved.map_err(|cause| OpeningFailure {
                                        pending_diagnostic: None,
                                        cause,
                                        holds: false,
                                    })?
                                }
                                _ = stops.changed() => {
                                    return Err(OpeningFailure {
                                        pending_diagnostic: None,
                                        cause: ConversationError::Unavailable,
                                        holds: false,
                                    });
                                }
                            };
                            let session_id = conversation_session(&id);
                            let storage = service.inner.storage.clone();
                            let clock = service.inner.creating.message_commit_clock.clone();
                            service
                                .run_open_preparation(&id)
                                .await
                                .map_err(|cause| OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                })?;
                            // The stopped agent's last handles may still hold
                            // this history. Wait them out, within the lease
                            // bound, instead of answering Busy once. A stop
                            // ends that wait: the opening must not sit out the
                            // lease and then launch a provider
                            // (`an_opening_waiting_on_a_history_lease_stops_with_the_service`).
                            let opened = tokio::select! {
                                opened = service.while_history_busy(|| {
                                    let storage = storage.clone();
                                    let clock = clock.clone();
                                    let session_id = session_id.clone();
                                    async move {
                                        callers_run::open_session(session_id, storage, clock).await
                                    }
                                }) => opened,
                                _ = stops.changed() => {
                                    return Err(OpeningFailure {
                                        pending_diagnostic: None,
                                        cause: ConversationError::Unavailable,
                                        holds: false,
                                    });
                                }
                            };
                            let mut manager = opened.map_err(|error| {
                                tracing::error!(conversation_id = %id, %error, "conversation storage opening failed");
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Storage(error),
                                    holds: false,
                                }
                            })?;
                            service.bind_shown_artifacts(&id, &manager);
                            // The Agent is given the lease's fence and never
                            // the binding's provider itself: nothing reaches
                            // the agent except under this lease.
                            let identity = configured.provider.identity();
                            let work = AgentWork::new(agent.name(), identity.model_id())
                                .map_err(|_| OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::InvalidInput,
                                    holds: false,
                                })?;
                            // Every conversation runs here; one an earlier
                            // build placed on another machine, or whose
                            // placement cannot be read, opens nowhere.
                            let ownership = match owned_preparation {
                                Some(ref gate) => Some(gate.clone()),
                                None => service.ownership_gate(&id, &actor, Some(owner.acquisition.clone())).await
                                    .map_err(|cause| OpeningFailure { pending_diagnostic: None, cause, holds: false })?,
                            };
                            service.team_session_opened(&id).await;
                            service.stays_for_now(&id).map_err(|cause| OpeningFailure { pending_diagnostic: None, cause, holds: false })?;
                            let environment = service
                                .inner
                                .environment
                                .for_lease(&id, Some(actor.principal_id()))
                                .await
                                .map_err(|cause| OpeningFailure { pending_diagnostic: None, cause, holds: false })?;
                            // Check the same lifetime before the lease is
                            // acquired.
                            if ownership.as_ref().is_some_and(|gate| gate.is_sealed()) {
                                return Err(OpeningFailure { pending_diagnostic: None, cause: ConversationError::Unavailable, holds: false });
                            }
                            let opening = open_lease(
                                environment.as_ref(),
                                LeaseRequest {
                                    work: work.clone(),
                                    sandbox: SandboxProfile::HarnessDefault,
                                    binding: configured.sandbox,
                                },
                                configured.provider.clone(),
                                service.inner.clock.as_ref(),
                            )
                            .await;
                            // Its machine reached, the agent is started there
                            // next: a setup step where a machine was made ready.
                            if opening.refusal.is_none() {
                                if let Some(steps) = service.inner.setup.get() {
                                    steps.starting(&id);
                                }
                            }
                            let lease = Arc::new(LiveLease::new(&opening));
                            owner.acquisition.acquired(lease.clone());
                            if let Some(handoff) = plan.handoff.clone() {
                                manager.expect_handoff(handoff);
                            }
                            let tool_source = checked_source(agent);
                            let workspace = super::super::moving::channels::working_folder(opening.workspace.as_ref(), configured.workspace.as_ref(), place.place.as_ref(), service.inner.workspace.as_ref());
                            service.note_workplace(&id, &opening.terms.environment, workspace.as_ref());
                            let background_target = match &opening.terms.environment {
                                EnvironmentRef::Here => workspace.clone().map(BackgroundTarget::Local),
                                EnvironmentRef::OrgSandbox => Some(BackgroundTarget::Sandbox(id.to_string())),
                                _ => None,
                            };
                            if let (Some(attachments), Some(_), Some(delivery)) = (&service.inner.attachments, &opening.hold, &service.inner.input_files) {
                                if let Some(workspace) = workspace {
                                    let local = matches!(opening.terms.environment, nessa_agent_domain::agent_execution::leases::EnvironmentRef::Here).then(|| delivery.local.clone());
                                    opening.fence.set_input_files(Arc::new(crate::application::ConversationInputFiles::new(
                                        attachments.clone(), service.inner.file_link_audit.clone(), service.inner.clock.clone(), record.organization().clone(), service.inner.storage.clone(), id.clone(), opening.lease.clone(), workspace, local, opening.fence.input_stop(),
                                            service.inner.creating.input_file_slots.clone(),
                                            delivery.timer.clone(),
                                    )));
                                }
                            }
                            let mut hooks: Vec<Arc<dyn InvocationHook>> = Vec::new();
                            // Before anything can run: every call a Drive
                            // grant's turn asks about is checked against its
                            // policy. An agent that does not ask about every
                            // call admits no Drive turn, so it needs no hook.
                            let admitted_policies = Arc::new(AdmittedPolicies::default());
                            if let Some(source) = tool_source {
                                hooks.push(Arc::new(DriveToolHook {
                                    drive: service.inner.drive.clone(),
                                    directory: service.inner.directory.clone(),
                                    conversation: id.to_string(),
                                    admitted: admitted_policies.clone(),
                                    source,
                                    shared: Arc::new(super::super::sharing::shared_use::ServiceSharedCalls::new(
                                        Arc::downgrade(&service.inner),
                                    )),
                                    is_helper: place.is_decision_helper,
                                }));
                            }
                            if let Some(hold) = &opening.hold {
                                hooks.push(Arc::new(super::sandboxes::LeaseTurnHook {
                                    hold: Arc::downgrade(hold),
                                }));
                            }
                            hooks.push(Arc::new(
                                super::super::sending::settled_turns::SettledTurnHook {
                                    service: Arc::downgrade(&service.inner),
                                    conversation: id.clone(),
                                    lease: opening.lease.clone(),
                                },
                            ));
                            let agent = Agent::open(AgentParts {
                                provider: opening.fence.clone(),
                                session: manager,
                                audit: configured.execution_audit.clone(),
                                actor: actor.clone().into(),
                                models: None,
                                hooks,
                                lifetime: ownership,
                            })
                            .await
                            .map_err(|error| OpeningFailure {
                                pending_diagnostic: None,
                                cause: ConversationError::Start(error.why().clone()),
                                holds: false,
                            })?;
                            owner.acquisition.prepared(agent.clone(), actor.clone());
                            service.turns_ended(&id);
                            let (machine_ready, on_ready) = oneshot::channel::<()>();
                            let starting = async {
                                let LeaseCommit { decided, saved } = issue(
                                    agent.session(),
                                    environment.as_ref(),
                                    &opening,
                                    &actor,
                                ).await?;
                                if let Some(refusal) = decided {
                                    if let Err(error) = saved {
                                        tracing::error!(conversation_id = %id, %error, "a refused lease could not be recorded");
                                        agent.session().save_retained_lease_records().await
                                            .map_err(ConversationError::Storage)?;
                                    }
                                    return Err(ConversationError::LeaseRefused(refusal));
                                }
                                saved.map_err(LeaseIssueError::Record)?;
                                if service.shows_only_posts(&id).await? {
                                    show_only_posts(&agent).await?;
                                }
                                if let Some(switch) = &plan.switch {
                                    service.audit_switch(switch, SwitchAuditPhase::Opened).await?;
                                    if agent.settings().approval_mode() != Some(provider_approval_mode(plan.approval_mode))
                                        || identity != switch.catalog_identity
                                    {
                                        return Err(ConversationError::ApprovalModeUncertain);
                                    }
                                    let bound = switch.bind_target(agent.about().agent().clone())?;
                                    service.inner.metadata.bind_switch_target(bound.clone()).await?;
                                    service.audit_switch(&bound, SwitchAuditPhase::Verified).await?;
                                }
                                let starting = agent.start_after(async move {
                                    if on_ready.await.is_err() {
                                        pending().await
                                    }
                                });
                                if agent.state().phase() == Phase::Starting {
                                    return Ok(starting);
                                }
                                let refused = starting.await.err();
                                let why = refused.map_or(StartFault::Closed, |error| error.why().clone());
                                Err(ConversationError::Start(why))
                            }.await.map_err(|cause| OpeningFailure {
                                pending_diagnostic: None,
                                cause,
                                holds: false,
                            })?;
                            owner.acquisition.start_sdk_attachment();
                            let snapshot = agent.session().snapshot().await;
                            let operation_capabilities = *agent.about().operations();
                            let capabilities = ConversationCapabilities {
                                queue: true,
                                steer: true,
                                resume: operation_capabilities.session_resume(),
                                permissions: agent.about().model_limits().features().tool_use(),
                                // Until the agent answers, the view admits what a
                                // send admits: unknown is not no.
                                image_input: service
                                    .takes_images(&agent, opened_agent, operation_capabilities)
                                    != Some(false),
                                agent_features: operation_capabilities.into_view(),
                            };
                            let mut projection =
                                Projection::new(id.to_string(), capabilities, snapshot.as_ref())
                                    .with_tool_uis(service.inner.tool_uis.clone());
                            projection.selection(ConversationSelectionView {
                                agent: plan.agent,
                                model: plan.model.as_str().into(),
                                approval_mode: plan.approval_mode,
                            });
                            projection.lifecycle(lifecycle_view(&agent));
                            // Where its agent works, said in its view.
                            if let Some(workspace) = super::super::moving::channels::working_folder(
                                opening.workspace.as_ref(),
                                configured.workspace.as_ref(),
                                place.place.as_ref(),
                                service.inner.workspace.as_ref(),
                            ) {
                                let identity = configured.provider.identity();
                                projection.runtime(ConversationRuntime {
                                    model: identity.model_id().into(),
                                    provider: identity.name().into(),
                                    workspace: workspace.clone(),
                                });
                            }
                            let app_reviews = service.apps_of(&id);
                            // Every opening is ended before the next begins,
                            // so this drops nothing (a close then a reopening
                            // records the close's drop alone:
                            // `c15_the_openings_end_drops_every_context_unsent`);
                            // should one not be, what it held is dropped by
                            // the system, and reported
                            // (`c14_c15_contexts_are_dropped_with_their_mount_the_openings_end_a_new_opening_and_a_delete`).
                            let app_epoch = app_reviews.begin();
                            let attachment = agent.clone();
                            let attachment_id = id.clone();
                            let attachment_service = service.clone();
                            let readiness = configured.readiness.clone();
                            let attachment_failure = Arc::new(OnceLock::new());
                            let failure = attachment_failure.clone();
                            let attachment_switch = plan.switch.clone();
                            let setup_ending = setup_opening.clone().map(|(steps, opening)| SetupEnding {
                                steps,
                                id: id.clone(),
                                opening,
                                end: crate::application::SetupEnd::Failed,
                            });
                            let owner = nessa_telemetry::spawn(async move {
                                // However this task ends, an opening of the
                                // machine under way ends with it: ready only
                                // once the agent attached.
                                let mut setup_ending = setup_ending;
                                tokio::pin!(starting);
                                let ready = async {
                                    if let Some(readiness) = readiness {
                                        readiness.wait().await;
                                    }
                                };
                                let ended = tokio::select! {
                                    biased;
                                    started = &mut starting => Some(started),
                                    _ = stops.changed() => return,
                                    () = ready => None,
                                };
                                let started = match ended {
                                    Some(started) => started,
                                    None if attachment_service.inner.retirement.get().is_some() => return,
                                    None => {
                                        let _ = machine_ready.send(());
                                        starting.await
                                    }
                                };
                                let failed = started
                                    .err()
                                    .map(|error| error.why().clone())
                                    .filter(|why| why != &StartFault::Closed);
                                if let Some(error) = failed {
                                    report_opening_failure(&attachment_id, &error);
                                    let persisted = match attachment_switch {
                                        Some(switch) => attachment_service
                                            .note_switch_failure(&switch, &ConversationError::Start(error.clone()))
                                            .await
                                            .is_ok(),
                                        None => true,
                                    };
                                    let _ = failure.set((error, persisted));
                                } else if attachment.state().phase() == Phase::Ready {
                                    if let Some(ending) = setup_ending.as_mut() {
                                        ending.end = crate::application::SetupEnd::Ready;
                                    }
                                }
                                drop(setup_ending);
                                // Attached or failed: the view's lifecycle
                                // and capabilities follow the agent's.
                                attachment_service
                                    .inner
                                    .live_changes
                                    .publish(&attachment_id);
                            });
                            let live = Arc::new(LiveConversation {
                                background_target,
                                model_budget: Mutex::new(ModelBudget {
                                    identity: agent.about().agent().clone(),
                                    reserved_output_tokens: configured.reserved_output_tokens,
                                }),
                                agent,
                                lease,
                                projection: Mutex::new(projection),
                                watched: Mutex::new(HashSet::new()),
                                attachment_owner: Mutex::new(AttachmentOwner::Running(owner)),
                                attachment_failure,
                                app_reviews,
                                app_epoch,
                                tool_source,
                                admitted_policies,
                                unsettled_raise: super::super::reviewing::raised_access::UnsettledRaise::default(),
                                opened_agent,
                            });
                            Ok(live)
                        };
                        let mut result = match AssertUnwindSafe(preparation).catch_unwind().await {
                            Ok(result) => result,
                            Err(payload) => {
                                mem::forget(payload);
                                Err(OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Unavailable,
                                    holds: !owner.acquisition.has_prepared(),
                                })
                            }
                        };
                        if let Err(failure) = &mut result {
                            let switch = carried.lock().expect("carried switch").clone();
                            if let Some(switch) = switch {
                                if service.note_switch_failure(&switch, &failure.cause).await.is_err() {
                                    failure.pending_diagnostic = Some(Box::new(switch));
                                }
                            }
                        }
                        match &result {
                            Ok(_) => { owner.acquisition.transferred(); owner.acquisition.complete(true, service.inner.deletion_budgets.stop).await; }
                            Err(failure) => {
                                // Nothing was started: an opening of its
                                // machine under way ends with it.
                                if let Some((steps, opening)) = &setup_opening {
                                    steps.end(&id, *opening, crate::application::SetupEnd::Failed);
                                }
                                owner.acquisition.complete(failure.holds, service.inner.deletion_budgets.stop).await
                            }
                        }
                        result
                    })
                    .await;
                // A switch this opening carried is settled once it has
                // ended: attached, or failed, its history decides.
                let switch = carried.lock().expect("carried switch").take();
                if let Some(switch) = switch {
                    let persisted = match result {
                        Ok(live) => {
                            live.join_attachment_owner().await.is_ok()
                                && live.diagnostic_persisted()
                        }
                        Err(failure) => failure.pending_diagnostic.is_none(),
                    };
                    match service.settle_if_saved(&id, &switch).await {
                        Ok(Some(_)) => {}
                        Ok(None) if !persisted => {
                            tracing::warn!(conversation_id=%id,"switch diagnostic could not be persisted");
                        }
                        Ok(None) => {
                            // Not saved: settled once the requested agent is
                            // stopped, which waits for this opening to be ready.
                            let service = service.clone();
                            let id = id.clone();
                            let actor = actor.clone();
                            nessa_telemetry::spawn(async move {
                                if let Err(error) =
                                    service.settle_switch(&id, &switch, &actor, None).await
                                {
                                    tracing::warn!(conversation_id = %id, %error, "an agent switch could not be settled; the next opening carries it on");
                                }
                            });
                        }
                        Err(error) => {
                            tracing::warn!(conversation_id = %id, %error, "an agent switch could not be settled; the next opening carries it on");
                        }
                    }
                }
                owner.ready.notify_waiters();
                service.inner.live_changes.publish(&id);
                if owner.failed_opening_released() {
                    let mut owners = service.inner.conversations.lock().await;
                    if owners
                        .get(&id)
                        .is_some_and(|known| Arc::ptr_eq(known, &owner))
                    {
                        owners.remove(&id);
                    }
                }
                // Opened or not, a view's lifecycle says so now.
                service.inner.live_changes.publish(&id);
                if let Ok(live) = result {
                    if let Some(ends) = live.lease.ends() {
                        service.stop_when_environment_ends(
                            id.clone(),
                            Arc::downgrade(&owner),
                            ends,
                        );
                    }
                    // A conversation a restart left with unfinished turns
                    // carries them on as soon as it is open again. The slot
                    // is let go first: the resume waits for the submission
                    // lock, and a close and a reopening ahead of it there
                    // must find this agent's history free, not held by a
                    // slot only this task still keeps
                    // (`a_read_behind_a_close_of_an_opening_agent_opens_it_again`).
                    let live = live.clone();
                    drop(owner);
                    if owes {
                        service.resume_owed(&id, live).await;
                    } else {
                        service.save_known_endings(&id, &live).await;
                    }
                }
            });
        }
    }

    /// Stop the opening `slot` holds once its environment can no longer run
    /// anything for its lease: its SSH connection lost (row L10), the
    /// environment ending it past the duration it granted (row I7), or a
    /// paired environment's credential revoked while it runs (row I8). The
    /// lease ends for that cause, the system's stop and never a person's,
    /// recorded first like any other end; its End is still asked, and the
    /// environment answers it with what its own end took. There is no
    /// reconnect budget: a connection lost is the lease lost. Nothing is
    /// stopped once the slot is let go, stopping, or holds another opening;
    /// `ends` also resolves when the lease ends, so this never outlives the
    /// opening.
    fn stop_when_environment_ends(
        &self,
        id: ConversationId,
        slot: std::sync::Weak<Slot>,
        ends: crate::application::EnvironmentFuture<'static, LeaseEndCause>,
    ) {
        let service = self.clone();
        tokio::spawn(async move {
            let cause = ends.await;
            let Some(slot) = slot.upgrade() else {
                return;
            };
            let current = service.inner.conversations.lock().await.get(&id).cloned();
            if !current.is_some_and(|current| Arc::ptr_eq(&current, &slot))
                || slot.stopping.load(Ordering::SeqCst)
            {
                return;
            }
            let (operation, prefix) = match cause {
                LeaseEndCause::Expired => ("environment_expired", "expired"),
                LeaseEndCause::Revoked => ("environment_revoked", "revoked"),
                LeaseEndCause::Stopped => ("environment_drained", "drained"),
                _ => ("environment_lost", "lost"),
            };
            let Ok(actor) =
                ActionContext::new("gateway", operation, format!("{prefix}-{}", Uuid::new_v4()))
            else {
                return;
            };
            tracing::warn!(conversation_id = %id, ?cause, "the environment ended this conversation's lease; stopping it");
            if let Err(stop) = service
                .stop_and_release(
                    &id,
                    slot,
                    &actor,
                    &McpAppInitiator::System,
                    cause,
                    AgentEnd::Close,
                )
                .await
            {
                tracing::warn!(conversation_id = %id, ?stop, "an environment-ended lease's stop did not confirm cleanup");
            }
        });
    }

    pub(in crate::application::service) async fn wait_for_slot(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        loop {
            let ready = slot.ready.notified();
            tokio::pin!(ready);
            ready.as_mut().enable();
            if let Some(result) = slot.value.get() {
                let response = result
                    .as_ref()
                    .cloned()
                    .map_err(|failure| failure.cause.clone());
                if slot.failed_opening_released() {
                    let mut owners = self.inner.conversations.lock().await;
                    if owners
                        .get(id)
                        .is_some_and(|known| Arc::ptr_eq(known, &slot))
                    {
                        owners.remove(id);
                    }
                }
                return response;
            }
            ready.await;
        }
    }

    /// Fetch a deferred restored conversation without starting an agent.
    ///
    /// A missing catalogue row and a tombstone are left alone. Importing after
    /// a finished delete would keep history nothing erases again.
    pub(in crate::application::service) async fn prepare_restored_history(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if self.inner.creating.before_open.get().is_none() {
            return Ok(());
        }
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(());
        };
        if record.deletion().is_some() {
            return Ok(());
        }
        self.run_open_preparation(id).await
    }

    pub(crate) async fn run_open_preparation(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(prepare) = self.inner.creating.before_open.get() else {
            return Ok(());
        };
        let conversation_id = id.to_string();
        let prepare = Arc::clone(prepare);
        nessa_telemetry::blocking(move || prepare.prepare(&conversation_id))
            .await
            .map_err(|_| ConversationError::Unavailable)?
    }

    /// Whether a message to this agent may carry images, or `None` while that
    /// is not known. Three facts must agree: this gateway keeps uploads, the
    /// selected model is offered images, which it is only with recorded image
    /// limits, and the connected agent agreed to receive them. An agent that
    /// advertises images in front of a model that is offered none takes none.
    pub(in crate::application::service) fn takes_images(
        &self,
        agent: &Agent,
        opened: AgentId,
        operation_capabilities: OperationCapabilities,
    ) -> Option<bool> {
        let capabilities = agent.about().model_limits().clone();
        if !self.inner.attachments.as_ref().is_some_and(|attachments| {
            attachments.offers_images(opened, capabilities.model().model_id())
        }) || !capabilities.features().input().image()
        {
            return Some(false);
        }
        operation_capabilities
            .negotiated()
            .then_some(operation_capabilities.image_input())
    }
}

async fn show_only_posts(agent: &Agent) -> Result<(), ConversationError> {
    match agent.session().show_only_posts().await {
        Ok(_) => Ok(()),
        Err(PostRecordError::Storage(error)) => Err(ConversationError::Storage(error)),
        Err(_) => Err(ConversationError::Unavailable),
    }
}
