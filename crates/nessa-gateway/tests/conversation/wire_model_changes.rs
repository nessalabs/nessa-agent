use super::{passive_view_fields, wire_view, ProductRouteState, WithoutListing};
use crate::conversation::application::{
    ConversationError, ConversationFuture, PlanToken, PreferenceReading, RecordedPreference,
    ScheduleActor, ScheduleDraft, ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage,
    ScheduledMessageStore, SelectionChange, SelectionRequest,
};
use crate::conversation::domain::ContinuationCause;
use crate::conversation_test_support::mode_fixture;
use crate::product::ProductDependencies;
use nessa_agent_domain::agent_execution::questions::MAX_OPEN_QUESTIONS;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth::{
    application::{
        ports::{
            AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier,
            PortFuture, VerifiedCredential,
        },
        session::AuthenticatedSession,
    },
    domain::{AudienceId, CredentialId, OrganizationId, ResourceId},
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_pairing::application::pairing::{OwnerPhonePurpose, OwnerPhonePurposeSource};
use nessa_contract_machines::shapes::AgentsListResult;
use nessa_projection::{
    bound_view, question_entry, review_entry, Projection, MAX_LISTED_REVIEWS, MAX_VIEW_BYTES,
};
use nessa_protocol::clock::Clock as UptimeClock;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::ConversationModelChangeEffect;
use nessa_session_view::view::{
    ConversationCapabilities, ConversationMessage, ConversationMessageStatus,
    ConversationModelChangeStatus, ConversationModelChangeView, ConversationReviewKind,
    ConversationRuntime, ConversationSelectionView, ConversationUsageLimit,
    ConversationUsageLimitProvider, ConversationUsageLimitRecovery, RaisedAccess,
};
use nessa_types::agents::AgentId;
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
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            access: unused.clone(),
            clock: unused.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: unused,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    );
    let catalog: AgentsListResult = serde_json::from_value(json!({
        "items":[{"agent":"claude","launchSource":"default","defaultModel":"selected-model","models":[{
            "modelId":"selected-model","displayName":"Selected model",
            "maxContextWindowTokens":100000,"reasoning":false,"imageInput":false, "effortLevels": [], "startLevels": [], "fastMode": false,
            "approvalModes":[{"id":"ask","name":"Ask","description":"Ask first"}]
        }]}],
        "defaultAgent":"claude","nativeHooks":{"claude":"off","codex":"off"}, "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"}, "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef","launchSources":[],"runtimes":[]
    }))
    .unwrap();
    state.agents = Arc::new(crate::product::shown_agents::stand_in::ListedAgents::of(
        catalog,
    ));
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
    let raised = |access: RaisedAccess| {
        let mut view = projection.read();
        view.side_ask = Some(access.ask("a".repeat(32), "Run the tests.".into()));
        view
    };
    for (without_listing, access) in [
        (WithoutListing::Unavailable, RaisedAccess::Auto),
        (WithoutListing::Passive, RaisedAccess::Full),
    ] {
        let wire = wire_view(&state, raised(access), without_listing)
            .await
            .expect("a view with an access request is told");
        let told = wire.side_ask.and_then(|ask| ask.access).unwrap();
        assert_eq!(told.mode, access.mode().as_str());
        assert_eq!(told.grants, access.grants().map(str::to_owned));
    }
    let fields = passive_view_fields(&state, raised(RaisedAccess::Auto)).unwrap();
    assert_eq!(fields["sideAsk"]["access"]["mode"], "auto");
    let wire = wire_view(&state, projection.read(), WithoutListing::Unavailable)
        .await
        .expect("selection is enough for a wire view");
    let value = serde_json::to_value(wire).unwrap();
    assert!(value.get("runtime").is_none());
    assert_eq!(value["agent"], "claude");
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
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            access: unused.clone(),
            clock: unused.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: unused,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    );
    let catalog: AgentsListResult = serde_json::from_value(json!({
        "items":[{"agent":"claude","launchSource":"default","defaultModel":"selected-model","models":[{
            "modelId":"selected-model","displayName":"Selected model",
            "maxContextWindowTokens":100000,"reasoning":false,"imageInput":false, "effortLevels": [], "startLevels": [], "fastMode": false,
            "approvalModes":[{"id":"ask","name":"Ask","description":"Ask first"}]
        }]}],
        "defaultAgent":"claude","nativeHooks":{"claude":"off","codex":"off"}, "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"}, "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef","launchSources":[],"runtimes":[]
    }))
    .unwrap();
    state.agents = Arc::new(crate::product::shown_agents::stand_in::ListedAgents::of(
        catalog,
    ));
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
    let mut listed = state.agents.listed().unwrap();
    listed.items[0].models[0].model_id = model.as_str().to_owned();
    state.agents = Arc::new(crate::product::shown_agents::stand_in::ListedAgents::of(
        listed,
    ));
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
            person_words: Vec::new(),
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
            not_sent: None,
            retry_at_ms: None,
            attachments: Vec::new(),
            files: Vec::new(),
            app: None,
            agent: None,
            plugin: None,
            steering_target: None,
            status: ConversationMessageStatus::Completed,
            error: None,
            plan: None,
            views: Vec::new(),
            press: None,
            display_text: String::new(),
            rule_citations: Vec::new(),
            submitted_at_ms: None,
            started_at_ms: None,
            ended_at_ms: None,
            permission_denials: None,
            human_permission_wait_ms: None,
            usage: None,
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

    let off = mode_service_with_schedule(Arc::new(ScheduleReads::new(false, false, false)));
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

    let preference = mode_service_with_schedule(Arc::new(ScheduleReads::new(true, false, true)));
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

    let open = mode_service_with_schedule(Arc::new(ScheduleReads::new(false, true, true)));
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

fn mode_service_with_schedule(
    reads: Arc<ScheduleReads>,
) -> crate::conversation::application::ConversationService {
    let provider = Arc::new(crate::conversation_test_support::ProviderFactory::default());
    let repository = Arc::new(crate::conversation_test_support::MemoryRepository::default());
    let execution_audit =
        Arc::new(crate::conversation_test_support::RecordingModeExecutionAudit::default());
    let mode_audit = Arc::new(crate::conversation_test_support::RecordingModeAudit::default());
    crate::conversation::application::ConversationService::with_wiring(
        crate::conversation::application::ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: crate::conversation_test_support::mode_agents(provider, execution_audit),
            storage: Arc::new(crate::conversation_test_support::InMemoryStorage::new()),
            metadata: repository,
            mode_audit,
            creation_audit: Arc::new(crate::conversation_test_support::AcceptingCreationAudit),
            file_link_audit: Arc::new(
                crate::conversation_test_support::RecordingFileLinkAudit::default(),
            ),
            turn_origin_audit: Arc::new(
                crate::conversation_test_support::RecordingTurnOriginAudit::default(),
            ),
            deletion_audit: Arc::new(crate::conversation_test_support::AcceptingDeletionAudit),
            attachments: None,
            summaries: Arc::new(crate::conversation_test_support::MemorySummaries::default()),
            listing: Arc::new(crate::conversation_test_support::Unlisted),
            provider_sessions: crate::conversation_test_support::claude_erasers(),
            deletion_budgets: crate::conversation_test_support::DELETION_BUDGETS,
            message_commit_clock: crate::conversation_test_support::runtime_message_commit_clock(),
            clock: Arc::new(crate::conversation_test_support::TestClock),
            environment: crate::conversation_test_support::in_process_environment(),
        },
        crate::conversation::application::ConversationLimits::default(),
        None,
        crate::conversation::application::ConversationWiring {
            scheduled_messages: Some(reads),
            ..Default::default()
        },
    )
    .unwrap()
}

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
    let mut reads = ScheduleReads::new(false, false, !first);
    reads.flip_first = Some(first);
    reads.open_row = Some(open_row("turn-1"));
    let service = mode_service_with_schedule(Arc::new(reads));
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
        person_words: Vec::new(),
        uploads: Vec::new(),
        artifact: None,
        authentication_required: None,
        required_work_failed: None,
        turn_facts: None,
        budget_exhausted: None,
        usage_limit: Some(ConversationUsageLimit {
            provider: ConversationUsageLimitProvider(nessa_types::agents::AgentId::CLAUDE),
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
        not_sent: None,
        retry_at_ms: None,
        attachments: Vec::new(),
        files: Vec::new(),
        app: None,
        agent: None,
        plugin: None,
        steering_target: None,
        plan: None,
        views: Vec::new(),
        press: None,
        status: ConversationMessageStatus::Failed,
        error: None,
        display_text: String::new(),
        rule_citations: Vec::new(),
        submitted_at_ms: None,
        started_at_ms: None,
        ended_at_ms: None,
        permission_denials: None,
        human_permission_wait_ms: None,
        usage: None,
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
    assert_eq!(value["agent"], "claude", "{value}");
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
async fn spec_model_034_passive_view_says_agent() {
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
    state.agents = Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default());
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
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            access: unused.clone(),
            clock: unused.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: unused,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    );
    let catalog: AgentsListResult = serde_json::from_value(json!({
        "items":[{"agent":"claude","launchSource":"default","defaultModel":"selected-model","models":[{
            "modelId":"selected-model","displayName":"Selected model",
            "maxContextWindowTokens":100000,"reasoning":false,"imageInput":false, "effortLevels": [], "startLevels": [], "fastMode": false,
            "approvalModes":[{"id":"ask","name":"Ask","description":"Ask first"}]
        }]}],
        "defaultAgent":"claude","nativeHooks":{"claude":"off","codex":"off"}, "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"}, "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef","launchSources":[],"runtimes":[]
    }))
    .unwrap();
    state.agents = Arc::new(crate::product::shown_agents::stand_in::ListedAgents::of(
        catalog,
    ));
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
    fn continuation(
        &self,
        _: &str,
        _: &str,
    ) -> ConversationFuture<'_, Option<crate::conversation::application::Continuation>> {
        Box::pin(async { Ok(None) })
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
