use std::sync::{Arc, Mutex};

use crate::refused_command::ChatCommand;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_auth_ports::{
    application::{
        group_admin::{GroupClosure, GroupClosureReader},
        ports::{AccessError, Clock},
    },
    domain::{GroupId, OrganizationId, Owner, OwnerRef, PrincipalId},
};
use nessa_conversation_core::project_rules::RuleState;
use nessa_conversation_core::ConversationId;
use nessa_product_values::Applied;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationSummary,
};
use nessa_session_view::view::{
    AskAssumption, AskUndo, AssumptionBasis, AutoPick, DecisionActor, OwnerAsk, OwnerAskChoice,
    OwnerAskKind, Settlement,
};
use nessa_types::agents::AgentId;

use super::{
    format_stale_rule_basis, rule_told_to_agent, DecisionExplainedEvent, DecisionHelperHook,
    RuleChangeOp, RuleChangeRequest, RuleConfirmedEvent, RULE_QUESTION_CONFIRM_LABEL,
    RULE_QUESTION_DECLINE_LABEL,
};
use crate::application::service::reviewing::settle::SettleAttempt;
use crate::application::{
    AgentPlace, ChannelFolders, ConversationAgent, ConversationAgentFuture,
    ConversationAgentSource, ConversationAgents, ConversationCaller, ConversationDependencies,
    ConversationError, ConversationLimits, ConversationRepository, ConversationService,
    ConversationSummaries, FolderRefusal, HelperSettingsChange, HelperSettingsKey,
    StoredRuleSource,
};
use crate::conversation_test_support::{
    claude_erasers, in_process_environment, runtime_message_commit_clock, AcceptingAudit,
    AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit, InMemoryStorage, Provider,
    ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use crate::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelResources, Conversation, Creation,
};
use crate::infrastructure::{
    CedarConversationAccessPolicy, LocalChannelFolders, LocalChannelStore, LocalConversationStore,
};

struct StaticGroupMembership {
    member: PrincipalId,
    group: GroupId,
}

impl GroupClosureReader for StaticGroupMembership {
    fn closure(
        &self,
        _organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        let groups = if principal == &self.member {
            vec![self.group.clone()]
        } else {
            Vec::new()
        };
        Ok(GroupClosure {
            revision: 1,
            groups,
            stands_for: principal
                .as_str()
                .strip_suffix("-window")
                .map(|person| PrincipalId::new(person).unwrap()),
        })
    }
}

#[derive(Default)]
struct RecordingHook {
    explained: Mutex<Vec<DecisionExplainedEvent>>,
    confirmed: Mutex<Vec<RuleConfirmedEvent>>,
}

impl DecisionHelperHook for RecordingHook {
    fn on_decision_explained(&self, event: DecisionExplainedEvent) {
        self.explained.lock().unwrap().push(event);
    }

    fn on_rule_confirmed(&self, event: RuleConfirmedEvent) {
        self.confirmed.lock().unwrap().push(event);
    }
}

type ProjectFile = Arc<Mutex<Option<Result<Vec<u8>, FolderRefusal>>>>;

struct ScriptedFolders {
    local: LocalChannelFolders,
    project_file: ProjectFile,
}

impl ChannelFolders for ScriptedFolders {
    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        self.local.accept_folder(chosen)
    }
    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        self.local.accept_resource(path)
    }
    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal> {
        self.local.make(id)
    }
    fn let_go(&self, id: &ChannelId) -> Result<(), FolderRefusal> {
        self.local.let_go(id)
    }
    fn read_beneath(
        &self,
        folder: &ChannelPath,
        relative: &str,
        most_bytes: usize,
    ) -> Result<Vec<u8>, FolderRefusal> {
        match self.project_file.lock().unwrap().clone() {
            Some(scripted) => scripted.map(|mut bytes| {
                bytes.truncate(most_bytes);
                bytes
            }),
            None => self.local.read_beneath(folder, relative, most_bytes),
        }
    }
}

struct Harness {
    _dir: tempfile::TempDir,
    store: Arc<LocalConversationStore>,
    channels: Arc<LocalChannelStore>,
    provider: Arc<ProviderFactory>,
    service: ConversationService,
    hook: Arc<RecordingHook>,
    now_ms: u64,
    project_file: ProjectFile,
}

struct ChannelAwareAgentSource {
    provider: Arc<ProviderFactory>,
    audit: Arc<dyn nessa_agent_ports::agent_execution::executions::ExecutionAudit>,
}

impl ChannelAwareAgentSource {
    fn agent(&self, model: &str, mode: ConversationApprovalMode) -> ConversationAgent {
        let approval = match mode {
            ConversationApprovalMode::Ask => {
                nessa_agent_ports::agent_execution::providers::ApprovalMode::Ask
            }
            ConversationApprovalMode::Auto => {
                nessa_agent_ports::agent_execution::providers::ApprovalMode::Auto
            }
            ConversationApprovalMode::Full => {
                nessa_agent_ports::agent_execution::providers::ApprovalMode::Full
            }
        };
        ConversationAgent {
            workspace: None,
            provider: Arc::new(
                Provider::new(Arc::clone(&self.provider))
                    .with_mode(approval)
                    .with_model(model),
            ),
            execution_audit: Arc::clone(&self.audit),
            reserved_output_tokens: 4096,
            readiness: None,
            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
        }
    }
}

impl ConversationAgentSource for ChannelAwareAgentSource {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        let found =
            (agent == AgentId::CLAUDE).then(|| self.agent("test", ConversationApprovalMode::Ask));
        Box::pin(async move { Ok(found) })
    }

    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        let found = (agent == AgentId::CLAUDE).then(|| self.agent(model, mode));
        Box::pin(async move { Ok(found) })
    }

    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        _place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        let found = (agent == AgentId::CLAUDE).then(|| self.agent(model, mode));
        Box::pin(async move { Ok(found) })
    }
}

struct DenyRuleChangeCommits {
    inner: CedarConversationAccessPolicy,
}

impl crate::application::ConversationAccessPolicyEvaluator for DenyRuleChangeCommits {
    fn evaluate(
        &self,
        ask: &crate::application::access_policy::AccessAsk<'_>,
    ) -> crate::application::access_policy::AccessDecision {
        if ask.action == crate::application::access_policy::AccessAction::RuleChange
            && ask.request.rule_change.is_some_and(|fact| {
                matches!(
                    fact.operation,
                    RuleChangeOp::Confirm | RuleChangeOp::Decline
                )
            })
        {
            return crate::application::access_policy::AccessDecision::Deny(
                crate::application::AccessDenial::Forbidden {
                    policies: Vec::new(),
                },
            );
        }
        self.inner.evaluate(ask)
    }
}

fn harness(member: Option<(PrincipalId, GroupId)>) -> Harness {
    harness_inner(member, false)
}

fn harness_denying_rule_commits() -> Harness {
    harness_inner(None, true)
}

fn harness_inner(member: Option<(PrincipalId, GroupId)>, deny_rule_commits: bool) -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let mut cedar = CedarConversationAccessPolicy::new().unwrap();
    let group_reader: Option<Arc<dyn GroupClosureReader>> = if let Some((member, group)) = member {
        let reader: Arc<dyn GroupClosureReader> = Arc::new(StaticGroupMembership { member, group });
        cedar = cedar.with_groups(Arc::clone(&reader));
        Some(reader)
    } else {
        None
    };
    let policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator> =
        if deny_rule_commits {
            Arc::new(DenyRuleChangeCommits { inner: cedar })
        } else {
            Arc::new(cedar)
        };
    let store = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(Arc::clone(&policy)),
    );
    let channels = Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
    let provider = Arc::new(ProviderFactory::default());
    let clock = Arc::new(TestClock);
    let now_ms = clock.unix_milliseconds();
    let agents = ConversationAgents::from_source(
        std::collections::HashSet::from([AgentId::CLAUDE]),
        AgentId::CLAUDE,
        Arc::new(ChannelAwareAgentSource {
            provider: Arc::clone(&provider),
            audit: Arc::new(AcceptingAudit),
        }),
    )
    .unwrap();
    let project_file = Arc::new(Mutex::new(None));
    let folders = Arc::new(ScriptedFolders {
        local: LocalChannelFolders::with_system(dir.path(), None, vec![]).unwrap(),
        project_file: Arc::clone(&project_file),
    });
    let hook = Arc::new(RecordingHook::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents,
            storage: Arc::new(InMemoryStorage::new()),
            metadata: store.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: store.clone(),
            listing: store.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: claude_erasers(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: runtime_message_commit_clock(),
            clock,
            environment: in_process_environment(),
        },
        ConversationLimits::default(),
        Some(
            if cfg!(windows) {
                "C:/workspace"
            } else {
                "/workspace"
            }
            .into(),
        ),
        crate::application::ConversationWiring {
            group_closure: group_reader,
            channels: Some(crate::application::ChannelsWiring {
                store: channels.clone(),
                folders,
            }),
            decision_helper_hook: Some(hook.clone()),
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    Harness {
        _dir: dir,
        store,
        channels,
        provider,
        service,
        hook,
        now_ms,
        project_file,
    }
}

fn caller(org: &str, principal: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new(org).unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "desktop".into(),
        action_id: action.into(),
        person: None,
    }
}

async fn create_conversation(
    store: &LocalConversationStore,
    id: &ConversationId,
    owner: Owner,
    principal: PrincipalId,
    now_ms: u64,
) {
    let creation = Creation::new(
        owner,
        principal,
        "desktop".into(),
        format!("create-{id}"),
        now_ms.saturating_sub(1_000),
    )
    .unwrap();
    let conversation = Conversation::new(
        id.clone(),
        creation,
        AgentId::parse("claude").unwrap(),
        ConversationModelId::new("claude-sonnet-4").unwrap(),
        ConversationApprovalMode::Auto,
    );
    ConversationRepository::create(store, conversation)
        .await
        .unwrap();
}

async fn create_helper_conversation(
    store: &LocalConversationStore,
    org: &str,
    principal: &str,
    now_ms: u64,
) -> ConversationId {
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let owner = Owner::person(
        OrganizationId::new(org).unwrap(),
        PrincipalId::new(principal).unwrap(),
    );
    let creation = Creation::new(
        owner,
        PrincipalId::new(principal).unwrap(),
        "decision-helper".into(),
        format!("helper-create-{id}"),
        now_ms.saturating_sub(1_000),
    )
    .unwrap();
    let conversation = Conversation::new(
        id.clone(),
        creation,
        AgentId::parse("claude").unwrap(),
        ConversationModelId::new("claude-sonnet-4").unwrap(),
        ConversationApprovalMode::Ask,
    )
    .with_role(crate::domain::ConversationRole::DecisionHelper);
    ConversationRepository::create(store, conversation)
        .await
        .unwrap();
    id
}

fn sample_ask(
    ask_id: &str,
    assumptions: Vec<AskAssumption>,
    auto_pick: Option<AutoPick>,
    asked_at_ms: u64,
) -> OwnerAsk {
    OwnerAsk {
        ask_id: ask_id.to_owned(),
        question: "Use event ordering?".into(),
        choices: vec![
            OwnerAskChoice {
                label: "Keep order".into(),
                consequence: "Takes an extra day.".into(),
                undo: Some(AskUndo::Easy),
                effort: None,
                pros: Vec::new(),
                cons: Vec::new(),
                detail: None,
                picks: None,
            },
            OwnerAskChoice {
                label: "Fast path".into(),
                consequence: "Reorders events.".into(),
                undo: Some(AskUndo::Costly),
                effort: None,
                pros: Vec::new(),
                cons: Vec::new(),
                detail: None,
                picks: None,
            },
        ],
        recommended: 0,
        reason: "Safer default.".into(),
        asked_at_ms,
        shown_at_ms: Some(asked_at_ms),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick,
        background: None,
        steps: Vec::new(),
        assumptions,
        asked_of: Some("owner".into()),
        kind: OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    }
}

#[tokio::test]
async fn spec_prul_001_rule_records_history_and_private_reason_isolation() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000101").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org.clone(), owner.clone()),
        owner.clone(),
        h.now_ms,
    )
    .await;

    let ask_id = "1".repeat(32);
    let ask = sample_ask(&ask_id, Vec::new(), None, h.now_ms.saturating_sub(500));
    let summary = ConversationSummary::after_asking(None, ask).answering(
        Some(&ask_id),
        "Fast path",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(h.store.as_ref(), &chat, summary, "default", Some("owner"))
        .await
        .unwrap();

    let private_reason = "Private CEO budget constraint never shared";
    h.service
        .explain_decision(
            caller("org", "owner", "explain-1"),
            Some(chat.clone()),
            ask_id.clone(),
            private_reason.into(),
        )
        .await
        .unwrap();

    let created = h
        .service
        .change_rule(
            caller("org", "owner", "confirm-1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Keep the order of money events".into()),
                source: Some(StoredRuleSource {
                    kind: "decision_ask".into(),
                    label: "From a decision".into(),
                    ask_id: Some(ask_id.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();
    let rule = created.rule.expect("confirmed rule");
    assert_eq!(rule.rev, 1);
    assert_eq!(rule.state, RuleState::Confirmed);
    assert_eq!(rule.history.len(), 1);
    assert_eq!(rule.history[0].action, "confirm");

    let edited = h
        .service
        .change_rule(
            caller("org", "owner", "edit-1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Keep the order of money events, even when it costs a day".into()),
                source: None,
            },
        )
        .await
        .unwrap();
    let edited_rule = edited.rule.unwrap();
    assert_eq!(edited_rule.rev, 2);
    assert_eq!(edited_rule.history.len(), 2);
    assert_eq!(edited_rule.history[1].action, "edit");

    let retired = h
        .service
        .change_rule(
            caller("org", "owner", "retire-1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Retire,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(2),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap();
    let retired_rule = retired.rule.unwrap();
    assert_eq!(retired_rule.rev, 3);
    assert_eq!(retired_rule.state, RuleState::Retired);
    assert_eq!(retired_rule.history.len(), 3);
    assert_eq!(retired_rule.history[2].action, "retire");

    let decision = ConversationSummaries::decision_by_ask(h.store.as_ref(), Some(&chat), &ask_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(decision.reason.as_deref(), Some(private_reason));

    let all_rules = h
        .service
        .project_rules(
            caller("org", "owner", "read-1"),
            "default".into(),
            None,
            true,
            true,
        )
        .await
        .unwrap();
    let serialized = format!("{:?}", all_rules);
    assert!(
        !serialized.contains(private_reason),
        "[PRUL-001|service|reason-never-in-shared-rule] private reason leaked into shared rule records"
    );
}

#[tokio::test]
async fn spec_prul_002_group_member_edits_retires_and_posts_chat() {
    let org = OrganizationId::new("org").unwrap();
    let member = PrincipalId::new("kai").unwrap();
    let team = GroupId::new("team").unwrap();
    let h = harness(Some((member.clone(), team.clone())));

    let channel_id = ChannelId::from_random([9; 10]);
    let group_owner = Owner::new(org.clone(), OwnerRef::Group(team));
    let channel = Channel::new(
        channel_id.clone(),
        group_owner.clone(),
        ChannelParts {
            name: ChannelName::new("payments").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(h._dir.path().to_path_buf()).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("test").unwrap(),
                mode: ConversationApprovalMode::Auto,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "req-ch".into(),
        h.now_ms,
    )
    .unwrap();
    let coord_id = channel.coordinator_id();
    crate::application::ChannelStore::create(h.channels.as_ref(), channel)
        .await
        .unwrap();
    h.service
        .create(
            coord_id.clone(),
            caller("org", "kai", "create-group-coord"),
            crate::application::RequestedConversation {
                agent: None,
                model: None,
                approval_mode: None,
                environment: None,
                channel: Some(channel_id.clone()),
                begun_by: None,
                fork: false,
                side_of: None,
                effort: None,
                base: None,
                about: None,
                is_placed: false,
                starts_with: None,
            },
        )
        .await
        .unwrap();

    let helper_confirm = h
        .service
        .change_rule_as_helper(
            caller("org", "kai", "helper-confirm"),
            &create_helper_conversation(&h.store, "org", "kai", 2_000_000).await,
            RuleChangeRequest {
                project_id: channel_id.as_str().into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Helper cannot commit".into()),
                source: None,
            },
        )
        .await;
    assert!(
        matches!(helper_confirm, Err(ConversationError::ChannelNotFound)),
        "[PRUL-002|service|cedar-rule-change-matrix] helper confirm must be refused"
    );

    let proposed = h
        .service
        .change_rule_as_helper(
            caller("org", "kai", "helper-propose"),
            &create_helper_conversation(&h.store, "org", "kai", 2_000_000).await,
            RuleChangeRequest {
                project_id: channel_id.as_str().into(),
                op: RuleChangeOp::Propose,
                rule_id: None,
                proposal_id: None,
                base_rev: Some(0),
                text: Some("Always use idempotency keys on charges".into()),
                source: None,
            },
        )
        .await
        .unwrap();
    let proposal = proposed.proposal.expect("helper proposal");

    let outsider = h
        .service
        .change_rule(
            caller("org", "outsider", "outsider-confirm"),
            RuleChangeRequest {
                project_id: channel_id.as_str().into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: Some(proposal.proposal.id.clone()),
                base_rev: Some(0),
                text: None,
                source: None,
            },
        )
        .await;
    assert!(matches!(outsider, Err(ConversationError::ChannelNotFound)));

    let accepted = h
        .service
        .change_rule(
            caller("org", "kai", "member-accept"),
            RuleChangeRequest {
                project_id: channel_id.as_str().into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: Some(proposal.proposal.id.clone()),
                base_rev: Some(0),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap();
    let rule = accepted.rule.unwrap();
    assert_eq!(rule.rev, 1);

    let edited = h
        .service
        .change_rule(
            caller("org", "kai", "member-edit"),
            RuleChangeRequest {
                project_id: channel_id.as_str().into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Always use idempotency keys on charges and refunds".into()),
                source: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(edited.rule.unwrap().rev, 2);

    let retired = h
        .service
        .change_rule(
            caller("org", "kai", "member-retire"),
            RuleChangeRequest {
                project_id: channel_id.as_str().into(),
                op: RuleChangeOp::Retire,
                rule_id: Some(rule.id),
                proposal_id: None,
                base_rev: Some(2),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(retired.rule.unwrap().state, RuleState::Retired);

    let group_view = h
        .service
        .read(coord_id, caller("org", "kai", "read-group-coord"))
        .await
        .unwrap();
    let group_notes: Vec<&str> = group_view
        .notes
        .iter()
        .map(|note| note.text.as_str())
        .collect();
    assert!(
        group_notes
            .iter()
            .any(|text| text.contains("Rule added (rev 1)")),
        "expected group confirm line in project chat, got {group_notes:?}"
    );
    assert!(
        group_notes
            .iter()
            .any(|text| text.contains("Rule updated (rev 2)")),
        "expected group edit line in project chat, got {group_notes:?}"
    );
    assert!(
        group_notes
            .iter()
            .any(|text| text.contains("Rule retired (rev 3)")),
        "expected group retire line in project chat, got {group_notes:?}"
    );
}

#[tokio::test]
async fn spec_prul_003_cas_rejects_stale_proposal_and_edit() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000301").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org, owner.clone()),
        owner,
        h.now_ms,
    )
    .await;

    let rule = h
        .service
        .change_rule(
            caller("org", "owner", "c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Original wording".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    let proposal = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "p1"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Propose,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Helper wording".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .proposal
        .unwrap();

    let edited = h
        .service
        .change_rule(
            caller("org", "owner", "e1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Person edited first".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(edited.rev, 2);

    let read = h
        .service
        .project_rules(
            caller("org", "owner", "r1"),
            "default".into(),
            None,
            false,
            false,
        )
        .await
        .unwrap();
    assert_eq!(read.proposals.len(), 1);
    assert!(
        read.proposals[0].stale,
        "[PRUL-003|service|stale-proposal-refused] proposal must be flagged stale"
    );

    let accept_stale = h
        .service
        .change_rule(
            caller("org", "owner", "a1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: Some(proposal.proposal.id),
                base_rev: Some(1),
                text: None,
                source: None,
            },
        )
        .await;
    assert!(matches!(accept_stale, Err(ConversationError::RuleStale)));

    let edit_stale = h
        .service
        .change_rule(
            caller("org", "owner", "e2"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Lost edit attempt".into()),
                source: None,
            },
        )
        .await;
    assert!(matches!(edit_stale, Err(ConversationError::RuleStale)));

    let after = h
        .service
        .project_rules(
            caller("org", "owner", "r2"),
            "default".into(),
            None,
            false,
            false,
        )
        .await
        .unwrap();
    assert_eq!(after.rules[0].rev, 2);
    assert_eq!(after.rules[0].text, "Person edited first");
}

#[tokio::test]
async fn spec_prul_004_project_rules_read_and_per_turn_injection() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000401").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org, owner.clone()),
        owner,
        h.now_ms,
    )
    .await;

    let rule = h
        .service
        .change_rule(
            caller("org", "owner", "c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Never skip database migrations".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    assert_eq!(h.hook.confirmed.lock().unwrap().len(), 1);
    assert_eq!(h.hook.confirmed.lock().unwrap()[0].rule_id, rule.id);

    let (proj, agent_rules) = h.service.project_rules_for_agent(&chat).await.unwrap();
    assert_eq!(proj, "default");
    assert_eq!(agent_rules.len(), 1);
    assert_eq!(agent_rules[0].id, rule.id);
    assert_eq!(agent_rules[0].rev, 1);

    let contexts = h
        .service
        .confirmed_project_rule_contexts(&chat)
        .await
        .unwrap();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0].id(), rule.id);
    assert_eq!(contexts[0].rev(), 1);
    assert_eq!(contexts[0].text(), "Never skip database migrations");
}

#[tokio::test]
async fn spec_prul_005_ask_owner_validates_cited_rule_revision() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000501").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org, owner.clone()),
        owner.clone(),
        h.now_ms,
    )
    .await;

    let rule = h
        .service
        .change_rule(
            caller("org", "owner", "c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Keep ledger events ordered".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    let current_ask = sample_ask(
        &"a".repeat(32),
        vec![AskAssumption {
            text: "Ledger events stay ordered".into(),
            basis: AssumptionBasis::Rule {
                id: rule.id.clone(),
                rev: 1,
            },
        }],
        None,
        h.now_ms,
    );
    h.service
        .ask_owner(&chat, &owner, current_ask)
        .await
        .expect("ask citing current rev=1 must succeed");

    h.service
        .change_rule(
            caller("org", "owner", "e1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Keep ledger events strictly ordered by UTC".into()),
                source: None,
            },
        )
        .await
        .unwrap();

    let stale_ask_id = "b".repeat(32);
    let stale_ask = sample_ask(
        &stale_ask_id,
        vec![AskAssumption {
            text: "Ledger events stay ordered".into(),
            basis: AssumptionBasis::Rule {
                id: rule.id.clone(),
                rev: 1,
            },
        }],
        None,
        h.now_ms,
    );
    let err = h
        .service
        .ask_owner(&chat, &owner, stale_ask)
        .await
        .expect_err("ask citing stale rev=1 must be refused");
    match err {
        ConversationError::StaleRuleBasis(refusal) => {
            assert_eq!(refusal.rule_id, rule.id);
            assert_eq!(refusal.cited_rev, 1);
            assert_eq!(refusal.current_state, Some(RuleState::Confirmed));
            assert_eq!(refusal.current_rev, Some(2));
            assert_eq!(
                refusal.current_text.as_deref(),
                Some("Keep ledger events strictly ordered by UTC")
            );
            let wire = format_stale_rule_basis(&refusal);
            assert_eq!(wire["error"], "stale_rule_basis");
            assert_eq!(wire["currentRev"], 2);
            assert_eq!(
                wire["currentText"],
                "Keep ledger events strictly ordered by UTC"
            );
        }
        other => panic!("expected StaleRuleBasis, got {other:?}"),
    }
    assert!(
        ConversationSummaries::decision_by_ask(h.store.as_ref(), Some(&chat), &stale_ask_id)
            .await
            .unwrap()
            .is_none(),
        "refused stale-basis ask must never be persisted"
    );

    h.service
        .change_rule(
            caller("org", "owner", "r1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Retire,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(2),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap();

    let retired_ask = sample_ask(
        &"c".repeat(32),
        vec![AskAssumption {
            text: "Retired rule".into(),
            basis: AssumptionBasis::Rule {
                id: rule.id.clone(),
                rev: 2,
            },
        }],
        None,
        h.now_ms,
    );
    let err = h
        .service
        .ask_owner(&chat, &owner, retired_ask)
        .await
        .expect_err("ask citing retired rule must be refused");
    assert!(matches!(
        err,
        ConversationError::StaleRuleBasis(refusal)
            if refusal.current_state == Some(RuleState::Retired)
    ));
}

#[tokio::test]
async fn spec_prul_006_auto_pick_refused_after_rule_change() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000601").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org, owner.clone()),
        owner.clone(),
        h.now_ms,
    )
    .await;

    let rule = h
        .service
        .change_rule(
            caller("org", "owner", "c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Prefer reversible rollouts".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    h.service
        .set_helper_settings(
            caller("org", "owner", "screen-off"),
            None,
            HelperSettingsChange::Set {
                key: HelperSettingsKey::Screen,
                value: false,
            },
            1,
        )
        .await
        .unwrap();
    let ask_id = "d".repeat(32);
    let ask = sample_ask(
        &ask_id,
        vec![AskAssumption {
            text: "Reversible rollout preferred".into(),
            basis: AssumptionBasis::Rule {
                id: rule.id.clone(),
                rev: 1,
            },
        }],
        Some(AutoPick::Allowed),
        h.now_ms.saturating_sub(600_000),
    );
    h.service
        .ask_owner(&chat, &owner, ask.clone())
        .await
        .unwrap();

    let record = ConversationRepository::load(h.store.as_ref(), &chat)
        .await
        .unwrap()
        .unwrap();
    let owner_caller = caller("org", "owner", "auto-check");
    assert!(h
        .service
        .auto_pick_due(&record, &ask, &owner_caller, false)
        .await
        .unwrap()
        .is_some());

    h.service
        .change_rule(
            caller("org", "owner", "e1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Require manual sign-off for all rollouts".into()),
                source: None,
            },
        )
        .await
        .unwrap();

    assert!(
        h.service
            .auto_pick_due(&record, &ask, &owner_caller, false)
            .await
            .unwrap()
            .is_none(),
        "[PRUL-006|service|auto-pick-refused-on-stale-rule] auto_pick_due must be None after rule change"
    );

    let auto_attempt = h
        .service
        .settle_waiting_ask(
            &chat,
            SettleAttempt {
                settlement: Settlement::decided(DecisionActor::AutoPick),
                caller: &owner_caller,
                initiator: &Initiator::Owner,
                expected: Some(&ask_id),
                text: "Keep order",
                voice_grant_id: None,
            },
        )
        .await
        .unwrap();
    assert!(auto_attempt.is_none());

    let person_attempt = h
        .service
        .settle_waiting_ask(
            &chat,
            SettleAttempt {
                settlement: Settlement::decided(DecisionActor::Pill),
                caller: &owner_caller,
                initiator: &Initiator::Owner,
                expected: Some(&ask_id),
                text: "Keep order",
                voice_grant_id: None,
            },
        )
        .await
        .unwrap();
    assert!(person_attempt.is_some());
}

#[tokio::test]
async fn spec_prul_007_rule_questions_lifecycle_and_setting() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000701").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org.clone(), owner.clone()),
        owner.clone(),
        h.now_ms,
    )
    .await;

    let fact_ask_id = "2".repeat(32);
    let fact_ask = sample_ask(
        &fact_ask_id,
        vec![AskAssumption {
            text: "Observed in config".into(),
            basis: AssumptionBasis::Fact,
        }],
        None,
        h.now_ms,
    );
    let fact_summary = ConversationSummary::after_asking(None, fact_ask).answering(
        Some(&fact_ask_id),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(
        h.store.as_ref(),
        &chat,
        fact_summary,
        "default",
        Some("owner"),
    )
    .await
    .unwrap();

    let no_guess_err = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-no-guess"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Always keep strict ordering".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(fact_ask_id),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(
        no_guess_err,
        Err(ConversationError::RuleQuestionNotAllowed)
    ));

    let guess_ask_1 = "3".repeat(32);
    let ask1 = sample_ask(
        &guess_ask_1,
        vec![AskAssumption {
            text: "Always keep strict ordering".into(),
            basis: AssumptionBasis::Guess,
        }],
        None,
        h.now_ms,
    );
    let summary1 = ConversationSummary::after_asking(None, ask1).answering(
        Some(&guess_ask_1),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(h.store.as_ref(), &chat, summary1, "default", Some("owner"))
        .await
        .unwrap();

    let opened = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-1"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Always keep strict ordering".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(guess_ask_1.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();
    let rule_q_ask_id = opened.ask_id.expect("rule question ask id");

    let overview = h
        .service
        .decision_overview(caller("org", "owner", "ov-1"), Some("default".into()))
        .await
        .unwrap();
    assert_eq!(
        overview.next_question.as_ref().map(|q| q.ask_id.as_str()),
        Some(rule_q_ask_id.as_str())
    );
    assert_eq!(overview.guesses.len(), 1);
    assert_eq!(overview.guesses[0].count, 1);

    let guess_ask_2 = "4".repeat(32);
    let chat2 = ConversationId::new("00000000-0000-4000-8000-000000000702").unwrap();
    create_conversation(
        &h.store,
        &chat2,
        Owner::person(org.clone(), owner.clone()),
        owner.clone(),
        h.now_ms,
    )
    .await;
    let ask2 = sample_ask(
        &guess_ask_2,
        vec![AskAssumption {
            text: "Always keep strict ordering".into(),
            basis: AssumptionBasis::Guess,
        }],
        None,
        h.now_ms,
    );
    let summary2 = ConversationSummary::after_asking(None, ask2).answering(
        Some(&guess_ask_2),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(h.store.as_ref(), &chat2, summary2, "default", Some("owner"))
        .await
        .unwrap();

    let second_while_open = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-2-blocked"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Another rule question".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(guess_ask_2.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(
        second_while_open,
        Err(ConversationError::RuleQuestionNotAllowed)
    ));

    let loaded_summary = ConversationSummaries::load(h.store.as_ref(), &chat)
        .await
        .unwrap()
        .unwrap();
    let declined_summary = loaded_summary.answering(
        Some(&rule_q_ask_id),
        RULE_QUESTION_DECLINE_LABEL,
        Settlement::decided(DecisionActor::Pill),
        h.now_ms + 1_000,
    );
    h.service
        .record_summary(&chat, declined_summary, Some("owner"))
        .await
        .unwrap();

    let all_rules = h
        .service
        .project_rules(
            caller("org", "owner", "r-dec"),
            "default".into(),
            None,
            true,
            false,
        )
        .await
        .unwrap();
    assert!(all_rules
        .rules
        .iter()
        .any(|rule| rule.state == RuleState::Declined));

    let after_decline = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-after-decline"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Always keep strict ordering".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(guess_ask_2.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(
        after_decline,
        Err(ConversationError::RuleQuestionNotAllowed)
    ));

    let updated_helper = h
        .service
        .set_helper_settings(
            caller("org", "owner", "helper-off"),
            None,
            HelperSettingsChange::Set {
                key: HelperSettingsKey::RuleQuestions,
                value: false,
            },
            1,
        )
        .await
        .unwrap();
    assert!(!updated_helper.defaults.rule_questions);
    assert_eq!(updated_helper.rev, 2);

    let stale_helper = h
        .service
        .set_helper_settings(
            caller("org", "owner", "helper-stale"),
            None,
            HelperSettingsChange::Set {
                key: HelperSettingsKey::RuleQuestions,
                value: true,
            },
            1,
        )
        .await;
    assert!(matches!(stale_helper, Err(ConversationError::RuleStale)));

    let blocked_by_setting = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-setting-off"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("A brand new topic".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(guess_ask_2),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(
        blocked_by_setting,
        Err(ConversationError::RuleQuestionNotAllowed)
    ));
}

#[tokio::test]
async fn spec_prul_008_rule_change_pushes_refresh_and_explain_hook() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000801").unwrap();
    create_conversation(
        &h.store,
        &chat,
        Owner::person(org.clone(), owner.clone()),
        owner,
        h.now_ms,
    )
    .await;

    let mut rx = h.service.subscribe_rule_changes();
    let rule = h
        .service
        .change_rule(
            caller("org", "owner", "push-c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Refresh open pages on rule change".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    let notice = rx.try_recv().expect("rule change notice broadcast");
    assert_eq!(notice.organization_id, org);
    assert_eq!(notice.project_id, "default");
    assert_eq!(notice.rule_id.as_deref(), Some(rule.id.as_str()));
    assert_eq!(notice.rev, 1);

    let ask_id = "5".repeat(32);
    let ask = sample_ask(&ask_id, Vec::new(), None, h.now_ms.saturating_sub(500));
    let summary = ConversationSummary::after_asking(None, ask).answering(
        Some(&ask_id),
        "Fast path",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(h.store.as_ref(), &chat, summary, "default", Some("owner"))
        .await
        .unwrap();

    h.service
        .explain_decision(
            caller("org", "owner", "exp-hook"),
            Some(chat),
            ask_id.clone(),
            "Need speed this sprint".into(),
        )
        .await
        .unwrap();

    {
        let explained = h.hook.explained.lock().unwrap();
        assert_eq!(explained.len(), 1);
        assert_eq!(explained[0].ask_id, ask_id);
        assert_eq!(explained[0].reason, "Need speed this sprint");
    }

    ConversationSummaries::delete_project_decisions(h.store.as_ref(), &org, "default")
        .await
        .unwrap();
    let remaining = ConversationSummaries::list_project_rules(
        h.store.as_ref(),
        &org,
        "default",
        "owner",
        true,
        true,
    )
    .await
    .unwrap();
    assert!(remaining.is_empty());
}

#[tokio::test]
async fn spec_prul_001_default_project_multi_user_isolation() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let alice = PrincipalId::new("alice").unwrap();
    let bob = PrincipalId::new("bob").unwrap();
    let alice_chat = ConversationId::new("00000000-0000-4000-8000-000000001101").unwrap();
    let bob_chat = ConversationId::new("00000000-0000-4000-8000-000000001102").unwrap();
    create_conversation(
        &h.store,
        &alice_chat,
        Owner::person(org.clone(), alice.clone()),
        alice.clone(),
        h.now_ms,
    )
    .await;
    create_conversation(
        &h.store,
        &bob_chat,
        Owner::person(org.clone(), bob.clone()),
        bob.clone(),
        h.now_ms,
    )
    .await;

    let mut rx = h.service.subscribe_rule_changes();
    let alice_rule = h
        .service
        .change_rule(
            caller("org", "alice", "alice-c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Alice personal default rule".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(alice_rule.project_id, "default");

    let notice = rx.try_recv().expect("alice notice");
    assert_eq!(notice.project_id, "default");
    assert_eq!(notice.owner_principal.as_ref(), Some(&alice));

    let bob_rules = h
        .service
        .project_rules(
            caller("org", "bob", "bob-r1"),
            "default".into(),
            None,
            true,
            true,
        )
        .await
        .unwrap();
    assert!(bob_rules.rules.is_empty());
    assert!(bob_rules.proposals.is_empty());

    let bob_edit = h
        .service
        .change_rule(
            caller("org", "bob", "bob-e1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(alice_rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Bob overwrite attempt".into()),
                source: None,
            },
        )
        .await;
    assert!(matches!(bob_edit, Err(ConversationError::RuleNotFound)));

    let bob_retire = h
        .service
        .change_rule(
            caller("org", "bob", "bob-ret1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Retire,
                rule_id: Some(alice_rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: None,
                source: None,
            },
        )
        .await;
    assert!(matches!(bob_retire, Err(ConversationError::RuleNotFound)));

    let bob_contexts = h
        .service
        .confirmed_project_rule_contexts(&bob_chat)
        .await
        .unwrap();
    assert!(bob_contexts.is_empty());
    let (_, bob_agent_rules) = h.service.project_rules_for_agent(&bob_chat).await.unwrap();
    assert!(bob_agent_rules.is_empty());

    let bob_overview = h
        .service
        .decision_overview(caller("org", "bob", "bob-ov"), None)
        .await
        .unwrap();
    assert_eq!(bob_overview.totals.rules, 0);
    assert!(bob_overview.proposals.is_empty());

    let alice_ask_id = "a".repeat(32);
    let alice_summary = ConversationSummary::after_asking(
        None,
        sample_ask(
            &alice_ask_id,
            vec![AskAssumption {
                text: "Alice guess".into(),
                basis: AssumptionBasis::Guess,
            }],
            None,
            h.now_ms,
        ),
    )
    .answering(
        Some(&alice_ask_id),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(
        h.store.as_ref(),
        &alice_chat,
        alice_summary,
        "default",
        Some("alice"),
    )
    .await
    .unwrap();

    let bob_ask_id = "b".repeat(32);
    let bob_summary = ConversationSummary::after_asking(
        None,
        sample_ask(
            &bob_ask_id,
            vec![AskAssumption {
                text: "Bob guess".into(),
                basis: AssumptionBasis::Guess,
            }],
            None,
            h.now_ms,
        ),
    )
    .answering(
        Some(&bob_ask_id),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(
        h.store.as_ref(),
        &bob_chat,
        bob_summary,
        "default",
        Some("bob"),
    )
    .await
    .unwrap();

    let alice_q = h
        .service
        .change_rule_as_helper(
            caller("org", "alice", "alice-q1"),
            &create_helper_conversation(&h.store, "org", "alice", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Alice default rule question".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(alice_ask_id),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();
    assert!(alice_q.ask_id.is_some());

    let bob_q = h
        .service
        .change_rule_as_helper(
            caller("org", "bob", "bob-q1"),
            &create_helper_conversation(&h.store, "org", "bob", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Bob default rule question".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(bob_ask_id),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();
    assert!(bob_q.ask_id.is_some());
    assert_ne!(alice_q.ask_id, bob_q.ask_id);

    let bob_ov_after = h
        .service
        .decision_overview(caller("org", "bob", "bob-ov-2"), None)
        .await
        .unwrap();
    assert_eq!(
        bob_ov_after
            .next_question
            .as_ref()
            .map(|q| q.ask_id.as_str()),
        bob_q.ask_id.as_deref()
    );
}

#[tokio::test]
async fn spec_prul_007_rule_question_deadlocks_bounds_decline_and_shadowing() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let seed_guess = |chat: ConversationId, ask_id: String| {
        let store = h.store.clone();
        let org = org.clone();
        let owner = owner.clone();
        let now_ms = h.now_ms;
        async move {
            create_conversation(
                &store,
                &chat,
                Owner::person(org, owner.clone()),
                owner,
                now_ms,
            )
            .await;
            let summary = ConversationSummary::after_asking(
                None,
                sample_ask(
                    &ask_id,
                    vec![AskAssumption {
                        text: "Guessed rule topic".into(),
                        basis: AssumptionBasis::Guess,
                    }],
                    None,
                    now_ms,
                ),
            )
            .answering(
                Some(&ask_id),
                "Keep order",
                Settlement::decided(DecisionActor::Pill),
                now_ms,
            );
            ConversationSummaries::record(store.as_ref(), &chat, summary, "default", Some("owner"))
                .await
                .unwrap();
        }
    };

    let existing_rule = h
        .service
        .change_rule(
            caller("org", "owner", "c-existing"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Existing rule to decline via question".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    let chat1 = ConversationId::new("00000000-0000-4000-8000-000000001201").unwrap();
    let src1 = "1".repeat(32);
    seed_guess(chat1.clone(), src1.clone()).await;
    let q1 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-existing"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: Some(existing_rule.id.clone()),
                proposal_id: None,
                base_rev: None,
                text: Some("Existing rule to decline via question".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src1),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let summary1 = ConversationSummaries::load(h.store.as_ref(), &chat1)
        .await
        .unwrap()
        .unwrap();
    let settled1 = summary1
        .answering(
            Some(&q1),
            RULE_QUESTION_DECLINE_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h.now_ms + 1,
        )
        .settled()
        .cloned()
        .unwrap();
    h.service
        .on_rule_question_settled(&chat1, "default", &settled1, Some("owner"))
        .await;
    let rules_after_decline = h
        .service
        .project_rules(
            caller("org", "owner", "r-dec"),
            "default".into(),
            None,
            true,
            false,
        )
        .await
        .unwrap()
        .rules;
    let declined_rule = rules_after_decline
        .iter()
        .find(|r| r.id == existing_rule.id)
        .unwrap();
    assert_eq!(declined_rule.state, RuleState::Declined);
    assert_eq!(declined_rule.rev, 2);

    let chat2 = ConversationId::new("00000000-0000-4000-8000-000000001202").unwrap();
    let src2 = "2".repeat(32);
    seed_guess(chat2.clone(), src2.clone()).await;
    let long_rule_text = "Always keep financial settlement ledgers ordered strictly before dispatching partner webhook notifications and retry with idempotent keys across every region.".to_owned() + " Extra context here.";
    assert!(long_rule_text.len() > 160 && long_rule_text.len() <= 240);
    let q2 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-long"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some(long_rule_text.clone()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src2),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let summary2 = ConversationSummaries::load(h.store.as_ref(), &chat2)
        .await
        .unwrap()
        .unwrap();
    let settled2 = summary2
        .answering(
            Some(&q2),
            RULE_QUESTION_CONFIRM_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h.now_ms + 2,
        )
        .settled()
        .cloned()
        .unwrap();
    h.service
        .on_rule_question_settled(&chat2, "default", &settled2, Some("owner"))
        .await;
    let rules_after_long = h
        .service
        .project_rules(
            caller("org", "owner", "r-long"),
            "default".into(),
            None,
            false,
            false,
        )
        .await
        .unwrap()
        .rules;
    assert!(rules_after_long.iter().any(|r| r.text == long_rule_text));

    let retired_first = h
        .service
        .change_rule(
            caller("org", "owner", "c-shadow"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Shadowed topic rule".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    h.service
        .change_rule(
            caller("org", "owner", "ret-shadow"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Retire,
                rule_id: Some(retired_first.id),
                proposal_id: None,
                base_rev: Some(1),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap();
    h.service
        .change_rule(
            caller("org", "owner", "dec-shadow"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Decline,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Shadowed topic rule".into()),
                source: None,
            },
        )
        .await
        .unwrap();
    let chat3 = ConversationId::new("00000000-0000-4000-8000-000000001203").unwrap();
    let src3 = "3".repeat(32);
    seed_guess(chat3.clone(), src3.clone()).await;
    let shadowed = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-shadow"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Shadowed topic rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src3),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(
        shadowed,
        Err(ConversationError::RuleQuestionNotAllowed)
    ));

    let chat4 = ConversationId::new("00000000-0000-4000-8000-000000001204").unwrap();
    let src4 = "4".repeat(32);
    seed_guess(chat4.clone(), src4.clone()).await;
    let _q4 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-erase"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Rule question freed by erase".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src4),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();
    ConversationSummaries::erase(h.store.as_ref(), &chat4)
        .await
        .unwrap();

    let chat5 = ConversationId::new("00000000-0000-4000-8000-000000001205").unwrap();
    let src5 = "5".repeat(32);
    seed_guess(chat5.clone(), src5.clone()).await;
    let _q5 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-withdraw"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Rule question freed by withdraw".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src5),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();
    h.service.withdraw_asks_of(&chat5, "owner").await.unwrap();

    let open_after_withdraw = ConversationSummaries::open_rule_questions(
        h.store.as_ref(),
        &org,
        Some("default"),
        "owner",
    )
    .await
    .unwrap();
    assert!(open_after_withdraw.is_empty());

    let existing_count = ConversationSummaries::list_project_rules(
        h.store.as_ref(),
        &org,
        "default",
        "owner",
        true,
        false,
    )
    .await
    .unwrap()
    .len();
    for i in existing_count..nessa_conversation_core::project_rules::MAX_PROJECT_RULES {
        h.service
            .change_rule(
                caller("org", "owner", &format!("fill-{i}")),
                RuleChangeRequest {
                    project_id: "default".into(),
                    op: RuleChangeOp::Confirm,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: None,
                    text: Some(format!("Filler rule number {i}")),
                    source: None,
                },
            )
            .await
            .unwrap();
    }
    let chat6 = ConversationId::new("00000000-0000-4000-8000-000000001206").unwrap();
    let src6 = "6".repeat(32);
    seed_guess(chat6.clone(), src6.clone()).await;
    let q6 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-limit"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Rule question hitting limit".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src6),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let summary6 = ConversationSummaries::load(h.store.as_ref(), &chat6)
        .await
        .unwrap()
        .unwrap();
    let settled6 = summary6
        .answering(
            Some(&q6),
            RULE_QUESTION_CONFIRM_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h.now_ms + 3,
        )
        .settled()
        .cloned()
        .unwrap();
    h.service
        .on_rule_question_settled(&chat6, "default", &settled6, Some("owner"))
        .await;
    let open_after_limit = ConversationSummaries::open_rule_questions(
        h.store.as_ref(),
        &org,
        Some("default"),
        "owner",
    )
    .await
    .unwrap();
    assert!(
        open_after_limit.is_empty(),
        "RuleLimitReached must never strand project_rule_questions open"
    );
}

#[tokio::test]
async fn spec_prul_008_overview_proposals_cap_and_next_question_no_starvation() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let alice = PrincipalId::new("alice").unwrap();
    let bob = PrincipalId::new("bob").unwrap();

    let make_channel = |seed: u8, name: &str, owner: Owner| {
        let ch_id = ChannelId::from_random([seed; 10]);
        let ch = Channel::new(
            ch_id.clone(),
            owner,
            ChannelParts {
                name: ChannelName::new(name).unwrap(),
                folder: ChannelFolder {
                    path: ChannelPath::new(h._dir.path().to_path_buf()).unwrap(),
                    made: false,
                },
                defaults: ChannelDefaults {
                    agent: AgentId::CLAUDE,
                    model: ConversationModelId::new("claude-sonnet-4").unwrap(),
                    mode: ConversationApprovalMode::Auto,
                },
                notes: ChannelNotes::new("").unwrap(),
                resources: ChannelResources::new(vec![]).unwrap(),
            },
            format!("req-{name}"),
            h.now_ms,
        )
        .unwrap();
        (ch_id, ch)
    };

    let (alice_ch1_id, alice_ch1) =
        make_channel(1, "alpha", Owner::person(org.clone(), alice.clone()));
    let (alice_ch2_id, alice_ch2) =
        make_channel(2, "beta", Owner::person(org.clone(), alice.clone()));
    let (bob_ch_id, bob_ch) = make_channel(3, "bobs", Owner::person(org.clone(), bob.clone()));
    let bob_coord = bob_ch.coordinator_id();
    let alice_coord = alice_ch1.coordinator_id();

    for ch in [alice_ch1, alice_ch2, bob_ch] {
        crate::application::ChannelStore::create(h.channels.as_ref(), ch)
            .await
            .unwrap();
    }
    create_conversation(
        &h.store,
        &bob_coord,
        Owner::person(org.clone(), bob.clone()),
        bob.clone(),
        h.now_ms,
    )
    .await;
    create_conversation(
        &h.store,
        &alice_coord,
        Owner::person(org.clone(), alice.clone()),
        alice.clone(),
        h.now_ms,
    )
    .await;

    for i in 0..40 {
        h.service
            .change_rule(
                caller("org", "alice", &format!("p1-{i}")),
                RuleChangeRequest {
                    project_id: alice_ch1_id.as_str().into(),
                    op: RuleChangeOp::Propose,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: Some(0),
                    text: Some(format!("Alpha proposal {i}")),
                    source: None,
                },
            )
            .await
            .unwrap();
    }
    for i in 0..30 {
        h.service
            .change_rule(
                caller("org", "alice", &format!("p2-{i}")),
                RuleChangeRequest {
                    project_id: alice_ch2_id.as_str().into(),
                    op: RuleChangeOp::Propose,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: Some(0),
                    text: Some(format!("Beta proposal {i}")),
                    source: None,
                },
            )
            .await
            .unwrap();
    }

    let bob_src = "7".repeat(32);
    let bob_sum = ConversationSummary::after_asking(
        None,
        sample_ask(
            &bob_src,
            vec![AskAssumption {
                text: "Bob private guess".into(),
                basis: AssumptionBasis::Guess,
            }],
            None,
            h.now_ms,
        ),
    )
    .answering(
        Some(&bob_src),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(
        h.store.as_ref(),
        &bob_coord,
        bob_sum,
        bob_ch_id.as_str(),
        Some("bob"),
    )
    .await
    .unwrap();
    h.service
        .change_rule_as_helper(
            caller("org", "bob", "bob-private-q"),
            &create_helper_conversation(&h.store, "org", "bob", 2_000_000).await,
            RuleChangeRequest {
                project_id: bob_ch_id.as_str().into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Bob private channel rule question".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(bob_src),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap();

    let alice_src = "8".repeat(32);
    let alice_sum = ConversationSummary::after_asking(
        None,
        sample_ask(
            &alice_src,
            vec![AskAssumption {
                text: "Alice channel guess".into(),
                basis: AssumptionBasis::Guess,
            }],
            None,
            h.now_ms + 10,
        ),
    )
    .answering(
        Some(&alice_src),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms + 10,
    );
    ConversationSummaries::record(
        h.store.as_ref(),
        &alice_coord,
        alice_sum,
        alice_ch1_id.as_str(),
        Some("alice"),
    )
    .await
    .unwrap();
    let alice_q_id = h
        .service
        .change_rule_as_helper(
            caller("org", "alice", "alice-ch-q"),
            &create_helper_conversation(&h.store, "org", "alice", 2_000_000).await,
            RuleChangeRequest {
                project_id: alice_ch1_id.as_str().into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Alice alpha channel rule question".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(alice_src),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();

    let overview = h
        .service
        .decision_overview(caller("org", "alice", "alice-ov-all"), None)
        .await
        .unwrap();
    assert_eq!(
        overview.proposals.len(),
        nessa_conversation_core::project_rules::MAX_RULE_PROPOSALS
    );
    assert!(overview.truncated);
    assert_eq!(
        overview.next_question.as_ref().map(|q| q.ask_id.as_str()),
        Some(alice_q_id.as_str())
    );
}

#[tokio::test]
async fn spec_prul_003_propose_terminal_confirm_base_rev_source_validation_and_topic_key() {
    let h = harness(None);
    let bad_confirm_rev = h
        .service
        .change_rule(
            caller("org", "owner", "c-bad-rev"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: Some(5),
                text: Some("Should fail non-zero baseRev".into()),
                source: None,
            },
        )
        .await;
    assert!(matches!(bad_confirm_rev, Err(ConversationError::RuleStale)));

    let bad_vision = h
        .service
        .change_rule(
            caller("org", "owner", "c-bad-vision"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Valid text".into()),
                source: Some(StoredRuleSource {
                    kind: "vision_doc".into(),
                    label: "Vision".into(),
                    ask_id: None,
                    assumption: None,
                    vision_url: Some("https://example.com/\ncontrol".into()),
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(bad_vision, Err(ConversationError::InvalidInput)));

    let bad_hash = h
        .service
        .change_rule(
            caller("org", "owner", "c-bad-hash"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Valid text".into()),
                source: Some(StoredRuleSource {
                    kind: "vision_doc".into(),
                    label: "Vision".into(),
                    ask_id: None,
                    assumption: None,
                    vision_url: Some("https://example.com/vision".into()),
                    content_hash: Some("a".repeat(129)),
                }),
            },
        )
        .await;
    assert!(matches!(bad_hash, Err(ConversationError::InvalidInput)));

    let prop = h
        .service
        .change_rule(
            caller("org", "owner", "p-new"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Propose,
                rule_id: None,
                proposal_id: None,
                base_rev: Some(0),
                text: Some("Initial Proposal Topic".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .proposal
        .unwrap();
    let accepted = h
        .service
        .change_rule(
            caller("org", "owner", "p-acc"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: Some(prop.proposal.id),
                base_rev: Some(0),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(
        accepted.topic_key.as_deref(),
        Some("initial proposal topic")
    );

    let edited = h
        .service
        .change_rule(
            caller("org", "owner", "e-topic"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(accepted.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Updated Topic Key".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(edited.topic_key.as_deref(), Some("updated topic key"));

    let retired = h
        .service
        .change_rule(
            caller("org", "owner", "ret-term"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Retire,
                rule_id: Some(accepted.id.clone()),
                proposal_id: None,
                base_rev: Some(2),
                text: None,
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(retired.rev, 3);
    assert_eq!(retired.state, RuleState::Retired);

    let propose_on_retired = h
        .service
        .change_rule(
            caller("org", "owner", "p-retired"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Propose,
                rule_id: Some(accepted.id),
                proposal_id: None,
                base_rev: Some(3),
                text: Some("Revive retired rule".into()),
                source: None,
            },
        )
        .await;
    assert!(matches!(
        propose_on_retired,
        Err(ConversationError::RuleStale)
    ));
}

#[tokio::test]
async fn spec_prul_004_active_session_two_turns_and_idempotent_retry() {
    let h = harness(None);
    let chat = ConversationId::new("00000000-0000-4000-8000-000000001401").unwrap();
    h.service
        .create(
            chat.clone(),
            caller("org", "owner", "create-active"),
            crate::application::RequestedConversation {
                agent: None,
                model: None,
                approval_mode: None,
                environment: None,
                channel: None,
                begun_by: None,
                fork: false,
                side_of: None,
                effort: None,
                base: None,
                about: None,
                is_placed: false,
                starts_with: None,
            },
        )
        .await
        .unwrap();

    let rule = h
        .service
        .change_rule(
            caller("org", "owner", "c-turn1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Always validate payouts before settlement".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();

    h.service
        .submit(
            chat.clone(),
            caller("org", "owner", "turn-1"),
            "exec-rule-turn-1".into(),
            crate::application::SubmittedMessage {
                text: "First user prompt".into(),
                ..Default::default()
            },
            crate::application::SubmissionMode::Queue,
        )
        .await
        .unwrap();

    for _ in 0..50 {
        if !h.provider.messages.lock().unwrap().is_empty() {
            let v = h
                .service
                .read(chat.clone(), caller("org", "owner", "poll-1"))
                .await
                .unwrap();
            if !v.messages.is_empty()
                && v.messages.iter().all(|m| {
                    matches!(
                        m.status,
                        nessa_session_view::view::ConversationMessageStatus::Completed
                    )
                })
            {
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }

    h.service
        .change_rule(
            caller("org", "owner", "e-turn2"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(rule.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Always validate payouts and ledger order before settlement".into()),
                source: None,
            },
        )
        .await
        .unwrap();

    h.service
        .submit(
            chat.clone(),
            caller("org", "owner", "turn-1"),
            "exec-rule-turn-1".into(),
            crate::application::SubmittedMessage {
                text: "First user prompt".into(),
                ..Default::default()
            },
            crate::application::SubmissionMode::Queue,
        )
        .await
        .unwrap();

    h.service
        .submit(
            chat.clone(),
            caller("org", "owner", "turn-2"),
            "exec-rule-turn-2".into(),
            crate::application::SubmittedMessage {
                text: "Second user prompt".into(),
                ..Default::default()
            },
            crate::application::SubmissionMode::Queue,
        )
        .await
        .unwrap();

    for _ in 0..50 {
        if h.provider.messages.lock().unwrap().len() >= 2 {
            let v = h
                .service
                .read(chat.clone(), caller("org", "owner", "poll-2"))
                .await
                .unwrap();
            if v.messages.len() >= 2
                && v.messages.iter().all(|m| {
                    matches!(
                        m.status,
                        nessa_session_view::view::ConversationMessageStatus::Completed
                    )
                })
            {
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }

    let sent = h.provider.messages.lock().unwrap().clone();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].text_str(), "First user prompt");
    assert_eq!(sent[0].project_rules().len(), 1);
    assert_eq!(sent[0].project_rules()[0].id(), rule.id);
    assert_eq!(sent[0].project_rules()[0].rev(), 1);
    assert_eq!(sent[1].text_str(), "Second user prompt");
    assert_eq!(sent[1].project_rules().len(), 1);
    assert_eq!(sent[1].project_rules()[0].id(), rule.id);
    assert_eq!(sent[1].project_rules()[0].rev(), 2);

    let view = h
        .service
        .read(chat, caller("org", "owner", "read-view"))
        .await
        .unwrap();
    let user_texts: Vec<&str> = view.messages.iter().map(|m| m.user_text.as_str()).collect();
    assert_eq!(user_texts, vec!["First user prompt", "Second user prompt"]);
}

#[tokio::test]
async fn spec_prul_007_rule_question_settlement_enforces_cedar_rule_change_authorization() {
    let org = OrganizationId::new("org").unwrap();
    let owner_id = PrincipalId::new("owner").unwrap();

    let h_denied = harness_denying_rule_commits();
    let seed_guess = |store: Arc<LocalConversationStore>,
                      now_ms: u64,
                      org: OrganizationId,
                      owner: PrincipalId,
                      chat: ConversationId,
                      src_ask: String| async move {
        create_conversation(
            &store,
            &chat,
            Owner::person(org, owner.clone()),
            owner,
            now_ms,
        )
        .await;
        let settled = ConversationSummary::after_asking(
            None,
            sample_ask(
                &src_ask,
                vec![AskAssumption {
                    text: "Batching is safe".into(),
                    basis: AssumptionBasis::Guess,
                }],
                None,
                now_ms,
            ),
        )
        .answering(
            Some(&src_ask),
            "Keep order",
            Settlement::decided(DecisionActor::Pill),
            now_ms + 1,
        );
        ConversationSummaries::record(store.as_ref(), &chat, settled, "default", Some("owner"))
            .await
            .unwrap();
    };

    let chat_confirm = ConversationId::new("00000000-0000-4000-8000-000000002101").unwrap();
    let src_confirm = "a".repeat(32);
    seed_guess(
        h_denied.store.clone(),
        h_denied.now_ms,
        org.clone(),
        owner_id.clone(),
        chat_confirm.clone(),
        src_confirm.clone(),
    )
    .await;
    let q_confirm = h_denied
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-deny-confirm"),
            &create_helper_conversation(&h_denied.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Policy denied confirm rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src_confirm),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let summary_confirm = ConversationSummaries::load(h_denied.store.as_ref(), &chat_confirm)
        .await
        .unwrap()
        .unwrap();
    let settled_confirm = summary_confirm
        .answering(
            Some(&q_confirm),
            RULE_QUESTION_CONFIRM_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h_denied.now_ms + 2,
        )
        .settled()
        .cloned()
        .unwrap();
    h_denied
        .service
        .on_rule_question_settled(&chat_confirm, "default", &settled_confirm, Some("owner"))
        .await;
    let rules_after_denied_confirm = h_denied
        .service
        .project_rules(
            caller("org", "owner", "read-deny-c"),
            "default".into(),
            None,
            true,
            false,
        )
        .await
        .unwrap()
        .rules;
    assert!(rules_after_denied_confirm.is_empty());
    let open_after_denied_confirm = ConversationSummaries::open_rule_questions(
        h_denied.store.as_ref(),
        &org,
        Some("default"),
        "owner",
    )
    .await
    .unwrap();
    assert!(open_after_denied_confirm.is_empty());

    let chat_decline = ConversationId::new("00000000-0000-4000-8000-000000002102").unwrap();
    let src_decline = "b".repeat(32);
    seed_guess(
        h_denied.store.clone(),
        h_denied.now_ms,
        org.clone(),
        owner_id.clone(),
        chat_decline.clone(),
        src_decline.clone(),
    )
    .await;
    let q_decline = h_denied
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-deny-decline"),
            &create_helper_conversation(&h_denied.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Policy denied decline rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src_decline),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let summary_decline = ConversationSummaries::load(h_denied.store.as_ref(), &chat_decline)
        .await
        .unwrap()
        .unwrap();
    let settled_decline = summary_decline
        .answering(
            Some(&q_decline),
            RULE_QUESTION_DECLINE_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h_denied.now_ms + 3,
        )
        .settled()
        .cloned()
        .unwrap();
    h_denied
        .service
        .on_rule_question_settled(&chat_decline, "default", &settled_decline, Some("owner"))
        .await;
    let rules_after_denied_decline = h_denied
        .service
        .project_rules(
            caller("org", "owner", "read-deny-d"),
            "default".into(),
            None,
            true,
            false,
        )
        .await
        .unwrap()
        .rules;
    assert!(rules_after_denied_decline.is_empty());
    let open_after_denied_decline = ConversationSummaries::open_rule_questions(
        h_denied.store.as_ref(),
        &org,
        Some("default"),
        "owner",
    )
    .await
    .unwrap();
    assert!(open_after_denied_decline.is_empty());

    let h_cedar = harness(None);
    for (idx, (settler, actor, label)) in [
        (
            Some("mallory"),
            DecisionActor::Pill,
            RULE_QUESTION_CONFIRM_LABEL,
        ),
        (
            Some("mallory"),
            DecisionActor::Pill,
            RULE_QUESTION_DECLINE_LABEL,
        ),
        (None, DecisionActor::Pill, RULE_QUESTION_CONFIRM_LABEL),
        (
            Some("owner"),
            DecisionActor::AutoPick,
            RULE_QUESTION_CONFIRM_LABEL,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let chat =
            ConversationId::new(&format!("00000000-0000-4000-8000-00000000220{idx}")).unwrap();
        let src = format!("{:032x}", idx + 100);
        seed_guess(
            h_cedar.store.clone(),
            h_cedar.now_ms,
            org.clone(),
            owner_id.clone(),
            chat.clone(),
            src.clone(),
        )
        .await;
        let q = h_cedar
            .service
            .change_rule_as_helper(
                caller("org", "owner", &format!("q-cedar-{idx}")),
                &create_helper_conversation(&h_cedar.store, "org", "owner", 2_000_000).await,
                RuleChangeRequest {
                    project_id: "default".into(),
                    op: RuleChangeOp::AskQuestion,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: None,
                    text: Some(format!("Unauthorized cedar rule {idx}")),
                    source: Some(StoredRuleSource {
                        kind: "rule_question".into(),
                        label: "Rule question".into(),
                        ask_id: Some(src),
                        assumption: None,
                        vision_url: None,
                        content_hash: None,
                    }),
                },
            )
            .await
            .unwrap()
            .ask_id
            .unwrap();
        let summary = ConversationSummaries::load(h_cedar.store.as_ref(), &chat)
            .await
            .unwrap()
            .unwrap();
        let settled = summary
            .answering(
                Some(&q),
                label,
                Settlement::decided(actor),
                h_cedar.now_ms + 10 + idx as u64,
            )
            .settled()
            .cloned()
            .unwrap();
        h_cedar
            .service
            .on_rule_question_settled(&chat, "default", &settled, settler)
            .await;
        let open = ConversationSummaries::open_rule_questions(
            h_cedar.store.as_ref(),
            &org,
            Some("default"),
            "owner",
        )
        .await
        .unwrap();
        assert!(open.is_empty());
    }
    let rules_after_cedar = h_cedar
        .service
        .project_rules(
            caller("org", "owner", "read-cedar"),
            "default".into(),
            None,
            true,
            false,
        )
        .await
        .unwrap()
        .rules;
    assert!(rules_after_cedar.is_empty());

    let ch_id = ChannelId::from_random([0x55; 10]);
    let ch = Channel::new(
        ch_id.clone(),
        Owner::person(org.clone(), owner_id.clone()),
        ChannelParts {
            name: ChannelName::new("Payments").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(h_cedar._dir.path().to_path_buf()).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-sonnet-4").unwrap(),
                mode: ConversationApprovalMode::Auto,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "req-payments".into(),
        h_cedar.now_ms,
    )
    .unwrap();
    let ch_chat = ch.coordinator_id();
    crate::application::ChannelStore::create(h_cedar.channels.as_ref(), ch)
        .await
        .unwrap();
    create_conversation(
        &h_cedar.store,
        &ch_chat,
        Owner::person(org.clone(), owner_id.clone()),
        owner_id.clone(),
        h_cedar.now_ms,
    )
    .await;
    let ch_src = "e".repeat(32);
    let ch_settled_src = ConversationSummary::after_asking(
        None,
        sample_ask(
            &ch_src,
            vec![AskAssumption {
                text: "Retries happen".into(),
                basis: AssumptionBasis::Guess,
            }],
            None,
            h_cedar.now_ms,
        ),
    )
    .answering(
        Some(&ch_src),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h_cedar.now_ms + 1,
    );
    ConversationSummaries::record(
        h_cedar.store.as_ref(),
        &ch_chat,
        ch_settled_src,
        ch_id.as_str(),
        Some("owner"),
    )
    .await
    .unwrap();
    let ch_q = h_cedar
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-ch-unauth"),
            &create_helper_conversation(&h_cedar.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: ch_id.as_str().into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Named channel unauthorized rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(ch_src),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let ch_summary = ConversationSummaries::load(h_cedar.store.as_ref(), &ch_chat)
        .await
        .unwrap()
        .unwrap();
    let ch_settled = ch_summary
        .answering(
            Some(&ch_q),
            RULE_QUESTION_CONFIRM_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h_cedar.now_ms + 2,
        )
        .settled()
        .cloned()
        .unwrap();
    h_cedar
        .service
        .on_rule_question_settled(&ch_chat, ch_id.as_str(), &ch_settled, Some("mallory"))
        .await;
    let ch_rules = h_cedar
        .service
        .project_rules(
            caller("org", "owner", "read-ch-unauth"),
            ch_id.as_str().into(),
            None,
            true,
            false,
        )
        .await
        .unwrap()
        .rules;
    assert!(ch_rules.is_empty());
    let ch_open = ConversationSummaries::open_rule_questions(
        h_cedar.store.as_ref(),
        &org,
        Some(ch_id.as_str()),
        "owner",
    )
    .await
    .unwrap();
    assert!(ch_open.is_empty());
}

#[tokio::test]
async fn spec_prul_007_rule_question_captures_base_rev_and_refuses_stale_decline_and_confirm() {
    let h = harness(None);
    let org = OrganizationId::new("org").unwrap();
    let owner_id = PrincipalId::new("owner").unwrap();

    let existing = h
        .service
        .change_rule(
            caller("org", "owner", "confirm-v1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Original rev 1 rule".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(existing.rev, 1);

    let seed_guess = |chat: ConversationId, src_ask: String| {
        let store = h.store.clone();
        let org = org.clone();
        let owner_id = owner_id.clone();
        let now_ms = h.now_ms;
        async move {
            create_conversation(
                &store,
                &chat,
                Owner::person(org, owner_id.clone()),
                owner_id,
                now_ms,
            )
            .await;
            let settled = ConversationSummary::after_asking(
                None,
                sample_ask(
                    &src_ask,
                    vec![AskAssumption {
                        text: "Strict ordering required".into(),
                        basis: AssumptionBasis::Guess,
                    }],
                    None,
                    now_ms,
                ),
            )
            .answering(
                Some(&src_ask),
                "Keep order",
                Settlement::decided(DecisionActor::Pill),
                now_ms + 1,
            );
            ConversationSummaries::record(store.as_ref(), &chat, settled, "default", Some("owner"))
                .await
                .unwrap();
        }
    };

    let chat1 = ConversationId::new("00000000-0000-4000-8000-000000002301").unwrap();
    let src1 = "c".repeat(32);
    seed_guess(chat1.clone(), src1.clone()).await;

    let wrong_rev = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-wrong-rev"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: Some(existing.id.clone()),
                proposal_id: None,
                base_rev: Some(9),
                text: Some("Original rev 1 rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src1.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(wrong_rev, Err(ConversationError::RuleStale)));

    let missing_rule = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-missing-rule"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: Some("rul_missing".into()),
                proposal_id: None,
                base_rev: None,
                text: Some("Original rev 1 rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src1.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await;
    assert!(matches!(missing_rule, Err(ConversationError::RuleNotFound)));

    let q1 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-rev1"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: Some(existing.id.clone()),
                proposal_id: None,
                base_rev: None,
                text: Some("Original rev 1 rule".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src1),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let stored_q1 = ConversationSummaries::rule_question_by_ask(h.store.as_ref(), &org, &q1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_q1.base_rev, Some(1));

    let edited_v2 = h
        .service
        .change_rule(
            caller("org", "owner", "edit-v2"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(existing.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Updated rev 2 rule text".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(edited_v2.rev, 2);

    let summary1 = ConversationSummaries::load(h.store.as_ref(), &chat1)
        .await
        .unwrap()
        .unwrap();
    let settled_decline = summary1
        .answering(
            Some(&q1),
            RULE_QUESTION_DECLINE_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h.now_ms + 2,
        )
        .settled()
        .cloned()
        .unwrap();
    h.service
        .on_rule_question_settled(&chat1, "default", &settled_decline, Some("owner"))
        .await;

    let rules_after_stale_decline = h
        .service
        .project_rules(
            caller("org", "owner", "read-after-stale-dec"),
            "default".into(),
            Some(existing.id.clone()),
            true,
            true,
        )
        .await
        .unwrap();
    assert_eq!(rules_after_stale_decline.rules.len(), 1);
    assert_eq!(
        rules_after_stale_decline.rules[0].state,
        RuleState::Confirmed
    );
    assert_eq!(rules_after_stale_decline.rules[0].rev, 2);
    assert_eq!(
        rules_after_stale_decline.rules[0].text,
        "Updated rev 2 rule text"
    );
    assert_eq!(rules_after_stale_decline.rules[0].history.len(), 2);

    let open_after_q1 = ConversationSummaries::open_rule_questions(
        h.store.as_ref(),
        &org,
        Some("default"),
        "owner",
    )
    .await
    .unwrap();
    assert!(open_after_q1.is_empty());
    let chat2 = ConversationId::new("00000000-0000-4000-8000-000000002302").unwrap();
    let src2 = "d".repeat(32);
    seed_guess(chat2.clone(), src2.clone()).await;
    let q2 = h
        .service
        .change_rule_as_helper(
            caller("org", "owner", "q-rev2"),
            &create_helper_conversation(&h.store, "org", "owner", 2_000_000).await,
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: Some(existing.id.clone()),
                proposal_id: None,
                base_rev: Some(2),
                text: Some("Stale confirm text from rev 2".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(src2),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
        .await
        .unwrap()
        .ask_id
        .unwrap();
    let stored_q2 = ConversationSummaries::rule_question_by_ask(h.store.as_ref(), &org, &q2)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_q2.base_rev, Some(2));

    let edited_v3 = h
        .service
        .change_rule(
            caller("org", "owner", "edit-v3"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Edit,
                rule_id: Some(existing.id.clone()),
                proposal_id: None,
                base_rev: Some(2),
                text: Some("Updated rev 3 rule text".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(edited_v3.rev, 3);

    let summary2 = ConversationSummaries::load(h.store.as_ref(), &chat2)
        .await
        .unwrap()
        .unwrap();
    let settled_confirm = summary2
        .answering(
            Some(&q2),
            RULE_QUESTION_CONFIRM_LABEL,
            Settlement::decided(DecisionActor::Pill),
            h.now_ms + 3,
        )
        .settled()
        .cloned()
        .unwrap();
    h.service
        .on_rule_question_settled(&chat2, "default", &settled_confirm, Some("owner"))
        .await;

    let all_after_stale_confirm = h
        .service
        .project_rules(
            caller("org", "owner", "read-after-stale-conf"),
            "default".into(),
            None,
            true,
            false,
        )
        .await
        .unwrap();
    assert_eq!(all_after_stale_confirm.rules.len(), 1);
    assert_eq!(all_after_stale_confirm.rules[0].rev, 3);
    assert_eq!(
        all_after_stale_confirm.rules[0].text,
        "Updated rev 3 rule text"
    );
    let open_after_q2 = ConversationSummaries::open_rule_questions(
        h.store.as_ref(),
        &org,
        Some("default"),
        "owner",
    )
    .await
    .unwrap();
    assert!(open_after_q2.is_empty());
}

#[tokio::test]
async fn spec_prul_004_project_rules_filters_by_rule_id() {
    let h = harness(None);
    let r1 = h
        .service
        .change_rule(
            caller("org", "owner", "f-c1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("First project rule".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    let r2 = h
        .service
        .change_rule(
            caller("org", "owner", "f-c2"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Second project rule".into()),
                source: None,
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    h.service
        .change_rule(
            caller("org", "owner", "f-p1"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Propose,
                rule_id: Some(r1.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Proposed update to first".into()),
                source: None,
            },
        )
        .await
        .unwrap();
    h.service
        .change_rule(
            caller("org", "owner", "f-p2"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::Propose,
                rule_id: Some(r2.id.clone()),
                proposal_id: None,
                base_rev: Some(1),
                text: Some("Proposed update to second".into()),
                source: None,
            },
        )
        .await
        .unwrap();

    let filtered = h
        .service
        .project_rules(
            caller("org", "owner", "f-read"),
            "default".into(),
            Some(r1.id.clone()),
            false,
            true,
        )
        .await
        .unwrap();
    assert_eq!(filtered.rules.len(), 1);
    assert_eq!(filtered.rules[0].id, r1.id);
    assert_eq!(filtered.rules[0].history.len(), 1);
    assert_eq!(filtered.proposals.len(), 1);
    assert_eq!(
        filtered.proposals[0].proposal.rule_id.as_deref(),
        Some(r1.id.as_str())
    );
}

#[path = "decision_helper.rs"]
mod decision_helper;

#[tokio::test]
async fn spec_sessarea_026_a_question_refused_after_it_was_saved_may_have_been_asked() {
    let h = harness(None);
    let owner = PrincipalId::new("owner").unwrap();
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000901").unwrap();
    let person = Owner::person(OrganizationId::new("org").unwrap(), owner.clone());
    create_conversation(&h.store, &chat, person, owner, h.now_ms).await;
    let source = "9".repeat(32);
    let guess = AskAssumption {
        text: "Order matters".into(),
        basis: AssumptionBasis::Guess,
    };
    let ask = sample_ask(&source, vec![guess], None, h.now_ms);
    let decided = ConversationSummary::after_asking(None, ask).answering(
        Some(&source),
        "Keep order",
        Settlement::decided(DecisionActor::Pill),
        h.now_ms,
    );
    ConversationSummaries::record(h.store.as_ref(), &chat, decided, "default", Some("owner"))
        .await
        .unwrap();
    let ask_question = || {
        h.service.change_rule(
            caller("org", "owner", "question"),
            RuleChangeRequest {
                project_id: "default".into(),
                op: RuleChangeOp::AskQuestion,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Always keep the order".into()),
                source: Some(StoredRuleSource {
                    kind: "rule_question".into(),
                    label: "Rule question".into(),
                    ask_id: Some(source.clone()),
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                }),
            },
        )
    };
    let store = h._dir.path().join("conversations/metadata.sqlite3");
    let store = nessa_data::local::rusqlite::Connection::open(store).unwrap();
    store
        .execute_batch(&format!(
            "CREATE TRIGGER deleted_meanwhile AFTER INSERT ON project_rule_questions BEGIN
                INSERT INTO deletions VALUES
                    (NEW.conversation_id, 'org', 'owner', 'panel', 'delete', {}, 0,
                     'unread', NULL, NULL, 0);
             END;",
            h.now_ms
        ))
        .unwrap();
    let applied =
        |error: &ConversationError| crate::refused_command::applied(ChatCommand::Other, error);
    let late = ask_question().await.expect_err("the chat is gone");
    assert!(matches!(late.cause(), ConversationError::Deleted), "{late}");
    assert_eq!(applied(&late), Applied::Unknown);
    let early = ask_question().await.expect_err("it was asked once");
    assert_eq!(applied(&early), Applied::No, "{early}");
}

async fn project_with_chat(
    h: &Harness,
    seed: u8,
    owner: Owner,
    principal: &str,
) -> (ChannelId, ConversationId) {
    let id = ChannelId::from_random([seed; 10]);
    let channel = Channel::new(
        id.clone(),
        owner,
        ChannelParts {
            name: ChannelName::new("payments").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(h._dir.path().to_path_buf()).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("test").unwrap(),
                mode: ConversationApprovalMode::Auto,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        format!("req-{seed}"),
        h.now_ms,
    )
    .unwrap();
    let chat = channel.coordinator_id();
    crate::application::ChannelStore::create(h.channels.as_ref(), channel)
        .await
        .unwrap();
    h.service
        .create(
            chat.clone(),
            caller("org", principal, &format!("create-{seed}")),
            crate::application::RequestedConversation {
                side_of: None,
                agent: None,
                model: None,
                approval_mode: None,
                environment: None,
                channel: Some(id.clone()),
                begun_by: None,
                fork: false,
                effort: None,
                base: None,
                about: None,
                is_placed: false,
                starts_with: None,
            },
        )
        .await
        .unwrap();
    (id, chat)
}

fn rule_change(project: &str, op: RuleChangeOp) -> RuleChangeRequest {
    RuleChangeRequest {
        project_id: project.into(),
        op,
        rule_id: None,
        proposal_id: None,
        base_rev: None,
        text: None,
        source: None,
    }
}

#[tokio::test]
async fn spec_prul_011_a_rule_for_all_projects_is_one_persons_and_holds_in_their_projects() {
    let org = OrganizationId::new("org").unwrap();
    let kai = PrincipalId::new("kai").unwrap();
    let team = GroupId::new("team").unwrap();
    let h = harness(Some((kai.clone(), team.clone())));
    let (mine, my_chat) =
        project_with_chat(&h, 3, Owner::person(org.clone(), kai.clone()), "kai").await;
    let (teams, team_chat) =
        project_with_chat(&h, 4, Owner::new(org.clone(), OwnerRef::Group(team)), "kai").await;
    let loose = ConversationId::new("00000000-0000-4000-8000-000000001101").unwrap();
    create_conversation(
        &h.store,
        &loose,
        Owner::person(org.clone(), kai.clone()),
        kai.clone(),
        h.now_ms,
    )
    .await;
    let ana = PrincipalId::new("ana").unwrap();
    let anas = ConversationId::new("00000000-0000-4000-8000-000000001102").unwrap();
    create_conversation(
        &h.store,
        &anas,
        Owner::person(org.clone(), ana.clone()),
        ana,
        h.now_ms,
    )
    .await;

    let own = h
        .service
        .change_rule(
            caller("org", "kai", "own"),
            RuleChangeRequest {
                text: Some("Keep money events in order".into()),
                ..rule_change(mine.as_str(), RuleChangeOp::Confirm)
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    let mut notices = h.service.subscribe_rule_changes();
    let everywhere = h
        .service
        .change_rule(
            caller("org", "kai", "all"),
            RuleChangeRequest {
                text: Some("Never ship on Fridays".into()),
                ..rule_change("all", RuleChangeOp::Confirm)
            },
        )
        .await
        .unwrap()
        .rule
        .unwrap();
    assert_eq!(everywhere.project_id, "all");
    let notice = notices.try_recv().unwrap();
    assert_eq!(notice.project_id, "all");
    assert_eq!(notice.owner_principal.as_ref(), Some(&kai));

    let told = |chat: ConversationId| {
        let service = h.service.clone();
        async move {
            let carried: Vec<String> = service
                .confirmed_project_rule_contexts(&chat)
                .await
                .unwrap()
                .iter()
                .map(|rule| rule.id().to_owned())
                .collect();
            let read: Vec<String> = service
                .project_rules_for_agent(&chat)
                .await
                .unwrap()
                .1
                .into_iter()
                .map(|rule| rule.id)
                .collect();
            assert_eq!(carried, read);
            carried
        }
    };
    assert_eq!(
        told(my_chat.clone()).await,
        [own.id.clone(), everywhere.id.clone()]
    );
    assert_eq!(told(loose).await, std::slice::from_ref(&everywhere.id));
    assert!(told(team_chat).await.is_empty());
    let kais_owner = Owner::person(org.clone(), kai.clone());
    for (project, held) in [(&mine, 2), (&teams, 0)] {
        let in_force = h
            .service
            .rules_in_force(&org, project.as_str(), &kais_owner, false, false)
            .await
            .unwrap();
        assert_eq!(
            in_force.len(),
            held,
            "a chat of kai's own, as their helper is"
        );
    }
    for op in [RuleChangeOp::Propose, RuleChangeOp::AskQuestion] {
        let refused = h
            .service
            .change_rule(
                caller("org", "kai", "propose"),
                RuleChangeRequest {
                    text: Some("Another".into()),
                    ..rule_change("all", op)
                },
            )
            .await;
        assert!(matches!(refused, Err(ConversationError::InvalidInput)));
    }
    assert!(!h
        .service
        .admits_project_read(&caller("org", "kai", "read"), "all")
        .await
        .unwrap());
    assert!(told(anas).await.is_empty());

    let listed = |who: &'static str, project: String| {
        let service = h.service.clone();
        async move {
            service
                .project_rules(caller("org", who, "list"), project, None, false, false)
                .await
                .map(|read| {
                    read.rules
                        .into_iter()
                        .map(|rule| (rule.id, rule.project_id))
                        .collect::<Vec<_>>()
                })
        }
    };
    let held = (everywhere.id.clone(), "all".to_owned());
    assert_eq!(
        listed("kai", mine.to_string()).await.unwrap(),
        [(own.id.clone(), mine.as_str().to_owned()), held.clone()]
    );
    assert_eq!(listed("kai", "all".into()).await.unwrap(), [held]);
    assert!(listed("kai", teams.to_string()).await.unwrap().is_empty());
    assert!(listed("ana", "all".into()).await.unwrap().is_empty());

    let counted = |project: Option<String>| {
        let service = h.service.clone();
        async move {
            service
                .decision_overview(caller("org", "kai", "overview"), project)
                .await
                .unwrap()
        }
    };
    let all = counted(None).await;
    assert_eq!(all.totals.rules, 2);
    let row = |id: &ChannelId| {
        all.projects
            .iter()
            .find(|project| project.project_id == id.as_str())
            .unwrap()
            .totals
            .rules
    };
    assert_eq!((row(&mine), row(&teams)), (2, 0));
    assert_eq!(counted(Some(mine.to_string())).await.totals.rules, 2);
    assert_eq!(counted(Some(teams.to_string())).await.totals.rules, 0);
    let window = h
        .service
        .decision_overview(
            caller("org", "kai-window", "overview"),
            Some(mine.to_string()),
        )
        .await
        .unwrap();
    assert_eq!(
        window.totals.rules, 2,
        "a window standing for kai counts what holds in kai's project"
    );
    assert_eq!(
        [&own, &everywhere].map(|rule| rule_told_to_agent(rule)["forAllProjects"] == true),
        [false, true]
    );

    let citing = |rev| {
        sample_ask(
            &"c".repeat(32),
            vec![AskAssumption {
                text: "No release on a Friday".into(),
                basis: AssumptionBasis::Rule {
                    id: everywhere.id.clone(),
                    rev,
                },
            }],
            None,
            h.now_ms,
        )
    };
    let owner = Owner::person(org.clone(), kai.clone());
    h.service
        .validate_ask_rule_bases(&org, mine.as_str(), &owner, &citing(1))
        .await
        .unwrap();

    ConversationSummaries::record(
        h.store.as_ref(),
        &my_chat,
        ConversationSummary::after_asking(None, citing(1)),
        mine.as_str(),
        Some("kai"),
    )
    .await
    .unwrap();
    for (who, waiting) in [("kai", vec![my_chat.clone()]), ("ana", vec![])] {
        assert_eq!(
            h.store
                .waiting_ask_conversations_in_project(&org, "all", Some(who))
                .await
                .unwrap(),
            waiting
        );
    }

    let foreign = h
        .service
        .change_rule(
            caller("org", "ana", "steal"),
            RuleChangeRequest {
                rule_id: Some(everywhere.id.clone()),
                base_rev: Some(1),
                ..rule_change("all", RuleChangeOp::Retire)
            },
        )
        .await;
    assert!(matches!(foreign, Err(ConversationError::RuleNotFound)));
    h.service
        .change_rule(
            caller("org", "kai", "retire"),
            RuleChangeRequest {
                rule_id: Some(everywhere.id.clone()),
                base_rev: Some(1),
                ..rule_change("all", RuleChangeOp::Retire)
            },
        )
        .await
        .unwrap();
    assert_eq!(told(my_chat).await, std::slice::from_ref(&own.id));
    assert!(h
        .service
        .has_stale_rule_basis(&org, mine.as_str(), &owner, &citing(1))
        .await
        .unwrap());
}

#[tokio::test]
async fn spec_prul_011_a_turn_carries_a_full_project_and_a_full_list_for_all_projects() {
    let org = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let h = harness(None);
    let (project, chat) = project_with_chat(&h, 5, Owner::person(org, owner), "owner").await;
    for home in [project.as_str(), "all"] {
        for at in 0..nessa_conversation_core::project_rules::MAX_PROJECT_RULES {
            h.service
                .change_rule(
                    caller("org", "owner", &format!("{home}-{at}")),
                    RuleChangeRequest {
                        text: Some(format!("Rule {at} of {home}")),
                        ..rule_change(home, RuleChangeOp::Confirm)
                    },
                )
                .await
                .unwrap();
        }
        let over = h
            .service
            .change_rule(
                caller("org", "owner", &format!("{home}-over")),
                RuleChangeRequest {
                    text: Some("One too many".into()),
                    ..rule_change(home, RuleChangeOp::Confirm)
                },
            )
            .await;
        assert!(matches!(over, Err(ConversationError::RuleLimitReached)));
    }
    let carried = h
        .service
        .confirmed_project_rule_contexts(&chat)
        .await
        .unwrap();
    assert_eq!(
        carried.len(),
        nessa_conversation_core::project_rules::MAX_RULES_IN_FORCE
    );
    nessa_agent_domain::agent_execution::prompts::UserMessage::text_only(
        nessa_agent_domain::agent_execution::prompts::PromptText::new("hi").unwrap(),
    )
    .with_project_rules(carried)
    .unwrap();
}

#[tokio::test]
async fn project_rule_citations_record_followed_and_corrected_uses_with_zero_snapshot_clones() {
    use crate::application::{
        DecisionScreenInput, DecisionScreenOutcome, HelperSettingsChange, RuleUseRecordSource,
        RuleUseState, SubmissionMode, SubmittedMessage,
    };
    use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, MessageChunk};
    use nessa_agent_ports::agent_execution::{
        executions::ExecutionUpdate,
        providers::{ExecutionReport, ProviderExecutionReply, ProviderSessionState},
    };
    use nessa_conversation_core::decision_helper::{EasyChoices, ScreeningVerdictKind};

    let (org, owner, h) = (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
        harness(None),
    );
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000088").unwrap();
    h.service
        .create(
            chat.clone(),
            caller("org", "owner", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();

    let confirm = async |act: &str, txt: &str| {
        let req = RuleChangeRequest {
            text: Some(txt.into()),
            ..rule_change("default", RuleChangeOp::Confirm)
        };
        h.service
            .change_rule(caller("org", "owner", act), req)
            .await
            .unwrap()
            .rule
            .unwrap()
    };
    let r1 = confirm("c1", "Default to SQLite for local stores").await;
    let r2 = confirm("c2", "Prefer Postgres when replication is asked").await;

    let live = h
        .service
        .resolve(&chat, &caller("org", "owner", "r"))
        .await
        .unwrap();
    live.agent.session().reset_snapshot_clones();
    let reply = format!(
        "Replaced unwrap.\n\n[nessa-rules: {}@1, ghost@1, {}@2]\n",
        r1.id, r1.id
    );
    *h.provider.execution_updates.lock().unwrap() = vec![
        ExecutionUpdate::Message(MessageChunk::text(reply)),
        ExecutionUpdate::Finished(ExecutionOutcome::Completed),
    ];
    *h.provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        )));
    let msg = SubmittedMessage {
        text: "Refactor".into(),
        ..Default::default()
    };
    h.service
        .submit(
            chat.clone(),
            caller("org", "owner", "s"),
            "exec-cite-1".into(),
            msg,
            SubmissionMode::Queue,
        )
        .await
        .unwrap();

    for _ in 0..80 {
        if !h
            .store
            .list_conversation_rule_uses(&org, &chat)
            .await
            .unwrap()
            .is_empty()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(live.agent.session().snapshot_clones(), 0);
    let uses = h
        .store
        .list_conversation_rule_uses(&org, &chat)
        .await
        .unwrap();
    assert_eq!(uses.len(), 1);
    assert!(
        uses[0].use_id.starts_with(&format!("{chat}:turn:")) && uses[0].note == "Replaced unwrap."
    );
    assert_eq!(
        (
            &uses[0].rule_id,
            uses[0].rule_rev,
            uses[0].state,
            uses[0].source
        ),
        (&r1.id, 1, RuleUseState::Followed, RuleUseRecordSource::Turn)
    );
    let view = h
        .service
        .read(chat.clone(), caller("org", "owner", "v"))
        .await
        .unwrap();
    assert_eq!(view.messages[0].parts[0].text, "Replaced unwrap.");
    assert!(!format!(
        "{:?}",
        ConversationSummaries::load(h.store.as_ref(), &chat)
            .await
            .unwrap()
            .unwrap()
    )
    .contains("[nessa-rules:"));

    let helper_chat = create_helper_conversation(&h.store, "org", "owner", h.now_ms).await;
    h.store
        .register_channel_helper(&org, "default", &owner, &helper_chat, h.now_ms)
        .await
        .unwrap();
    h.store
        .update_helper_settings(&org, &owner, Some("default"), HelperSettingsChange::Own, 1)
        .await
        .unwrap();
    let easy = HelperSettingsChange::SetEasyChoices {
        level: EasyChoices::Helper,
        after_seconds: 300,
    };
    h.store
        .update_helper_settings(&org, &owner, Some("default"), easy, 2)
        .await
        .unwrap();

    let (ask_id_1, basis) = (
        "1".repeat(32),
        AssumptionBasis::Rule {
            id: r1.id.clone(),
            rev: 1,
        },
    );
    let mut ask1 = sample_ask(
        &ask_id_1,
        vec![AskAssumption {
            text: "Local store rule".into(),
            basis: basis.clone(),
        }],
        None,
        h.now_ms,
    );
    ask1.choices[1].undo = Some(AskUndo::Easy);
    h.service.ask_owner(&chat, &owner, ask1).await.unwrap();
    let screen_in = DecisionScreenInput {
        ask_id: ask_id_1.clone(),
        verdict: ScreeningVerdictKind::Answer,
        stakes: None,
        why_you: None,
        return_reason: None,
        choice: Some(1),
        answer_reason: Some("Replication rule".into()),
        prediction_option: Some(1),
        prediction_confidence: Some(0.95),
        note: Some("Matched rule".into()),
        cited_rule_ids: Some(vec![r2.id.clone(), "missing".into()]),
    };
    assert_eq!(
        h.service
            .decision_screen(&helper_chat, &caller("org", "owner", "sc"), screen_in)
            .await
            .unwrap(),
        DecisionScreenOutcome::Answered
    );
    let uses2 = h
        .store
        .list_conversation_rule_uses(&org, &chat)
        .await
        .unwrap();
    assert_eq!(uses2.len(), 3);
    assert!(uses2.iter().all(|u| u.state == RuleUseState::Followed));
    assert!(uses2
        .iter()
        .any(|u| u.source == RuleUseRecordSource::AskOwner
            && u.use_id.starts_with(&format!("{chat}:ask:"))));
    assert!(uses2.iter().any(|u| u.rule_id == r2.id
        && u.source == RuleUseRecordSource::Helper
        && u.use_id.starts_with(&format!("{chat}:helper:"))));

    h.service
        .keep_follow_up(
            crate::application::service::reviewing::decision_log::FollowUp {
                conversation: chat.clone(),
                ask_id: ask_id_1,
                caller: caller("org", "owner", "cp"),
                execution: "exec-cp-1".into(),
                text: "Change of plan: keep SQLite".into(),
            },
        )
        .await;

    let ask_id_2 = "2".repeat(32);
    let ask2 = sample_ask(
        &ask_id_2,
        vec![AskAssumption {
            text: "Rule again".into(),
            basis,
        }],
        None,
        h.now_ms + 500,
    );
    let before = ConversationSummaries::load(h.store.as_ref(), &chat)
        .await
        .unwrap();
    let asked = ConversationSummary::after_asking(before.as_ref(), ask2.clone());
    ConversationSummaries::record(h.store.as_ref(), &chat, asked.clone(), "default", None)
        .await
        .unwrap();
    let against = asked.answering(
        Some(&ask_id_2),
        &ask2.choices[1].label,
        Settlement::decided(DecisionActor::Pill),
        h.now_ms + 600,
    );
    h.service
        .test_record_summary(&chat, against, Some("owner"))
        .await
        .unwrap();

    let all = h
        .store
        .list_conversation_rule_uses(&org, &chat)
        .await
        .unwrap();
    assert_eq!(
        all.iter()
            .filter(|u| u.state == RuleUseState::Corrected
                && u.source == RuleUseRecordSource::Steer
                && u.use_id.starts_with(&format!("{chat}:corr:steer:")))
            .count(),
        2
    );
    assert!(all
        .iter()
        .any(|u| u.tool_call_id.as_deref() == Some(ask_id_2.as_str())
            && u.state == RuleUseState::Corrected
            && u.source == RuleUseRecordSource::AskOwner
            && u.use_id.starts_with(&format!("{chat}:corr:ask:"))));
}
