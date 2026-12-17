//! A confirmed model effect survives the real application-to-product boundary.
use super::{
    switch_result, wire_view, ConversationModelChangeEffect, ProductRouteState, WithoutListing,
};
use crate::agents_test_support::StubAgentProbe;
use crate::conversation::application::{
    ConversationError, ConversationFuture, PlanToken, PreferenceReading, RecordedPreference,
    ScheduleActor, ScheduleDraft, ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage,
    ScheduledMessageStore, SelectionChange, SelectionRequest,
};
use crate::conversation::domain::ContinuationCause;
use crate::conversation_test_support::mode_fixture;
use crate::product::ProductDependencies;
use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
use nessa_auth::application::pairing::{OwnerPhonePurpose, OwnerPhonePurposeSource};
use nessa_auth::application::ports::{
    AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier, PortFuture,
    VerifiedCredential,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{AudienceId, CredentialId, OrganizationId, ResourceId};
use nessa_projection::{
    bound_view, question_entry, review_entry, Projection, MAX_LISTED_REVIEWS, MAX_VIEW_BYTES,
};
use nessa_protocol::agents::AgentId;
use nessa_protocol::clock::Clock as UptimeClock;
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_protocol::conversation::view::{
    ConversationCapabilities, ConversationMessage, ConversationMessageStatus,
    ConversationModelChangeStatus, ConversationModelChangeView, ConversationReviewKind,
    ConversationRuntime, ConversationSelectionView, ConversationUsageLimit,
    ConversationUsageLimitProvider, ConversationUsageLimitRecovery,
};
use nessa_protocol::product::generated::AgentsListResult;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::domain::agent_execution::questions::MAX_OPEN_QUESTIONS;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn subsequent_response_model_effect_survives_the_product_wire_view() {
    confirmed_effect(
        ConversationModelChangeEffect::SubsequentResponses,
        "subsequentResponses",
    )
    .await;
}

#[tokio::test]
async fn next_turn_model_effect_survives_the_product_wire_view() {
    confirmed_effect(ConversationModelChangeEffect::NextTurn, "nextTurn").await;
}

#[tokio::test]
async fn an_unopened_view_carries_the_conversations_model() {
    let unused = Arc::new(UnusedAuthority);
    let mut state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: unused.clone(),
            owner_phone_purpose: unused.clone(),
            owner_phone_policy: Arc::new(
                crate::conversation::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
            ),
            owner_phone_receivers: None,
            access: unused.clone(),
            clock: unused.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: unused,
            agent_probe: Arc::new(StubAgentProbe::answering(false, false)),
        },
    );
    let catalog: AgentsListResult = serde_json::from_value(json!({
        "agents":[{"agent":"claude","launchSource":"default","defaultModel":"selected-model","models":[{
            "modelId":"selected-model","displayName":"Selected model",
            "maxContextWindowTokens":100000,"reasoning":false,"imageInput":false, "effortLevels": [], "fastMode": false,
            "approvalModes":[{"id":"ask","name":"Ask","description":"Ask first"}]
        }]}],
        "defaultAgent":"claude","nativeHooks":{"claude":"off","codex":"off"}, "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"}, "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef","launchSources":[],"runtimes":[]
    }))
    .unwrap();
    state.agents.catalog = Some(Arc::new(catalog));
    let mut projection = Projection::new(
        "11111111-1111-4111-8111-111111111111".into(),
        ConversationCapabilities::read_only(),
        None,
    );
    projection.selection(ConversationSelectionView {
        agent: AgentId::CLAUDE,
        model: "selected-model".into(),
        approval_mode: ConversationApprovalMode::Ask,
    });
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .expect("selection is enough for a wire view");
    let value = serde_json::to_value(wire).unwrap();
    assert!(value.get("runtime").is_none());
    assert_eq!(value["model"], "selected-model");
}

async fn confirmed_effect(effect: ConversationModelChangeEffect, expected: &str) {
    let unused = Arc::new(UnusedAuthority);
    let mut state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: unused.clone(),
            owner_phone_purpose: unused.clone(),
            owner_phone_policy: Arc::new(
                crate::conversation::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
            ),
            owner_phone_receivers: None,
            access: unused.clone(),
            clock: unused.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: unused,
            agent_probe: Arc::new(StubAgentProbe::answering(false, false)),
        },
    );
    let catalog: AgentsListResult = serde_json::from_value(json!({
        "agents":[{"agent":"claude","launchSource":"default","defaultModel":"selected-model","models":[{
            "modelId":"selected-model","displayName":"Selected model",
            "maxContextWindowTokens":100000,"reasoning":false,"imageInput":false, "effortLevels": [], "fastMode": false,
            "approvalModes":[{"id":"ask","name":"Ask","description":"Ask first"}]
        }]}],
        "defaultAgent":"claude","nativeHooks":{"claude":"off","codex":"off"}, "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"}, "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef","launchSources":[],"runtimes":[]
    }))
    .unwrap();
    state.agents.catalog = Some(Arc::new(catalog));
    let mut projection = Projection::new(
        "11111111-1111-4111-8111-111111111111".into(),
        ConversationCapabilities::read_only(),
        None,
    );
    projection.selection(ConversationSelectionView {
        agent: AgentId::CLAUDE,
        model: "prior-model".into(),
        approval_mode: ConversationApprovalMode::Auto,
    });
    projection.runtime(ConversationRuntime {
        provider: "anthropic".into(),
        model: "prior-model".into(),
        workspace: "/fixture".into(),
    });
    projection.model_selection(
        "selected-model".into(),
        ConversationApprovalMode::Ask,
        effect,
    );
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .expect("confirmed model must have a wire view");
    let value = serde_json::to_value(wire).unwrap();
    assert_eq!(value["modelChangeEffect"], expected);
    assert_eq!(value["approvalMode"], "ask");
    assert_eq!(value["model"], "selected-model");
    assert_eq!(value["runtime"]["model"], "selected-model");
    assert_eq!(value["runtime"]["modelName"], "Selected model");
    assert!(value.get("modelChange").is_none());
    wire_control_budget(&mut state, &mut projection, effect).await;
}

// The base projection reserves room for catalog enrichment. Test the real
// product payload and public RPC encoder against the transport's own bound.
async fn wire_control_budget(
    state: &mut ProductRouteState,
    projection: &mut Projection,
    effect: ConversationModelChangeEffect,
) {
    let model = ConversationModelId::new("\"".repeat(ConversationModelId::MAX_BYTES)).unwrap();
    let requested = ConversationModelId::new("\\".repeat(ConversationModelId::MAX_BYTES)).unwrap();
    let actor = ActionContext::new(
        "person",
        "panel",
        "\u{1}".repeat(ActionContext::MAX_IDENTITY_BYTES),
    )
    .unwrap();
    let mut listed = state.agents_listing().unwrap();
    listed.agents[0].models[0].model_id = model.as_str().to_owned();
    state.agents.catalog = Some(Arc::new(listed));
    projection.model_selection(
        model.as_str().to_owned(),
        ConversationApprovalMode::Ask,
        effect,
    );
    let mut view = projection.read_with_model_change(Some(ConversationModelChangeView {
        request_id: actor.request_id().to_owned(),
        requested_model: requested.as_str().to_owned(),
        status: ConversationModelChangeStatus::RecoveryRequired,
    }));
    view.messages = (0..40)
        .map(|index| ConversationMessage {
            uploads: Vec::new(),
            artifact: None,
            authentication_required: None,
            usage_limit: None,
            turn_facts: None,
            budget_exhausted: None,
            required_work_failed: None,
            parts: Vec::new(),
            steering_offset: None,
            starts_at: None,
            event_count: 0,
            retained_text: 0,
            execution_id: format!("turn-{index}"),
            turn: 0,
            user_text: "y".repeat(8_000),
            retried: None,
            resumed_from: None,
            resume_attempt: None,
            retry_owed: None,
            retry_at_ms: None,
            attachments: Vec::new(),
            files: Vec::new(),
            app: None,
            agent: None,
            steering_target: None,
            status: ConversationMessageStatus::Completed,
            error: None,
        })
        .collect();
    view.permissions = (0..MAX_LISTED_REVIEWS)
        .map(|index| {
            review_entry(
                &format!("{index:032x}"),
                ConversationReviewKind::App,
                &"\u{1}".repeat(1_000),
            )
        })
        .collect();
    view.questions = (0..MAX_OPEN_QUESTIONS)
        .map(|index| question_entry(&format!("{index:032x}"), &"\u{1}".repeat(1_000)))
        .collect();
    let permissions = serde_json::to_value(&view.permissions).unwrap();
    let questions = serde_json::to_value(&view.questions).unwrap();
    let pending = serde_json::to_value(&view.model_change).unwrap();
    assert!(serde_json::to_vec(&view).unwrap().len() > MAX_VIEW_BYTES);
    let bounded = bound_view(view);
    assert!(serde_json::to_vec(&bounded).unwrap().len() <= MAX_VIEW_BYTES);
    let wire = wire_view(state, bounded, WithoutListing::Unavailable)
        .await
        .unwrap();
    let value = serde_json::to_value(&wire).unwrap();
    assert_eq!(value["permissions"], permissions);
    assert_eq!(value["questions"], questions);
    assert_eq!(value["modelChange"], pending);
    assert_eq!(value["runtime"]["model"], model.as_str());
    assert_eq!(value["runtime"]["modelName"], "Selected model");
    assert_eq!(value["approvalMode"], "ask");
    assert_eq!(
        value["modelChangeEffect"],
        serde_json::to_value(effect).unwrap()
    );
    let response =
        OutgoingMessage::Response(ResponseFrame::success(actor.request_id(), &wire).unwrap());
    let text = response.to_wire_text().unwrap();
    assert!(
        text.len() <= MAX_PAYLOAD_BYTES as usize,
        "catalog-enriched response {} exceeds {} bytes",
        text.len(),
        MAX_PAYLOAD_BYTES
    );
}

// Wire enrichment must not consult credential authorities or open providers.
struct UnusedAuthority;
impl CredentialVerifier for UnusedAuthority {
    fn verify<'a>(
        &'a self,
        _: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        panic!("wire enrichment must not authenticate")
    }
}
impl AccessReader for UnusedAuthority {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        panic!("wire enrichment must not read credentials")
    }
}
impl Clock for UnusedAuthority {
    fn unix_milliseconds(&self) -> u64 {
        1000
    }
}
impl UptimeClock for UnusedAuthority {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

impl OwnerPhonePurposeSource for UnusedAuthority {
    fn owner_phone_purpose<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        _: &'a dyn Clock,
    ) -> PortFuture<'a, Option<OwnerPhonePurpose>> {
        panic!("wire enrichment must not classify credentials")
    }
}

#[tokio::test]
async fn a_schedule_store_failure_fails_the_conversation_view() {
    let mut state = reading_state();
    let projection = reading_projection();

    let (unbound, _, _, _, _) = mode_fixture();
    state.conversation.service = Some(Arc::new(unbound));
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .expect("no schedule database is preference off");
    assert_eq!(
        serde_json::to_value(wire).unwrap()["usageLimitAutoContinue"],
        false
    );
    state
        .conversation
        .service
        .take()
        .unwrap()
        .shutdown()
        .await
        .unwrap();

    let (off, _, _, _, _) = mode_fixture();
    off.bind_scheduled_messages(Arc::new(ScheduleReads::new(false, false, false)));
    state.conversation.service = Some(Arc::new(off));
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .expect("a stored off preference is off");
    assert_eq!(
        serde_json::to_value(wire).unwrap()["usageLimitAutoContinue"],
        false
    );
    state
        .conversation
        .service
        .take()
        .unwrap()
        .shutdown()
        .await
        .unwrap();

    let (preference, _, _, _, _) = mode_fixture();
    preference.bind_scheduled_messages(Arc::new(ScheduleReads::new(true, false, true)));
    state.conversation.service = Some(Arc::new(preference));
    assert!(
        wire_view(&state, projection.read(), WithoutListing::Unavailable)
            .await
            .is_err(),
        "a preference read failure is not preference off"
    );
    state
        .conversation
        .service
        .take()
        .unwrap()
        .shutdown()
        .await
        .unwrap();

    let (open, _, _, _, _) = mode_fixture();
    open.bind_scheduled_messages(Arc::new(ScheduleReads::new(false, true, true)));
    state.conversation.service = Some(Arc::new(open));
    assert!(
        wire_view(&state, projection.read(), WithoutListing::Unavailable)
            .await
            .is_err(),
        "an open-row read failure does not drop auto-resuming"
    );
    state
        .conversation
        .service
        .take()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
}

/// Two separate reads would disagree. The first preference read is `first`.
/// The next preference read is the opposite, and an open row is waiting.
/// The view follows the one snapshot: off publishes no auto-resuming row,
/// and on publishes the row from that same read. A passive view, whose
/// model is no longer listed, publishes the same two facts.
#[tokio::test]
async fn a_conversation_view_reads_the_preference_and_the_schedule_from_one_snapshot() {
    for withdrawn in [false, true] {
        view_snapshot(withdrawn, false, false, false).await;
        view_snapshot(withdrawn, true, true, true).await;
    }
}

async fn view_snapshot(withdrawn: bool, first: bool, expect_enabled: bool, expect_resuming: bool) {
    let mut state = reading_state();
    let mut projection = reading_projection();
    if withdrawn {
        projection.selection(ConversationSelectionView {
            agent: AgentId::CLAUDE,
            model: "withdrawn-model".into(),
            approval_mode: ConversationApprovalMode::Ask,
        });
    }
    let mut view = projection.read();
    view.messages.push(limit_message("turn-1"));
    let (service, _, _, _, _) = mode_fixture();
    let mut reads = ScheduleReads::new(false, false, !first);
    reads.flip_first = Some(first);
    reads.open_row = Some(open_row("turn-1"));
    service.bind_scheduled_messages(Arc::new(reads));
    state.conversation.service = Some(Arc::new(service));
    let wire = wire_view(&state, view, WithoutListing::Unavailable)
        .await
        .expect("one snapshot is readable");
    let json = serde_json::to_value(&wire).unwrap();
    if withdrawn {
        assert_passive(&json, "withdrawn-model");
    }
    assert_eq!(json["usageLimitAutoContinue"], expect_enabled);
    let resuming = json["messages"][0]["usageLimit"].get("autoResuming");
    if expect_resuming {
        assert_eq!(resuming, Some(&json!(true)));
    } else {
        assert!(resuming.is_none(), "{resuming:?}");
    }
    state
        .conversation
        .service
        .take()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
}

fn limit_message(execution_id: &str) -> ConversationMessage {
    ConversationMessage {
        uploads: Vec::new(),
        artifact: None,
        authentication_required: None,
        required_work_failed: None,
        turn_facts: None,
        budget_exhausted: None,
        usage_limit: Some(ConversationUsageLimit {
            provider: ConversationUsageLimitProvider(nessa_protocol::agents::AgentId::CLAUDE),
            recovery: ConversationUsageLimitRecovery::TimedReset,
            resets_at_ms: Some(1_700_000_000_000),
            auto_resuming: None,
            plan_name: None,
            upgrade_url: None,
        }),
        parts: Vec::new(),
        steering_offset: None,
        starts_at: None,
        event_count: 0,
        retained_text: 0,
        execution_id: execution_id.into(),
        turn: 0,
        user_text: String::new(),
        retried: None,
        resumed_from: None,
        resume_attempt: None,
        retry_owed: None,
        retry_at_ms: None,
        attachments: Vec::new(),
        files: Vec::new(),
        app: None,
        agent: None,
        steering_target: None,
        status: ConversationMessageStatus::Failed,
        error: None,
    }
}

fn open_row(causal: &str) -> ScheduledMessage {
    ScheduledMessage {
        command_evidence: None,
        conversation: "11111111-1111-4111-8111-111111111111".into(),
        causal_execution: causal.into(),
        execution_id: "sched-1".into(),
        due_at_ms: 50,
        delivering: false,
        agent: "claude".into(),
        model: "opus".into(),
        prompt: "continue".into(),
        organization_id: "org".into(),
        principal_id: "person".into(),
        surface_id: "desktop".into(),
        action_id: "action".into(),
        initiation: "owner".into(),
        grant_id: None,
        policy_revision: None,
        tools_checked: false,
        retry_failures: 0,
    }
}

fn assert_passive(value: &serde_json::Value, model: &str) {
    assert!(value.get("runtime").is_none(), "{value}");
    assert_eq!(value["model"], model, "{value}");
    let offered: Vec<&str> = value["approvalModes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mode| mode["id"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["ask", "auto", "full"], "{value}");
}

#[tokio::test]
async fn a_selection_whose_model_is_not_listed_is_a_passive_view() {
    let state = reading_state();
    let mut projection = reading_projection();
    projection.selection(ConversationSelectionView {
        agent: AgentId::CLAUDE,
        model: "withdrawn-model".into(),
        approval_mode: ConversationApprovalMode::Ask,
    });
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .unwrap();
    assert_passive(&serde_json::to_value(wire).unwrap(), "withdrawn-model");
}

#[tokio::test]
async fn a_selection_whose_approval_mode_is_not_listed_is_a_passive_view() {
    let state = reading_state();
    let mut projection = reading_projection();
    projection.selection(ConversationSelectionView {
        agent: AgentId::CLAUDE,
        model: "selected-model".into(),
        approval_mode: ConversationApprovalMode::Full,
    });
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .unwrap();
    let value = serde_json::to_value(wire).unwrap();
    assert_passive(&value, "selected-model");
    assert_eq!(value["approvalMode"], "full");
}

#[tokio::test]
async fn no_listing_is_unavailable_for_a_local_read_and_passive_for_a_replica() {
    let mut state = reading_state();
    state.agents.catalog = None;
    assert!(matches!(
        wire_view(
            &state,
            reading_projection().read(),
            WithoutListing::Unavailable
        )
        .await,
        Err(ConversationError::Unavailable)
    ));
    let wire = wire_view(&state, reading_projection().read(), WithoutListing::Passive)
        .await
        .unwrap();
    assert_passive(&serde_json::to_value(wire).unwrap(), "selected-model");
}

fn reading_state() -> ProductRouteState {
    let unused = Arc::new(UnusedAuthority);
    let mut state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("organization").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: unused.clone(),
            owner_phone_purpose: unused.clone(),
            owner_phone_policy: Arc::new(
                crate::conversation::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
            ),
            owner_phone_receivers: None,
            access: unused.clone(),
            clock: unused.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: unused,
            agent_probe: Arc::new(StubAgentProbe::answering(false, false)),
        },
    );
    let catalog: AgentsListResult = serde_json::from_value(json!({
        "agents":[{"agent":"claude","launchSource":"default","defaultModel":"selected-model","models":[{
            "modelId":"selected-model","displayName":"Selected model",
            "maxContextWindowTokens":100000,"reasoning":false,"imageInput":false, "effortLevels": [], "fastMode": false,
            "approvalModes":[{"id":"ask","name":"Ask","description":"Ask first"}]
        }]}],
        "defaultAgent":"claude","nativeHooks":{"claude":"off","codex":"off"}, "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"}, "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef","launchSources":[],"runtimes":[]
    }))
    .unwrap();
    state.agents.catalog = Some(Arc::new(catalog));
    state
}

fn reading_projection() -> Projection {
    let mut projection = Projection::new(
        "11111111-1111-4111-8111-111111111111".into(),
        ConversationCapabilities::read_only(),
        None,
    );
    projection.selection(ConversationSelectionView {
        agent: AgentId::CLAUDE,
        model: "selected-model".into(),
        approval_mode: ConversationApprovalMode::Ask,
    });
    projection
}

/// A schedule store whose reads fail, or return a stored preference.
///
/// `flip_first` makes successive preference reads disagree. The open row is
/// still there. A view that reads both through one snapshot does not publish
/// that disagreement.
struct ScheduleReads {
    fail_preference: bool,
    fail_open: bool,
    enabled: bool,
    flip_first: Option<bool>,
    open_row: Option<ScheduledMessage>,
    reads: AtomicUsize,
}

impl ScheduleReads {
    fn new(fail_preference: bool, fail_open: bool, enabled: bool) -> Self {
        Self {
            fail_preference,
            fail_open,
            enabled,
            flip_first: None,
            open_row: None,
            reads: AtomicUsize::new(0),
        }
    }
}

fn schedule_unavailable<'a, T: Send + 'static>() -> ConversationFuture<'a, T> {
    Box::pin(async { Err(ConversationError::Unavailable) })
}

impl ScheduledMessageStore for ScheduleReads {
    fn command_evidence(
        &self,
        conversation: &str,
        execution: &str,
    ) -> ConversationFuture<'_, Option<ScheduledCommandEvidence>> {
        if self.fail_open {
            return schedule_unavailable();
        }
        let result = match self
            .open_row
            .clone()
            .filter(|row| row.conversation == conversation && row.execution_id == execution)
        {
            Some(row) => row
                .command_evidence
                .map(Some)
                .ok_or(ConversationError::Unavailable),
            None => Ok(None),
        };
        Box::pin(async move { result })
    }

    fn selection_invalidation_causal(
        &self,
        _: SelectionRequest<'_>,
        _: &str,
    ) -> ConversationFuture<'_, Option<String>> {
        Box::pin(async { Ok(None) })
    }

    fn invalidated_selection(&self, _: &str) -> ConversationFuture<'_, Option<SelectionChange>> {
        schedule_unavailable()
    }

    // This double exercises unrelated store behavior; model invalidation has
    // dedicated tests against LocalScheduledMessages.
    fn invalidate_usage_limit(
        &self,
        _: SelectionRequest<'_>,
        _: &str,
        _: Option<&str>,
        _: &crate::conversation::application::PlanToken,
        _: crate::conversation::application::ScheduleActor,
        _: u64,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
    fn preference(&self) -> ConversationFuture<'_, PreferenceReading> {
        if self.fail_preference {
            return schedule_unavailable();
        }
        let enabled = if let Some(first) = self.flip_first {
            let read = self.reads.fetch_add(1, Ordering::SeqCst);
            if read == 0 {
                first
            } else {
                !first
            }
        } else {
            self.enabled
        };
        Box::pin(async move {
            Ok(PreferenceReading {
                enabled,
                revision: 1,
            })
        })
    }
    fn set_preference(&self, _: bool, _: ScheduleActor, _: u64) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn open(&self, _: &str) -> ConversationFuture<'_, Option<ScheduledMessage>> {
        if self.fail_open {
            return schedule_unavailable();
        }
        let row = self.open_row.clone();
        Box::pin(async move { Ok(row) })
    }
    fn accept(&self, _: ScheduleDraft, _: u64) -> ConversationFuture<'_, Option<ScheduledMessage>> {
        schedule_unavailable()
    }
    fn move_due(
        &self,
        _: &str,
        _: &str,
        _: u64,
        _: &PlanToken,
        _: u64,
    ) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn defer_claim(
        &self,
        _: &str,
        _: &str,
        _: u64,
        _: &PlanToken,
        _: u64,
    ) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn cancel_open(
        &self,
        _: &str,
        _: ContinuationCause,
        _: ScheduleActor,
        _: &PlanToken,
        _: u64,
    ) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn claim_due(&self, _: u64, _: usize) -> ConversationFuture<'_, Vec<ScheduledMessage>> {
        schedule_unavailable()
    }
    fn next_due(&self, _: u64) -> ConversationFuture<'_, Option<u64>> {
        schedule_unavailable()
    }
    fn begin_submit(&self, _: &str, _: u64) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn renew_fence(&self, _: &str, _: u64) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn release_submit(&self, _: &str) -> ConversationFuture<'_, ()> {
        schedule_unavailable()
    }
    fn record_preference_decision(
        &self,
        _: bool,
        _: bool,
        _: &[String],
        _: ScheduleActor,
        _: u64,
    ) -> ConversationFuture<'_, RecordedPreference> {
        schedule_unavailable()
    }
    fn settle_installed_preference(&self, _: u64) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn revert_installed_preference(
        &self,
        _: u64,
        _: ScheduleActor,
        _: u64,
    ) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn continued_from(&self, _: &str, _: &str) -> ConversationFuture<'_, Option<String>> {
        Box::pin(async { Ok(None) })
    }
    fn status(&self, _: &str) -> ConversationFuture<'_, Option<String>> {
        schedule_unavailable()
    }
    fn record_outcome(
        &self,
        _: &str,
        _: ScheduleSettlement,
        _: &str,
        _: u64,
    ) -> ConversationFuture<'_, ()> {
        schedule_unavailable()
    }
    fn erase_conversation(&self, _: &str, _: u64) -> ConversationFuture<'_, ()> {
        schedule_unavailable()
    }
    fn defer_submit(&self, _: &str, _: u32, _: u64, _: u64) -> ConversationFuture<'_, bool> {
        schedule_unavailable()
    }
    fn note_reconcile_retry(&self, _: &str, _: u32, _: u64) -> ConversationFuture<'_, ()> {
        schedule_unavailable()
    }
    fn clear_reconcile_retry(&self, _: &str) -> ConversationFuture<'_, ()> {
        schedule_unavailable()
    }
    fn reconcile_retries(
        &self,
    ) -> ConversationFuture<'_, Vec<crate::conversation::application::ReconcileRetry>> {
        schedule_unavailable()
    }
}

#[test]
fn spec_model_070_switch_agent_result_applied_and_not_applied() {
    for (mode, expected) in [
        (None, json!({"requestId":"switch","applied":false})),
        (
            Some(ConversationApprovalMode::Ask),
            json!({"requestId":"switch","applied":true,"approvalMode":"ask"}),
        ),
        (
            Some(ConversationApprovalMode::Auto),
            json!({"requestId":"switch","applied":true,"approvalMode":"auto"}),
        ),
        (
            Some(ConversationApprovalMode::Full),
            json!({"requestId":"switch","applied":true,"approvalMode":"full"}),
        ),
    ] {
        assert_eq!(
            serde_json::to_value(switch_result("switch".into(), mode)).unwrap(),
            expected
        );
    }
}

#[tokio::test]
async fn spec_model_070_selection_changed_send_steer_set_model() {
    use super::{
        conversation_id, error_code, submitted_message, ConversationCaller, ConversationSendParams,
        ConversationSetModelParams, RequestedConversation, SubmissionMode,
    };
    use nessa_auth::domain::PrincipalId;

    let (service, provider, _, _, _) = mode_fixture();
    let chat = "11111111-1111-4111-8111-111111111111";
    let id = conversation_id(chat).unwrap();
    let caller = |action: &str| ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "desktop".into(),
        action_id: action.into(),
        person: None,
    };
    service
        .create(
            id.clone(),
            caller("create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    use nessa_sdk::application::agent_execution::commands::{CreationStorage, MutationOutcome};
    use nessa_sdk::application::agent_execution::sessions::SessionStorage;
    use nessa_sdk::infrastructure::session_storage::RecordStorage;

    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    service.bind_commands(storage.clone());
    for (method, mode, agent, outcome) in [
        (
            "send",
            SubmissionMode::Queue,
            "claude",
            MutationOutcome::ModelChangedBeforeAttempt,
        ),
        (
            "steer",
            SubmissionMode::Steer,
            "codex",
            MutationOutcome::AgentChangedBeforeAttempt,
        ),
    ] {
        let params: ConversationSendParams = serde_json::from_value(json!({
            "conversationId": chat, "requestId": method, "executionId": method, "text": "stale",
            "attachments": [], "files": [], "expectedSelection": {"agent": agent, "model": "second-model"}
        })).unwrap();
        for _ in 0..2 {
            let actor = caller(&params.request_id);
            let failure = service
                .submit_command_for(
                    service.commands().unwrap(),
                    id.clone(),
                    actor.clone(),
                    actor,
                    super::Initiation::owner(),
                    true,
                    params.execution_id.clone(),
                    submitted_message(&params, None).unwrap(),
                    mode,
                    None,
                )
                .await
                .err()
                .expect("stale selection admitted");
            assert_eq!(
                error_code(&super::mutation_failure(failure)).as_str(),
                "selection_changed"
            );
        }
        let lease = storage
            .open_creation("person".into(), method.into(), false)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            lease
                .load_mutation(method)
                .await
                .unwrap()
                .unwrap()
                .outcome(),
            Some(outcome)
        );
    }
    storage.shutdown().await.unwrap();
    let params: ConversationSetModelParams = serde_json::from_value(json!({
        "conversationId": chat, "requestId": "model", "agent": "codex", "model": "second-model"
    }))
    .unwrap();
    let error = service
        .set_model(
            id,
            caller(&params.request_id),
            params.agent.as_deref().and_then(AgentId::parse),
            ConversationModelId::new(params.model).unwrap(),
        )
        .await
        .unwrap_err();
    assert_eq!(error_code(&error).as_str(), "selection_changed");
    assert!(provider.messages.lock().unwrap().is_empty());
    assert!(provider.model_updates.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_070_settled_mode_mismatch_is_distinct_from_an_unsettled_change() {
    use super::{conversation_failure, conversation_id, ConversationCaller, RequestedConversation};
    use nessa_auth::domain::PrincipalId;
    use nessa_sdk::application::agent_execution::providers::ApprovalMode;
    let (service, provider, _, _, _) = mode_fixture();
    let id = conversation_id("11111111-1111-4111-8111-111111111111").unwrap();
    let actor = ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "desktop".into(),
        action_id: "select".into(),
        person: None,
    };
    service
        .create(
            id.clone(),
            ConversationCaller {
                action_id: "create".into(),
                ..actor.clone()
            },
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (changing, _, repository, _, _) = mode_fixture();
    changing
        .create(
            id.clone(),
            ConversationCaller {
                action_id: "create".into(),
                ..actor.clone()
            },
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    repository
        .lose_mode_intent_ack
        .store(true, Ordering::SeqCst);
    provider.no_live_model.store(true, Ordering::SeqCst);
    *provider.target_mode_override.lock().unwrap() = Some(ApprovalMode::Auto);
    for frame in ["first", "retry"] {
        let mismatch = service
            .set_model(
                id.clone(),
                actor.clone(),
                Some(AgentId::CLAUDE),
                ConversationModelId::new("second-model").unwrap(),
            )
            .await
            .unwrap_err();
        let pending = changing
            .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
            .await
            .unwrap_err();
        for (failure, expected) in [
            (mismatch, Some(json!({"selectionOutcome":"notApplied"}))),
            (pending, None),
        ] {
            let outgoing = conversation_failure(frame, failure);
            let response: ResponseFrame =
                serde_json::from_str(&outgoing.to_wire_text().unwrap()).unwrap();
            let error = response.error.unwrap();
            assert_eq!(error.code, "approval_mode_uncertain");
            assert_eq!(error.details, expected);
        }
    }
    changing.shutdown().await.unwrap();
    service.shutdown().await.unwrap();
}
