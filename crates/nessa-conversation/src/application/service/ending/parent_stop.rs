//! Exact recursive turn Stop policy, using only the existing command ledger.
//!
//! | Order | Durable fact / effect |
//! |---|---|
//! | admission held | check root and capture graph descendants / exact queued + active turns |
//! | admission held | Accepted child Stops, then root Accepted binding their ordered digest |
//! | release admission | supervised exact Stops, preserving each target's existing authorization |
//! | retry/restart | verify the root digest and reuse the original captured bindings |
//!
//! A partial selection with no root marker never authorizes effects. Attempted
//! mutations keep the SDK's uncertainty contract; a lost ACK is not cancelled
//! again. No lifetime is sealed and no second graph or progress ledger is added.

use super::super::sending::mutation::{ensure_live, stop_binding, StopTarget};
use super::super::{
    conversation_session, ConversationCaller, ConversationError, ConversationId,
    ConversationService, LiveConversation,
};
use crate::timer::clock;
use nessa_agent_domain::agent_execution::subagents::{
    LifetimeState, OwnershipSnapshot, MAX_READ_PAGE,
};
use nessa_agent_engine::agent_execution::agents::OwedTurn;
use nessa_agent_engine::agent_execution::commands::MutationCoordinator;
use nessa_agent_ports::agent_execution::agents::owed_turn_ids;
use nessa_agent_ports::agent_execution::commands::{
    CreationStorage, CreationStorageError, CreationTaskFault, MutationBinding, MutationFailure,
    MutationOperation, MutationOutcome, MutationPlan, MutationReceipt, MutationStage,
    MutationTarget,
};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_auth::domain::PrincipalId;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
type Failure = MutationFailure<ConversationError>;
struct Selection {
    root: MutationBinding,
    children: Vec<MutationBinding>,
}
fn is_root_turn(root: &MutationBinding, target: &str, turn: &str) -> bool {
    root.target().as_str() == target && root.turn_id().as_str() == turn
}
fn unavailable() -> Failure {
    MutationFailure::Target(ConversationError::Unavailable)
}
fn prefix(root: &MutationBinding) -> String {
    let bytes = serde_json::to_vec(&(
        root.actor().principal_id(),
        root.actor().surface_id(),
        root.actor().request_id(),
        root.target().as_str(),
        root.turn_id().as_str(),
    ))
    .expect("strings serialize");
    format!("parent-stop-{:x}-", Sha256::digest(bytes))
}
fn plan_binding(
    root: &MutationBinding,
    children: &[MutationBinding],
) -> Result<MutationBinding, Failure> {
    let mut hash = Sha256::new();
    hash.update(b"nessa.gateway.parent-stop\0");
    hash.update(root.fingerprint());
    for child in children {
        hash.update(
            serde_json::to_vec(&(
                child.actor().principal_id(),
                child.actor().surface_id(),
                child.actor().request_id(),
                child.target().as_str(),
                child.turn_id().as_str(),
                child.fingerprint(),
            ))
            .expect("bindings serialize"),
        );
    }
    MutationBinding::new(
        root.actor().clone(),
        MutationOperation::Stop,
        root.target().clone(),
        root.turn_id().as_str(),
        hash.finalize().into(),
    )
    .map_err(|_| unavailable())
}
fn restore(
    root: &MutationBinding,
    saved: &MutationReceipt,
    receipts: &[MutationReceipt],
) -> Result<Selection, Failure> {
    let held = saved.binding();
    if held.actor() != root.actor()
        || held.operation() != root.operation()
        || held.target() != root.target()
        || held.turn_id() != root.turn_id()
    {
        return Err(MutationFailure::Conflict);
    }
    // A single-turn Stop retains its canonical digest and has no child marker.
    if held == root {
        return Ok(Selection {
            root: held.clone(),
            children: Vec::new(),
        });
    }
    let prefix = prefix(root);
    let mut children: Vec<_> = receipts
        .iter()
        .filter(|receipt| receipt.binding().actor().request_id().starts_with(&prefix))
        .map(|receipt| receipt.binding().clone())
        .collect();
    children.sort_by(|a, b| a.actor().request_id().cmp(b.actor().request_id()));
    for (index, child) in children.iter().enumerate() {
        if is_root_turn(root, child.target().as_str(), child.turn_id().as_str())
            || child.operation() != MutationOperation::Stop
            || child.actor().principal_id() != root.actor().principal_id()
            || child.actor().surface_id() != root.actor().surface_id()
            || child.actor().request_id() != format!("{prefix}{index:04}")
        {
            return Err(MutationFailure::Conflict);
        }
    }
    if plan_binding(root, &children)? != *held {
        return Err(MutationFailure::Conflict);
    }
    Ok(Selection {
        root: held.clone(),
        children,
    })
}
impl ConversationService {
    pub(in crate::application::service) async fn stop_owned_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        execution: String,
    ) -> Result<MutationReceipt, Failure> {
        let base = stop_binding(&id, &command, &execution).map_err(MutationFailure::Target)?;
        ensure_live(self, &id, &access)
            .await
            .map_err(MutationFailure::Target)?;
        let service = self.clone();
        tokio::spawn(async move {
            let admission = service.inner.thread_admission.clone().lock_owned().await;
            let _service_admission = service.admit().await.map_err(|_| unavailable())?;
            let selection = service
                .select_stop(storage.clone(), &id, &access, &command, base)
                .await
                .inspect_err(|error| {
                    tracing::warn!(conversation_id = %id, execution_id = %execution, ?error, "a stop's selection was refused");
                })?;
            drop(admission);
            let mut root_result = None;
            let mut failure = None;
            // Withdraw report-created parent inputs before cancelling its active
            // turn, so normal queue advancement cannot immediately undo Stop.
            let root_binding = selection.root;
            let mut ordered = selection.children;
            let mut rest = Vec::new();
            ordered.retain(|binding| {
                if binding.target() == root_binding.target() {
                    true
                } else {
                    rest.push(binding.clone());
                    false
                }
            });
            ordered.push(root_binding.clone());
            ordered.extend(rest);
            for binding in ordered {
                let is_root = binding == root_binding;
                // Earlier entries withdraw queued reports from this parent.
                // Keep its invocation slot until every withdrawal is confirmed.
                if is_root && failure.is_some() {
                    continue;
                }
                let result = service
                    .execute_selected_stop(storage.clone(), binding.clone(), &access)
                    .await;
                match result {
                    Ok(receipt) if is_root => root_result = Some(receipt),
                    Ok(_) => {}
                    Err(error) => {
                        tracing::warn!(conversation_id = %id, target = %binding.target().as_str(), execution_id = %binding.turn_id().as_str(), is_root, ?error, "a selected stop failed");
                        if failure.is_none() {
                            failure = Some(error);
                        }
                    }
                }
            }
            if let Some(error) = failure {
                return Err(match error {
                    MutationFailure::Target(error) => {
                        MutationFailure::Target(error.after_it_began())
                    }
                    error => error,
                });
            }
            root_result.ok_or_else(unavailable)
        })
        .await
        .map_err(|error| MutationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?
    }

    async fn select_stop(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: &ConversationId,
        access: &ConversationCaller,
        command: &ConversationCaller,
        root: MutationBinding,
    ) -> Result<Selection, Failure> {
        // The root request lease is released before ordinary target effects.
        // The receipt is the peer's. Opening the conversation is the grantor's.
        let caller = command;
        let lease = storage
            .open_creation(
                caller.principal_id.as_str().into(),
                caller.action_id.clone(),
                true,
            )
            .await
            .map_err(MutationFailure::Storage)?
            .ok_or_else(unavailable)?;
        let receipts = storage
            .mutations(caller.principal_id.as_str().into())
            .await
            .map_err(MutationFailure::Storage)?;
        if let Some(saved) = lease
            .load_mutation(caller.action_id.as_str())
            .await
            .map_err(MutationFailure::Storage)?
        {
            return restore(&root, &saved, &receipts);
        }
        // A failed partial publication cannot authorize a new selection under
        // the same logical request. No complete root marker means no effects.
        if receipts.iter().any(|receipt| {
            receipt
                .binding()
                .actor()
                .request_id()
                .starts_with(&prefix(&root))
        }) {
            return Err(MutationFailure::Conflict);
        }
        drop(lease);
        let target = StopTarget {
            service: self.clone(),
            id: id.clone(),
            caller: access.clone(),
            execution_id: root.turn_id().as_str().into(),
        };
        target
            .check(&root, None)
            .await
            .map_err(MutationFailure::Target)?;
        let effect = target
            .classify(&root)
            .await
            .map_err(MutationFailure::Target)?
            == MutationPlan::Effect;
        if !effect {
            return Ok(Selection {
                root,
                children: Vec::new(),
            });
        }
        let mut targets = BTreeSet::new();
        if effect {
            let ownership = self.inner.ownership.get().ok_or_else(unavailable)?;
            if ownership.cascade {
                let mut pending: Vec<_> = ownership
                    .coordinator
                    .active_lifetime_for_session(&conversation_session(id))
                    .into_iter()
                    .collect();
                while let Some(parent) = pending.pop() {
                    let mut cursor = None;
                    loop {
                        let page = ownership
                            .coordinator
                            .children(&parent, cursor.as_ref(), MAX_READ_PAGE)
                            .map_err(|_| unavailable())?;
                        for child in page.children {
                            if child.state == LifetimeState::Closed {
                                continue;
                            }
                            pending.push(child.lifetime);
                            let child_id = ConversationId::new(child.session.as_str())
                                .map_err(|_| unavailable())?;
                            let Some(record) = super::super::load_conversation(
                                self.inner.metadata.as_ref(),
                                &child_id,
                            )
                            .await
                            .map_err(MutationFailure::Target)?
                            else {
                                continue;
                            };
                            if record.deletion().is_some_and(|deletion| deletion.erased()) {
                                continue;
                            }
                            self.access()
                                .admit(&record, access)
                                .map_err(|refusal| MutationFailure::Target(refusal.into()))?;
                            // Read committed identities without opening a provider or
                            // admitting automatic resumption during selection. Each
                            // physical target still receives its ordinary Cedar check.
                            let committed = self
                                .committed_if_present_with_order(&child_id)
                                .await
                                .map_err(MutationFailure::Target)?;
                            if let Some(live) = self
                                .live_now(&child_id, access)
                                .await
                                .map_err(MutationFailure::Target)?
                            {
                                for execution in live.agent.unsettled_execution_ids().await {
                                    targets.insert((
                                        child_id.to_string(),
                                        execution.as_str().to_owned(),
                                    ));
                                }
                            }
                            if let Some(history) = committed
                                .as_ref()
                                .and_then(|(committed, _)| committed.snapshot())
                            {
                                for execution in owed_turn_ids(history) {
                                    targets.insert((
                                        child_id.to_string(),
                                        execution.as_str().to_owned(),
                                    ));
                                }
                            }
                        }
                        cursor = page.next;
                        if cursor.is_none() {
                            break;
                        }
                    }
                }
            }
        }
        if effect {
            if let Some(pending) = self
                .pending_thread_reports()
                .await
                .map_err(MutationFailure::Target)?
            {
                let live = self
                    .resolve(id, access)
                    .await
                    .map_err(MutationFailure::Target)?;
                let mut unfinished = live.agent.unsettled_execution_ids().await;
                let history = live
                    .agent
                    .session_manager()
                    .snapshot()
                    .await
                    .ok_or_else(unavailable)?;
                // A previously admitted report can fail during capture and
                // await resumption. It still belongs to this exact Stop.
                unfinished.extend(owed_turn_ids(&history));
                let people = self
                    .person_turns(id, caller, &history.invocations)
                    .await
                    .map_err(MutationFailure::Target)?;
                for report in pending.into_iter().filter(|row| row.report.parent == *id) {
                    let deliveries =
                        super::super::sending::thread_report_admission::report_deliveries(
                            &report.report.execution,
                            &history.invocations,
                            |record| {
                                super::super::sending::thread_report_admission::is_report_record(
                                    &report, record,
                                )
                            },
                        );
                    for delivery in deliveries {
                        if delivery.contains_person_command(&people) {
                            continue;
                        }
                        let turn = delivery.current();
                        if unfinished.contains(turn)
                            && !is_root_turn(&root, &id.to_string(), turn.as_str())
                        {
                            targets.insert((id.to_string(), turn.as_str().to_owned()));
                        }
                    }
                }
            }
        }
        let prefix = prefix(&root);
        let mut children = Vec::new();
        for (index, (target, turn)) in targets.into_iter().enumerate() {
            let mut child_caller = caller.clone();
            child_caller.action_id = format!("{prefix}{index:04}");
            children.push(
                stop_binding(
                    &ConversationId::new(&target).map_err(|_| unavailable())?,
                    &child_caller,
                    &turn,
                )
                .map_err(MutationFailure::Target)?,
            );
        }
        let selected_root = plan_binding(&root, &children)?;
        let lease = storage
            .open_creation(
                caller.principal_id.as_str().into(),
                caller.action_id.clone(),
                true,
            )
            .await
            .map_err(MutationFailure::Storage)?
            .ok_or_else(unavailable)?;
        let previous = storage
            .mutations(caller.principal_id.as_str().into())
            .await
            .map_err(MutationFailure::Storage)?;
        // A prior partial write cannot be replaced by a newly selected target.
        for saved in previous
            .iter()
            .filter(|receipt| receipt.binding().actor().request_id().starts_with(&prefix))
        {
            if !children.contains(saved.binding()) {
                return Err(MutationFailure::Conflict);
            }
        }
        for child in &children {
            let child_lease = storage
                .open_creation(
                    child.actor().principal_id().into(),
                    child.actor().request_id().into(),
                    true,
                )
                .await
                .map_err(MutationFailure::Storage)?
                .ok_or_else(unavailable)?;
            child_lease
                .save_mutation(MutationReceipt::accepted(child.clone()))
                .await
                .map_err(MutationFailure::Storage)?;
        }
        lease
            .save_mutation(MutationReceipt::accepted(selected_root.clone()))
            .await
            .map_err(MutationFailure::Storage)?;
        Ok(Selection {
            root: selected_root,
            children,
        })
    }
}

impl ConversationService {
    /// Submit and stop receipts in admission order, across every principal.
    /// A store that only answers one principal falls back to `fallback`.
    pub(in crate::application::service) async fn ordered_mutations(
        &self,
        fallback: &ConversationCaller,
    ) -> Result<Vec<MutationReceipt>, ConversationError> {
        let Some(storage) = self.commands() else {
            return Ok(Vec::new());
        };
        match storage.observed_mutations().await {
            Ok(receipts) => Ok(receipts),
            Err(CreationStorageError::UnsupportedObservation) => storage
                .mutations(fallback.principal_id.as_str().into())
                .await
                .map_err(|_| ConversationError::Unavailable),
            Err(_) => Err(ConversationError::Unavailable),
        }
    }

    /// Read complete acknowledged selections. Prefixes only locate candidate
    /// child receipts; the root's digest, never a prefix, binds their authority.
    /// A peer's stop is in that peer's ledger. The binding's principal is the
    /// one the selection was stored under.
    pub(in crate::application::service) async fn captured_stops(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Vec<(MutationBinding, MutationBinding)>, ConversationError> {
        let receipts = self.ordered_mutations(caller).await?;
        let mut captured = Vec::new();
        let mut aggregate_children = Vec::new();
        for receipt in &receipts {
            let binding = receipt.binding();
            if binding.operation() != MutationOperation::Stop {
                continue;
            }
            let id = ConversationId::new(binding.target().as_str())
                .map_err(|_| ConversationError::Unavailable)?;
            let mut origin = caller.clone();
            origin.principal_id = PrincipalId::new(binding.actor().principal_id())
                .map_err(|_| ConversationError::Unavailable)?;
            origin.surface_id = binding.actor().surface_id().into();
            origin.action_id = binding.actor().request_id().into();
            let base = stop_binding(&id, &origin, binding.turn_id().as_str())?;
            if binding == &base {
                if matches!(receipt.stage(), MutationStage::Attempted)
                    || matches!(
                        receipt.outcome(),
                        Some(MutationOutcome::Cancelled | MutationOutcome::Withdrawn)
                    )
                {
                    captured.push((binding.clone(), binding.clone()));
                }
                continue;
            }
            let selection =
                restore(&base, receipt, &receipts).map_err(|_| ConversationError::Unavailable)?;
            aggregate_children.extend(selection.children.iter().cloned());
            for selected in std::iter::once(selection.root).chain(selection.children) {
                captured.push((base.clone(), selected));
            }
        }
        // Child Acceptances precede their aggregate root. Only a validated
        // selection identifies those canonical bindings as child aliases;
        // suppress their standalone mapping without reordering other Stops.
        captured.retain(|(root, target)| root != target || !aggregate_children.contains(target));
        Ok(captured)
    }

    pub(in crate::application::service) async fn captured_stop_actor(
        &self,
        id: &ConversationId,
        execution: &str,
        caller: &ConversationCaller,
    ) -> Result<Option<ActionContext>, ConversationError> {
        if self.inner.ownership.get().is_none() {
            return Ok(None);
        }
        Ok(self
            .captured_stops(caller)
            .await?
            .into_iter()
            .find_map(|(root, target)| {
                (target.target() == &conversation_session(id)
                    && target.turn_id().as_str() == execution)
                    .then(|| root.actor().clone())
            }))
    }

    /// Finish the saved turn history of a Stop the command owner already
    /// confirmed. Native cancellation can acknowledge before the turn settles;
    /// a process loss in between must neither resume it nor resend cancel.
    /// Unconfirmed receipts retain their existing uncertainty.
    pub(in crate::application::service) async fn finish_confirmed_stop(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        turn: &OwedTurn,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let captured = self.captured_stops(caller).await?;
        let receipts = self.ordered_mutations(caller).await?;
        for (root, target) in captured {
            if target.target() != &conversation_session(id)
                || target.turn_id() != turn.execution_id()
            {
                continue;
            }
            let receipt = receipts
                .iter()
                .find(|receipt| receipt.binding() == &target)
                .ok_or(ConversationError::Unavailable)?;
            if receipt.stage() == MutationStage::Settled
                && matches!(
                    receipt.outcome(),
                    Some(MutationOutcome::Cancelled | MutationOutcome::Withdrawn)
                )
            {
                live.agent
                    .decline_turn(turn, root.actor().clone())
                    .await
                    .map_err(ConversationError::Agent)?;
                self.turns_ended(id);
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(in crate::application::service) async fn selected_stop_lookup(
        &self,
        storage: Arc<dyn CreationStorage>,
        requested: &MutationBinding,
    ) -> Result<MutationBinding, Failure> {
        let Some(lease) = storage
            .open_creation(
                requested.actor().principal_id().into(),
                requested.actor().request_id().into(),
                false,
            )
            .await
            .map_err(MutationFailure::Storage)?
        else {
            return Ok(requested.clone());
        };
        let Some(saved) = lease
            .load_mutation(requested.actor().request_id())
            .await
            .map_err(MutationFailure::Storage)?
        else {
            return Ok(requested.clone());
        };
        let receipts = storage
            .mutations(requested.actor().principal_id().into())
            .await
            .map_err(MutationFailure::Storage)?;
        let selection = restore(requested, &saved, &receipts)?;
        for child in &selection.children {
            let receipt = receipts
                .iter()
                .find(|receipt| receipt.binding() == child)
                .ok_or_else(unavailable)?;
            if receipt.stage() != MutationStage::Settled {
                return Err(MutationFailure::Interrupted(Box::new(receipt.clone())));
            }
        }
        Ok(selection.root)
    }
}

impl ConversationService {
    async fn execute_selected_stop(
        &self,
        storage: Arc<dyn CreationStorage>,
        binding: MutationBinding,
        caller: &ConversationCaller,
    ) -> Result<MutationReceipt, Failure> {
        let id = ConversationId::new(binding.target().as_str()).map_err(|_| unavailable())?;
        let mut target_caller = caller.clone();
        target_caller.action_id = binding.actor().request_id().into();
        ensure_live(self, &id, &target_caller)
            .await
            .map_err(MutationFailure::Target)?;
        let target = Arc::new(StopTarget {
            service: self.clone(),
            id,
            caller: caller.clone(),
            execution_id: binding.turn_id().as_str().into(),
        });
        MutationCoordinator::new(storage)
            .execute(binding, target)
            .await
    }
}

impl ConversationService {
    /// One startup pass over durable exact selections, after ownership and
    /// command storage are bound. This does not select current work again.
    pub async fn recover_parent_stops(
        &self,
        snapshot: &OwnershipSnapshot,
    ) -> Result<usize, ConversationError> {
        let Some(storage) = self.commands() else {
            return Ok(0);
        };
        let groups = match storage.observed_mutations().await {
            Ok(receipts) => {
                let mut grouped: BTreeMap<String, Vec<MutationReceipt>> = BTreeMap::new();
                for receipt in receipts {
                    grouped
                        .entry(receipt.binding().actor().principal_id().to_owned())
                        .or_default()
                        .push(receipt);
                }
                grouped.into_values().collect()
            }
            Err(CreationStorageError::UnsupportedObservation) => {
                let mut owners = BTreeSet::new();
                for row in &snapshot.lifetimes {
                    let id = ConversationId::new(row.session_id.as_str())
                        .map_err(|_| ConversationError::Unavailable)?;
                    if let Some(record) =
                        super::super::load_conversation(self.inner.metadata.as_ref(), &id).await?
                    {
                        owners.insert(record.creation().creator().as_str().to_owned());
                    }
                }
                let mut groups = Vec::new();
                for principal in owners {
                    groups.push(
                        storage
                            .mutations(principal)
                            .await
                            .map_err(|_| ConversationError::Unavailable)?,
                    );
                }
                groups
            }
            Err(_) => return Err(ConversationError::Unavailable),
        };
        let mut retry = Vec::new();
        for receipts in groups {
            for receipt in &receipts {
                let binding = receipt.binding();
                if binding.operation() != MutationOperation::Stop {
                    continue;
                }
                let id = ConversationId::new(binding.target().as_str())
                    .map_err(|_| ConversationError::Unavailable)?;
                let Some(record) =
                    super::super::load_conversation(self.inner.metadata.as_ref(), &id).await?
                else {
                    continue;
                };
                let command = ConversationCaller {
                    organization_id: record.organization().clone(),
                    principal_id: PrincipalId::new(binding.actor().principal_id())
                        .map_err(|_| ConversationError::Unavailable)?,
                    surface_id: binding.actor().surface_id().into(),
                    action_id: binding.actor().request_id().into(),
                    person: None,
                };
                let Ok(acting) = ConversationCaller::owner_of(
                    &record,
                    binding.actor().surface_id(),
                    binding.actor().request_id(),
                ) else {
                    continue;
                };
                let mut access = command.clone();
                access.principal_id = acting.principal_id;
                let base = stop_binding(&id, &command, binding.turn_id().as_str())?;
                if binding == &base {
                    continue;
                }
                let selection = restore(&base, receipt, &receipts)
                    .map_err(|_| ConversationError::Unavailable)?;
                let complete = receipt.stage() == MutationStage::Settled
                    && selection.children.iter().all(|child| {
                        receipts.iter().any(|receipt| {
                            receipt.binding() == child && receipt.stage() == MutationStage::Settled
                        })
                    });
                if !complete {
                    retry.push((id, access, command, binding.turn_id().as_str().to_owned()));
                }
            }
        }
        let count = retry.len();
        let service = self.clone();
        tokio::spawn(async move {
            for (id, access, command, execution) in retry {
                if service.inner.retirement.get().is_some() {
                    break;
                }
                loop {
                    let result = service
                        .stop_command_as(
                            storage.clone(),
                            id.clone(),
                            access.clone(),
                            command.clone(),
                            execution.clone(),
                        )
                        .await;
                    match result {
                        Err(MutationFailure::Storage(CreationStorageError::Storage(
                            StorageError::Busy,
                        ))) if service.inner.retirement.get().is_none() => {
                            // Exclusive command leases can be occupied by a
                            // read-only lookup. Busy admits no new effect;
                            // retry the same durable selection only.
                            clock::sleep(Duration::from_millis(10)).await;
                        }
                        Err(error) => {
                            tracing::warn!(conversation_id=%id, ?error, "restored exact parent Stop remains unconfirmed");
                            break;
                        }
                        Ok(_) => break,
                    }
                }
            }
        });
        Ok(count)
    }
}
