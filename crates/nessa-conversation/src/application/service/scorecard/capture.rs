use super::super::{
    sending::turn_origins::{Device, TurnOrigin, EVENT_SURFACE_PREFIX, WORKFLOW_SURFACE_PREFIX},
    ConversationCaller, ConversationService,
};
use super::revert_watch::RevertedTurnFile;
use crate::application::metadata_target::load_conversation;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_auth_ports::application::app_credential::is_app_principal;
use nessa_chat_ports::scorecard::{
    build_mid_turn_steer_from_context, build_question_override_steer, build_review_refusal_steer,
    build_stopped_steer_from_context, clip_chars, extract_settled_turn_from_snapshot,
    latest_active_turn_context, non_empty_trimmed, turn_context_for_id,
};
use nessa_conversation_core::ConversationId;
use nessa_trace_core::steers::SteerOriginKind;

pub(in crate::application::service) fn steer_origin_from_turn_origin(
    origin: Option<&TurnOrigin>,
    initiator: &Initiator,
    caller: &ConversationCaller,
) -> (SteerOriginKind, Option<String>) {
    if let Some(origin) = origin {
        return match origin {
            TurnOrigin::Person { device } => (SteerOriginKind::Person, device_detail(*device)),
            TurnOrigin::Grant { grant, device } => {
                let detail = match device_detail(*device) {
                    Some(dev) => format!("{grant}:{dev}"),
                    None => grant.clone(),
                };
                (SteerOriginKind::Grant, Some(detail))
            }
            TurnOrigin::Agent { thread, execution } => (
                SteerOriginKind::Agent,
                Some(format!("{thread}:{execution}")),
            ),
            TurnOrigin::Workflow { workflow } => {
                (SteerOriginKind::Workflow, Some(workflow.clone()))
            }
            TurnOrigin::Event { source } => (SteerOriginKind::Event, Some(source.clone())),
            TurnOrigin::DecisionHelper => (SteerOriginKind::DecisionHelper, None),
            TurnOrigin::AutoPick => (SteerOriginKind::AutoPick, None),
            TurnOrigin::App { server, tool } => {
                (SteerOriginKind::App, Some(format!("{server}/{tool}")))
            }
            TurnOrigin::Plugin { app } => (SteerOriginKind::Plugin, Some(app.clone())),
            TurnOrigin::Nudge { execution } => (SteerOriginKind::Nudge, Some(execution.clone())),
            TurnOrigin::Internal => (SteerOriginKind::Internal, None),
            TurnOrigin::Resumed { execution, .. } | TurnOrigin::Continued { execution } => {
                (SteerOriginKind::Internal, Some(execution.clone()))
            }
        };
    }
    steer_origin_from_caller(initiator, caller)
}

pub(in crate::application::service) fn steer_origin_from_caller(
    initiator: &Initiator,
    caller: &ConversationCaller,
) -> (SteerOriginKind, Option<String>) {
    match initiator {
        Initiator::Grant(grant) => (SteerOriginKind::Grant, Some(grant.grant().to_owned())),
        Initiator::Agent(source) => (
            SteerOriginKind::Agent,
            Some(format!(
                "{}:{}",
                source.conversation(),
                source.execution().as_str()
            )),
        ),
        Initiator::Shared(person) => (
            SteerOriginKind::Person,
            Some(format!("shared:{}", person.person())),
        ),
        Initiator::Owner => {
            if let Some(wf) = caller.surface_id.strip_prefix(WORKFLOW_SURFACE_PREFIX) {
                (SteerOriginKind::Workflow, non_empty_trimmed(wf))
            } else if let Some(ev) = caller.surface_id.strip_prefix(EVENT_SURFACE_PREFIX) {
                (SteerOriginKind::Event, non_empty_trimmed(ev))
            } else if caller.surface_id.contains("decision-helper") {
                (SteerOriginKind::DecisionHelper, None)
            } else if caller.surface_id.contains("auto-pick") {
                (SteerOriginKind::AutoPick, None)
            } else if is_app_principal(&caller.principal_id) {
                (
                    SteerOriginKind::Plugin,
                    Some(caller.principal_id.as_str().to_owned()),
                )
            } else {
                (
                    SteerOriginKind::Person,
                    non_empty_trimmed(&caller.surface_id),
                )
            }
        }
    }
}

fn device_detail(device: Device) -> Option<String> {
    match device {
        Device::Phone => Some("phone".to_owned()),
        Device::Computer => Some("computer".to_owned()),
        Device::PairedDevice => Some("paired_device".to_owned()),
        Device::Peer => Some("peer".to_owned()),
        Device::Unknown => None,
    }
}

impl ConversationService {
    pub(super) async fn steer_context(
        &self,
        id: &ConversationId,
    ) -> Option<(String, String, String, String)> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .ok()??;
        let org_id = record.organization().as_str().to_owned();
        let (_, owner_id) = Self::owner_subject_parts(record.owner());
        let project_id = self.project_id_of(id).await.ok()?;
        let chat_title = self.conversation_title_or_default(id).await;
        Some((org_id, owner_id, project_id, chat_title))
    }

    #[cfg(test)]
    pub(in crate::application::service) async fn record_mid_turn_steer(
        &self,
        id: &ConversationId,
        execution_id: &str,
        words: &str,
        origin: (SteerOriginKind, Option<String>),
        snapshot: Option<&nessa_agent_ports::agent_execution::sessions::SessionSnapshot>,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let steer = nessa_chat_ports::scorecard::build_mid_turn_steer(
            id,
            ctx,
            execution_id,
            words,
            origin,
            snapshot,
            self.inner.clock.unix_milliseconds(),
        );
        let _ = store.upsert_steer(&steer);
    }

    #[cfg(test)]
    pub(in crate::application::service) async fn record_turn_stopped(
        &self,
        id: &ConversationId,
        stopped_turn_id: &str,
        caller: &ConversationCaller,
        snapshot: Option<&nessa_agent_ports::agent_execution::sessions::SessionSnapshot>,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let origin = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = nessa_chat_ports::scorecard::build_stopped_steer(
            id,
            ctx,
            stopped_turn_id,
            origin,
            snapshot,
            self.inner.clock.unix_milliseconds(),
        );
        let _ = store.upsert_steer(&steer);
    }

    pub(in crate::application::service) async fn complete_stopped_steer_on_next_turn(
        &self,
        id: &ConversationId,
        next_words: &str,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let words = non_empty_trimmed(&clip_chars(next_words, 2048));
        if words.is_some() {
            let _ = store.update_latest_unanswered_stop_steer(
                &id.to_string(),
                words.as_deref(),
                "Continued with new instructions",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn record_review_refusal(
        &self,
        id: &ConversationId,
        execution_id: &str,
        permission_id: &str,
        _tool_call_id: Option<&str>,
        target: &str,
        before: &str,
        initiator: &Initiator,
        caller: &ConversationCaller,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let origin = steer_origin_from_caller(initiator, caller);
        let steer = build_review_refusal_steer(
            id,
            ctx,
            (execution_id, permission_id),
            (target, before),
            origin,
            self.inner.clock.unix_milliseconds(),
        );
        let _ = store.upsert_steer(&steer);
    }

    pub(in crate::application::service) async fn record_question_override(
        &self,
        id: &ConversationId,
        execution_id: &str,
        question_id: &str,
        prompt: &str,
        own_words: Option<&str>,
        caller: &ConversationCaller,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let origin = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = build_question_override_steer(
            id,
            ctx,
            (execution_id, question_id),
            (prompt, own_words),
            origin,
            self.inner.clock.unix_milliseconds(),
        );
        let _ = store.upsert_steer(&steer);
    }

    pub(in crate::application::service) async fn sync_steers_chat_title(
        &self,
        id: &ConversationId,
        title: &str,
    ) {
        let Some(store) = self.scorecard_store() else {
            return;
        };
        let _ = store.update_steers_chat_title(&id.to_string(), title);
    }

    pub(in crate::application::service) async fn maybe_detect_pre_turn_reverts(
        &self,
        id: &ConversationId,
        skip: bool,
    ) -> Vec<RevertedTurnFile> {
        if skip {
            Vec::new()
        } else {
            self.detect_manual_reverts_before_turn(id).await
        }
    }

    pub(in crate::application::service) async fn maybe_on_turn_dispatched(
        &self,
        id: &ConversationId,
        skip: bool,
        turn: (&str, &str, bool),
        reverts: Vec<RevertedTurnFile>,
        actor: (Option<&TurnOrigin>, &Initiator, &ConversationCaller),
        live: &super::super::LiveConversation,
    ) {
        if skip {
            return;
        }
        let (execution_id, words, joined_running) = turn;
        let (origin, initiator, caller) = actor;
        if !reverts.is_empty() {
            self.record_pre_turn_disk_reverts(
                id,
                execution_id,
                words,
                reverts,
                origin,
                initiator,
                caller,
            )
            .await;
        }
        if joined_running {
            let resolved_origin = steer_origin_from_turn_origin(origin, initiator, caller);
            if let Some(store) = self.scorecard_store().cloned() {
                if let Some(ctx) = self.steer_context(id).await {
                    let turn_ctx = live
                        .agent
                        .session()
                        .read_snapshot(|snap| latest_active_turn_context(snap, Some(execution_id)))
                        .await
                        .flatten();
                    let steer = build_mid_turn_steer_from_context(
                        id,
                        ctx,
                        execution_id,
                        words,
                        resolved_origin,
                        turn_ctx,
                        self.inner.clock.unix_milliseconds(),
                    );
                    let _ = store.upsert_steer(&steer);
                }
            }
        } else {
            self.complete_stopped_steer_on_next_turn(id, words).await;
        }
    }

    pub(in crate::application::service) async fn record_live_turn_stopped(
        &self,
        id: &ConversationId,
        stopped_turn_id: &str,
        caller: &ConversationCaller,
        live: &super::super::LiveConversation,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let stop_ctx = live
            .agent
            .session()
            .read_snapshot(|snap| turn_context_for_id(snap, stopped_turn_id))
            .await
            .flatten();
        let origin = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = build_stopped_steer_from_context(
            id,
            ctx,
            stopped_turn_id,
            origin,
            stop_ctx,
            self.inner.clock.unix_milliseconds(),
        );
        let _ = store.upsert_steer(&steer);
    }

    pub(in crate::application::service) async fn on_live_turn_settled_for_scorecard(
        &self,
        id: &ConversationId,
        live: &super::super::LiveConversation,
        execution_id: &str,
    ) {
        let folder = if self.uses_own_worktree_copy(id) {
            None
        } else {
            match self.conversation_folder(id).await {
                Ok(super::super::ConversationFolder::Folder(path)) => Some(path),
                _ => None,
            }
        };
        let store = self.scorecard_store().cloned();
        let scope = if store.is_some() {
            self.steer_context(id)
                .await
                .map(|(org_id, _, project_id, _)| (org_id, project_id))
        } else {
            None
        };
        if folder.is_none() && scope.is_none() {
            return;
        }
        let now_ms = self.inner.clock.unix_milliseconds();
        let folder_ref = folder.as_deref();
        let scope_ref = scope.as_ref();
        let extracted = live
            .agent
            .session()
            .read_snapshot(|snap| {
                extract_settled_turn_from_snapshot(
                    id,
                    folder_ref,
                    scope_ref,
                    snap,
                    execution_id,
                    now_ms,
                )
            })
            .await
            .flatten();
        let Some((turn_number, paths, effects)) = extracted else {
            return;
        };
        if let Some(dir) = folder_ref {
            self.snapshot_non_worktree_turn_edit_paths(id, dir, execution_id, turn_number, paths)
                .await;
        }
        if let (Some(store), Some((uses, steered_updates))) = (store, effects) {
            for rule_use in uses {
                let _ = store.upsert_rule_use(&rule_use);
            }
            for (steer_id, summary) in steered_updates {
                let _ = store.update_steer_after_text(&steer_id, None, Some(&summary));
            }
        }
    }
}
