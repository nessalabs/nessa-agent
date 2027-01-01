use super::super::{
    sending::turn_origins::{Device, TurnOrigin, EVENT_SURFACE_PREFIX, WORKFLOW_SURFACE_PREFIX},
    ConversationCaller, ConversationService,
};
use super::revert_watch::RevertedTurnFile;
use crate::application::metadata_target::load_conversation;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_auth_ports::application::app_credential::is_app_principal;
use nessa_conversation_core::{
    scorecard::{SteerKind, StoredSteer},
    ConversationId,
};
use nessa_projection::scorecard::{latest_active_turn_context, turn_context_for_id};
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
                (SteerOriginKind::Workflow, non_empty(wf))
            } else if let Some(ev) = caller.surface_id.strip_prefix(EVENT_SURFACE_PREFIX) {
                (SteerOriginKind::Event, non_empty(ev))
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
                (SteerOriginKind::Person, non_empty(&caller.surface_id))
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

pub(super) fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub(super) fn clip(value: &str, max_chars: usize) -> String {
    value.trim().chars().take(max_chars).collect()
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

    pub(in crate::application::service) async fn record_mid_turn_steer(
        &self,
        id: &ConversationId,
        execution_id: &str,
        words: &str,
        origin: (SteerOriginKind, Option<String>),
        snapshot: Option<&SessionSnapshot>,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let (origin_kind, origin_detail) = origin;
        let (turn_id, turn_number, before_text, target_text) = snapshot
            .and_then(|snap| latest_active_turn_context(snap, Some(execution_id)))
            .unwrap_or_else(|| (execution_id.to_owned(), 1, "Working on turn".into(), None));
        let steer = StoredSteer {
            steer_id: format!("steer-mid-{id}:{execution_id}"),
            org_id,
            project_id,
            owner_id,
            conversation_id: id.to_string(),
            chat_title,
            turn_id,
            turn_number,
            kind: SteerKind::Steered,
            origin_kind: origin_kind.as_str().to_owned(),
            origin_detail,
            words: non_empty(&clip(words, 2048)),
            before_text,
            target_text,
            after_text: None,
            at_ms: self.inner.clock.unix_milliseconds(),
            sent_at_ms: None,
            evaluated_at_ms: None,
        };
        let _ = store.upsert_steer(&steer);
    }

    pub(in crate::application::service) async fn record_turn_stopped(
        &self,
        id: &ConversationId,
        stopped_turn_id: &str,
        caller: &ConversationCaller,
        snapshot: Option<&SessionSnapshot>,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let (origin_kind, origin_detail) = steer_origin_from_caller(&Initiator::Owner, caller);
        let (turn_number, before_text, target_text) = snapshot
            .and_then(|snap| turn_context_for_id(snap, stopped_turn_id))
            .unwrap_or_else(|| (1, "Running turn".into(), None));
        let steer = StoredSteer {
            steer_id: format!("steer-stop-{id}:{stopped_turn_id}"),
            org_id,
            project_id,
            owner_id,
            conversation_id: id.to_string(),
            chat_title,
            turn_id: stopped_turn_id.to_owned(),
            turn_number,
            kind: SteerKind::Stopped,
            origin_kind: origin_kind.as_str().to_owned(),
            origin_detail,
            words: None,
            before_text,
            target_text,
            after_text: None,
            at_ms: self.inner.clock.unix_milliseconds(),
            sent_at_ms: None,
            evaluated_at_ms: None,
        };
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
        let words = non_empty(&clip(next_words, 2048));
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
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let (origin_kind, origin_detail) = steer_origin_from_caller(initiator, caller);
        let steer = StoredSteer {
            steer_id: format!("steer-refuse-{id}:{execution_id}:{permission_id}"),
            org_id,
            project_id,
            owner_id,
            conversation_id: id.to_string(),
            chat_title,
            turn_id: execution_id.to_owned(),
            turn_number: 1,
            kind: SteerKind::Refused,
            origin_kind: origin_kind.as_str().to_owned(),
            origin_detail,
            words: None,
            before_text: clip(before, 512),
            target_text: non_empty(&clip(target, 512)),
            after_text: Some("Stopped and waited".to_owned()),
            at_ms: self.inner.clock.unix_milliseconds(),
            sent_at_ms: None,
            evaluated_at_ms: None,
        };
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
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let (origin_kind, origin_detail) = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = StoredSteer {
            steer_id: format!("steer-q-{id}:{execution_id}:{question_id}"),
            org_id,
            project_id,
            owner_id,
            conversation_id: id.to_string(),
            chat_title,
            turn_id: execution_id.to_owned(),
            turn_number: 1,
            kind: SteerKind::OtherAnswer,
            origin_kind: origin_kind.as_str().to_owned(),
            origin_detail,
            words: own_words.and_then(|w| non_empty(&clip(w, 2048))),
            before_text: format!("Asked: {}", clip(prompt, 512)),
            target_text: None,
            after_text: None,
            at_ms: self.inner.clock.unix_milliseconds(),
            sent_at_ms: None,
            evaluated_at_ms: None,
        };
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
            let snap = live.agent.session().snapshot().await;
            let resolved_origin = steer_origin_from_turn_origin(origin, initiator, caller);
            self.record_mid_turn_steer(id, execution_id, words, resolved_origin, snap.as_ref())
                .await;
        } else {
            self.complete_stopped_steer_on_next_turn(id, words).await;
        }
    }

    pub(in crate::application::service) async fn on_live_turn_settled_for_scorecard(
        &self,
        id: &ConversationId,
        live: &super::super::LiveConversation,
        execution_id: &str,
    ) {
        if let Some(snap) = live.agent.session().snapshot().await {
            self.record_settled_turn_scorecard_effects(id, &snap, execution_id)
                .await;
        }
    }
}
