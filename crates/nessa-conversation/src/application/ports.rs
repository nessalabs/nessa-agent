use super::{
    CatalogueHead, ConversationAgentSwitch, ConversationAgentSwitchState, ConversationError,
    ConversationModelApplication, ConversationModelRequest, ConversationModelRequestState, Reader,
};
use crate::application::{SelectionRecord, SwitchAuditPhase};
use crate::domain::{Capabilities, Conversation, ConversationDeletion, ProviderSessionErasure};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::{prompts::ImageReference, sessions::ExecutionSessionId};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::PublishedFile;
use nessa_auth_ports::application::owner_moves::OwnerMoving;
use nessa_auth_ports::{
    domain::AppNamespace, domain::OrganizationId, domain::Owner, domain::PrincipalId,
};
use nessa_conversation_core::decision_helper::EasyChoices;
use nessa_conversation_core::selection::Cause;
use nessa_conversation_core::ConversationId;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationSummary,
};
#[cfg(doc)]
use nessa_session_view::view::MAX_DECISIONS_LISTED;
use nessa_session_view::view::{
    DecisionSettings, OwnerDecision, Settlement, DEFAULT_AUTO_PICK_SECONDS,
};
use nessa_types::agents::AgentId;
use std::{collections::HashMap, future::Future, num::NonZeroU64, pin::Pin};

pub type ConversationFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, ConversationError>> + Send + 'a>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationAdmissionToken {
    incarnation: String,
    conversation_id: ConversationId,
    change_revision: u64,
}

impl ConversationAdmissionToken {
    pub fn new(
        incarnation: impl Into<String>,
        conversation_id: ConversationId,
        change_revision: u64,
    ) -> Self {
        Self {
            incarnation: incarnation.into(),
            conversation_id,
            change_revision,
        }
    }

    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationAdmissionSnapshot {
    conversation: Conversation,
    token: ConversationAdmissionToken,
    creation_revision: Option<NonZeroU64>,
}

impl ConversationAdmissionSnapshot {
    pub fn new(
        conversation: Conversation,
        token: ConversationAdmissionToken,
        creation_revision: Option<NonZeroU64>,
    ) -> Self {
        Self {
            conversation,
            token,
            creation_revision,
        }
    }

    pub fn review_claim(&self) -> Option<ReviewNoticeClaim> {
        if self.token.incarnation.is_empty()
            || self.token.conversation_id != *self.conversation.id()
        {
            return None;
        }
        let conversation = &self.conversation;
        Some(ReviewNoticeClaim {
            incarnation: self.token.incarnation.clone(),
            conversation_id: conversation.id().clone(),
            creation_revision: self.creation_revision?,
            owner: conversation.owner().clone(),
            app_namespace: conversation.app_namespace().clone(),
            deleted: conversation.deletion().is_some(),
        })
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    pub fn into_conversation(self) -> Conversation {
        self.conversation
    }

    pub fn token(&self) -> &ConversationAdmissionToken {
        &self.token
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewNoticeClaim {
    incarnation: String,
    conversation_id: ConversationId,
    creation_revision: NonZeroU64,
    owner: Owner,
    app_namespace: AppNamespace,
    deleted: bool,
}

impl ReviewNoticeClaim {
    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationCreationDisposition {
    Created,
    Existing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationCreation {
    pub conversation: Conversation,
    pub disposition: ConversationCreationDisposition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationCreationAuditRecord {
    pub conversation_id: ConversationId,
    pub owner: Owner,
    pub before: ConversationOwnershipState,
    pub after: ConversationOwnershipState,
    pub cause: ConversationCreationCause,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub correlation_id: String,
    pub requested_at_ms: u64,
    pub observed_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationOwnershipState {
    Absent,
    Owned,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationCreationCause {
    CallerRequested,
    IdempotentReopen,
}

pub trait ConversationCreationAudit: Send + Sync {
    fn record(&self, record: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationModeRequestState {
    Pending,
    Applied,
    NotApplied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationModeApplication {
    Deferred,
    Applied,
    Refused,
    Uncertain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationModeRequest {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub request_id: String,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub prior: ConversationApprovalMode,
    pub requested: ConversationApprovalMode,
    pub state: ConversationModeRequestState,
    pub application: Option<ConversationModeApplication>,
    pub requested_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationModeAuditPhase {
    Application,
    RecoveryRestored,
    RecoveryApplied,
}

pub trait ConversationModeAudit: Send + Sync {
    fn record_switch(
        &self,
        request: ConversationAgentSwitch,
        phase: SwitchAuditPhase,
        fallback: Option<Cause>,
    ) -> ConversationFuture<'_, ()>;
    fn record(
        &self,
        request: ConversationModeRequest,
        phase: ConversationModeAuditPhase,
    ) -> ConversationFuture<'_, ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationDeletionAuditRecord {
    pub conversation_id: ConversationId,
    pub owner: Owner,
    pub before: ConversationOwnershipState,
    pub after: ConversationOwnershipState,
    pub cause: ConversationDeletionCause,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub correlation_id: String,
    pub provider_session_id: Option<ExecutionSessionId>,
    pub provider_erasure: ProviderSessionErasure,
    pub requested_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationDeletionCause {
    CallerRequested,
}

pub trait ConversationDeletionAudit: Send + Sync {
    fn record(&self, record: ConversationDeletionAuditRecord) -> ConversationFuture<'_, ()>;
}
pub trait RuntimeReadiness: Send + Sync {
    fn wait(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledChoice {
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub approval_mode: ConversationApprovalMode,
}

pub trait ConversationRepository: Send + Sync {
    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>>;
    fn load_many(
        &self,
        ids: &[ConversationId],
    ) -> ConversationFuture<'_, Vec<Option<Conversation>>> {
        let ids = ids.to_vec();
        Box::pin(async move {
            let mut loaded = Vec::with_capacity(ids.len());
            for id in &ids {
                loaded.push(self.load(id).await?);
            }
            Ok(loaded)
        })
    }
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &OwnerTransfer,
        moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool>;
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationAdmissionSnapshot>>;
    fn create(&self, conversation: Conversation) -> ConversationFuture<'_, ConversationCreation>;
    fn begin_mode_change(
        &self,
        request: ConversationModeRequest,
    ) -> ConversationFuture<'_, ConversationModeRequest>;
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModeRequest>>;
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<ConversationModeRequest>>;
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest>;
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>>;
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>>;
    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest>;
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest>;
    fn begin_agent_switch(
        &self,
        request: ConversationAgentSwitch,
    ) -> ConversationFuture<'_, ConversationAgentSwitch>;
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationAgentSwitch>>;
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()>;
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()>;
    fn hand_off_model_request(
        &self,
        request: ConversationAgentSwitch,
    ) -> ConversationFuture<'_, ConversationAgentSwitch>;
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, ConversationAgentSwitch>;
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: SettledChoice,
    ) -> ConversationFuture<'_, Conversation>;
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool>;
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool>;
    fn owned(&self, owner: &Owner) -> ConversationFuture<'_, Vec<ConversationId>>;
    fn of_app(
        &self,
        organization: &OrganizationId,
        app: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>>;
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModeApplication,
    ) -> ConversationFuture<'_, ConversationModeRequest>;
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModeRequestState,
    ) -> ConversationFuture<'_, ConversationModeRequest>;
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation>;
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions>;
}

pub trait UnfinishedTurns: Send + Sync {
    fn mark(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
    fn clear(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
    fn defer(
        &self,
        id: &ConversationId,
        failures: u32,
        retry_at_ms: u64,
    ) -> ConversationFuture<'_, ()>;
    fn marked(&self) -> ConversationFuture<'_, Vec<UnfinishedMark>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfinishedMark {
    pub conversation_id: ConversationId,
    pub failures: u32,
    pub retry_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerTransfer {
    pub from: Owner,
    pub to: Owner,
    pub initiator: PrincipalId,
    pub surface: String,
    pub action: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnfinishedDeletions {
    pub conversations: Vec<ConversationId>,
    pub unreadable: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreationCount {
    pub owner: Owner,
    pub creator: PrincipalId,
    pub count: u32,
}

pub trait ConversationCreations: Send + Sync {
    fn creations(
        &self,
        organization: &OrganizationId,
        from_ms: u64,
        to_ms: u64,
    ) -> ConversationFuture<'_, Vec<CreationCount>>;
}

pub trait ConversationListing: Send + Sync {
    fn list(
        &self,
        owner: &Owner,
        archived: bool,
        limit: usize,
        reader: &Reader,
    ) -> ConversationFuture<'_, ListedConversations>;
    fn observe(
        &self,
        owner: &Owner,
        archived: bool,
        cursor: Option<ObservationCursor>,
        max_entries: usize,
        reader: &Reader,
    ) -> ConversationFuture<'_, ObservedConversations>;
    fn changes(
        &self,
        catalogue: &Catalogue,
        archived: bool,
        since: u64,
        after: Option<ChangeCursor>,
        limit: usize,
        reader: &Reader,
    ) -> ConversationFuture<'_, ChangedConversations>;
    fn listed(
        &self,
        ids: &[ConversationId],
        archived: bool,
        reader: &Reader,
    ) -> ConversationFuture<'_, Vec<ListedConversation>>;
    fn owners(&self) -> ConversationFuture<'_, Vec<Owner>>;
    fn owners_of_app(
        &self,
        organization: &OrganizationId,
        app: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<Owner>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalogue {
    pub owner: Owner,
    pub only_of_app: Option<PrincipalId>,
}

impl Catalogue {
    pub fn whole(owner: Owner) -> Self {
        Self {
            owner,
            only_of_app: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationCursor {
    pub incarnation: String,
    pub boundary: u64,
    pub creation: u64,
    pub id: ConversationId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedConversations {
    pub conversations: Vec<ListedConversation>,
    pub complete: bool,
    pub cursor: Option<ObservationCursor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeCursor {
    pub revision: u64,
    pub id: ConversationId,
    pub until: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    Listed(Box<ListedConversation>),
    Removed(ConversationId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedConversations {
    pub head: CatalogueHead,
    pub rows: Vec<(ChangeCursor, Changed)>,
    pub unreadable: usize,
    pub next: Option<ChangeCursor>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListedConversations {
    pub head: Option<CatalogueHead>,
    pub conversations: Vec<ListedConversation>,
    pub unreadable: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedConversation {
    pub conversation: Conversation,
    pub summary: ConversationSummary,
    pub held: Option<Capabilities>,
}

pub trait ConversationSummaries: Send + Sync {
    fn bind_answer(
        &self,
        id: &ConversationId,
        ask_id: &str,
        attempt: AnswerAttempt,
    ) -> ConversationFuture<'_, ()>;
    fn answer_attempt(
        &self,
        id: &ConversationId,
        ask_id: &str,
    ) -> ConversationFuture<'_, Option<AnswerAttempt>>;
    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<ConversationSummary>>;
    fn record(
        &self,
        id: &ConversationId,
        summary: ConversationSummary,
        project_id: &str,
        settled_by_principal: Option<&str>,
    ) -> ConversationFuture<'_, ()>;
    fn erase(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
    fn decisions(&self, id: &ConversationId) -> ConversationFuture<'_, DecisionsRead>;
    fn auto_picks_waiting(&self) -> ConversationFuture<'_, Vec<WaitingAutoPick>>;
    fn asks_waiting(&self) -> ConversationFuture<'_, Vec<(ConversationId, PrincipalId)>>;
    fn pause_auto_pick(
        &self,
        id: &ConversationId,
        ask_id: &str,
        paused_at_ms: Option<u64>,
    ) -> ConversationFuture<'_, bool>;
    fn stamp_call_pause_ended(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        ended_at_ms: u64,
    ) -> ConversationFuture<'_, Vec<ConversationId>>;
    fn waiting_asks_for_person(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<WaitingPersonAsk>>;
    fn decision_by_ask(
        &self,
        _conversation_id: Option<&ConversationId>,
        _ask_id: &str,
    ) -> ConversationFuture<'_, Option<StoredDecisionLogRow>> {
        Box::pin(async { Ok(None) })
    }
    fn explain_decision(
        &self,
        _conversation_id: &ConversationId,
        _ask_id: &str,
        _reason: &str,
        _explained_at_ms: u64,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn decision_log_page(
        &self,
        _organization: &OrganizationId,
        _principal: &PrincipalId,
        _project_id: Option<&str>,
        _cursor_rowid: Option<i64>,
        _limit: usize,
    ) -> ConversationFuture<'_, DecisionLogPage> {
        Box::pin(async {
            Ok(DecisionLogPage {
                rows: Vec::new(),
                next_cursor_rowid: None,
            })
        })
    }
    fn decision_log_all(
        &self,
        _organization: &OrganizationId,
        _principal: &PrincipalId,
        _project_id: Option<&str>,
    ) -> ConversationFuture<'_, Vec<StoredDecisionLogRow>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn delete_project_decisions(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
    ) -> ConversationFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn delete_decision(
        &self,
        _organization: &OrganizationId,
        _principal: &PrincipalId,
        _ask_id: &str,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn list_project_rules(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner_scope: &str,
        _include_inactive: bool,
        _include_history: bool,
    ) -> ConversationFuture<'_, Vec<StoredProjectRule>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn list_org_project_rules(
        &self,
        _organization: &OrganizationId,
        _owner_principal: &str,
    ) -> ConversationFuture<'_, Vec<StoredProjectRule>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn list_project_rule_proposals(
        &self,
        _organization: &OrganizationId,
        _project_id: Option<&str>,
        _owner_principal: &str,
    ) -> ConversationFuture<'_, Vec<StoredProjectRuleProposal>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn apply_project_rule_write(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner_scope: &str,
        _write: ProjectRuleWrite,
    ) -> ConversationFuture<'_, ProjectRuleWriteOutcome> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn record_rule_question(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner_scope: &str,
        _row: StoredRuleQuestion,
    ) -> ConversationFuture<'_, ()> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn open_rule_questions(
        &self,
        _organization: &OrganizationId,
        _project_id: Option<&str>,
        _owner_principal: &str,
    ) -> ConversationFuture<'_, Vec<StoredRuleQuestion>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn rule_question_by_ask(
        &self,
        _organization: &OrganizationId,
        _ask_id: &str,
    ) -> ConversationFuture<'_, Option<StoredRuleQuestion>> {
        Box::pin(async { Ok(None) })
    }
    fn rule_question_exists_for_source(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner_scope: &str,
        _source_ask_id: &str,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn resolve_rule_question(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner_scope: &str,
        _resolution: RuleQuestionResolution<'_>,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn waiting_ask_conversations_in_project(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner_principal: Option<&str>,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn helper_settings(
        &self,
        _organization: &OrganizationId,
        _owner: &PrincipalId,
        _project_id: Option<&str>,
    ) -> ConversationFuture<'_, StoredHelperSettings> {
        Box::pin(async {
            Ok(StoredHelperSettings {
                defaults: HelperSettingsFlags {
                    screen: false,
                    ..HelperSettingsFlags::default()
                },
                own: None,
                rev: 1,
            })
        })
    }
    fn update_helper_settings(
        &self,
        _organization: &OrganizationId,
        _owner: &PrincipalId,
        _project_id: Option<&str>,
        _change: HelperSettingsChange,
        _base_rev: u64,
    ) -> ConversationFuture<'_, StoredHelperSettings> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn channel_helper(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner: &PrincipalId,
    ) -> ConversationFuture<'_, Option<ConversationId>> {
        Box::pin(async { Ok(None) })
    }
    fn register_channel_helper(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
        _owner: &PrincipalId,
        _conversation_id: &ConversationId,
        _created_at_ms: u64,
    ) -> ConversationFuture<'_, ConversationId> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn channel_helpers_in_project(
        &self,
        _organization: &OrganizationId,
        _project_id: &str,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn helper_project_for_conversation(
        &self,
        _conversation_id: &ConversationId,
    ) -> ConversationFuture<'_, Option<HelperConversationBinding>> {
        Box::pin(async { Ok(None) })
    }
    fn due_screening_asks(&self) -> ConversationFuture<'_, Vec<DueScreeningAsk>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn surface_screening_ask(
        &self,
        _update: SurfaceScreeningUpdate,
    ) -> ConversationFuture<'_, Option<nessa_session_view::view::OwnerAsk>> {
        Box::pin(async { Ok(None) })
    }
    fn record_screening_prediction(
        &self,
        _conversation_id: &ConversationId,
        _ask_id: &str,
        _screening_note: Option<&str>,
        _prediction_json: Option<&str>,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn record_decision_change(
        &self,
        _conversation_id: &ConversationId,
        _ask_id: &str,
        _change: DecisionChangeRecord,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn changed_decisions(
        &self,
        _conversation_id: &ConversationId,
    ) -> ConversationFuture<'_, HashMap<String, String>> {
        Box::pin(async { Ok(HashMap::new()) })
    }
    fn record_follow_up(
        &self,
        _conversation_id: &ConversationId,
        _execution: &str,
        _ask_id: &str,
    ) -> ConversationFuture<'_, ()> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn follow_ups(
        &self,
        _conversation_id: &ConversationId,
    ) -> ConversationFuture<'_, HashMap<String, Vec<String>>> {
        Box::pin(async { Ok(HashMap::new()) })
    }
    fn withdraw_decision_change(
        &self,
        _conversation_id: &ConversationId,
        _execution: &str,
    ) -> ConversationFuture<'_, Option<String>> {
        Box::pin(async { Ok(None) })
    }
    fn owed_helper_turns(
        &self,
        _kind: HelperTurnKind,
        _after: i64,
    ) -> ConversationFuture<'_, OwedHelperTurns> {
        Box::pin(async { Ok(OwedHelperTurns::default()) })
    }
    fn close_helper_turn(
        &self,
        _conversation_id: &ConversationId,
        _ask_id: &str,
        _kind: HelperTurnKind,
        _at_ms: u64,
    ) -> ConversationFuture<'_, bool> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn reopen_returned_ask(&self, _reopen: ReopenReturnedAsk) -> ConversationFuture<'_, bool> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn helper_queue(
        &self,
        _organization: &OrganizationId,
        _owner: &PrincipalId,
        _project_id: Option<&str>,
        _answered_since_ms: u64,
    ) -> ConversationFuture<'_, StoredHelperQueue> {
        Box::pin(async { Ok(StoredHelperQueue::default()) })
    }
    fn list_helper_notes(
        &self,
        _organization: &OrganizationId,
        _owner: &PrincipalId,
        _project_id: Option<&str>,
    ) -> ConversationFuture<'_, StoredHelperNotes> {
        Box::pin(async { Ok(StoredHelperNotes::default()) })
    }
    fn upsert_helper_note(
        &self,
        _write: HelperNoteWrite,
    ) -> ConversationFuture<'_, StoredHelperNote> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn delete_helper_note(
        &self,
        _organization: &OrganizationId,
        _owner: &PrincipalId,
        _project_id: Option<&str>,
        _note_id: &str,
    ) -> ConversationFuture<'_, Option<String>> {
        Box::pin(async { Ok(None) })
    }
    fn convert_notes_to_rule_pointer(
        &self,
        _pointer: HelperNoteRulePointer,
    ) -> ConversationFuture<'_, u64> {
        Box::pin(async { Ok(0) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoredRuleSource {
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumption: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredProjectRuleHistoryEntry {
    pub rev: u64,
    pub action: String,
    pub actor_id: String,
    pub text: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredProjectRule {
    pub id: String,
    pub project_id: String,
    pub text: String,
    pub state: nessa_conversation_core::project_rules::RuleState,
    pub rev: u64,
    pub source: StoredRuleSource,
    pub topic_key: Option<String>,
    pub created_by: String,
    pub created_at_ms: u64,
    pub updated_by: String,
    pub updated_at_ms: u64,
    pub history: Vec<StoredProjectRuleHistoryEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredProjectRuleProposal {
    pub id: String,
    pub project_id: String,
    pub rule_id: Option<String>,
    pub base_rev: u64,
    pub proposed_text: String,
    pub proposer: String,
    pub source: StoredRuleSource,
    pub state: String,
    pub created_at_ms: u64,
    pub resolved_by: Option<String>,
    pub resolved_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRuleQuestion {
    pub project_id: String,
    pub owner_scope: String,
    pub ask_id: String,
    pub conversation_id: ConversationId,
    pub source_ask_id: String,
    pub topic_key: String,
    pub rule_id: Option<String>,
    pub base_rev: Option<u64>,
    pub rule_text: String,
    pub question: String,
    pub state: String,
    pub created_at_ms: u64,
    pub resolved_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleQuestionResolution<'a> {
    pub ask_id: &'a str,
    pub state: &'a str,
    pub rule_id: Option<&'a str>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperSettingsFlags {
    pub screen: bool,
    pub send_back: bool,
    pub easy_choices: EasyChoices,
    pub easy_after_seconds: u32,
    pub ask_why: bool,
    pub rule_questions: bool,
    pub agent: Option<String>,
    pub model: Option<String>,
}

impl HelperSettingsFlags {
    pub fn auto_pick(&self) -> DecisionSettings {
        DecisionSettings {
            auto_pick: self.easy_choices.picks_after_wait(),
            auto_pick_after_seconds: self.easy_after_seconds,
        }
    }

    pub fn helper_answers(&self) -> bool {
        self.easy_choices.helper_answers(self.screen)
    }
}

impl Default for HelperSettingsFlags {
    fn default() -> Self {
        Self {
            screen: true,
            send_back: false,
            easy_choices: EasyChoices::Wait,
            easy_after_seconds: DEFAULT_AUTO_PICK_SECONDS,
            ask_why: true,
            rule_questions: true,
            agent: None,
            model: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredHelperSettings {
    pub defaults: HelperSettingsFlags,
    pub own: Option<HelperSettingsFlags>,
    pub rev: u64,
}

impl StoredHelperSettings {
    pub fn effective(&self) -> HelperSettingsFlags {
        self.own.clone().unwrap_or_else(|| self.defaults.clone())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperSettingsKey {
    Screen,
    SendBack,
    AskWhy,
    RuleQuestions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperSettingsChange {
    Set {
        key: HelperSettingsKey,
        value: bool,
    },
    SetEasyChoices {
        level: EasyChoices,
        after_seconds: u32,
    },
    Inherit,
    Own,
    SetModel {
        agent: String,
        model: String,
    },
    ClearModel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperConversationBinding {
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub owner_id: PrincipalId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueScreeningAsk {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub ask: nessa_session_view::view::OwnerAsk,
    pub deadline_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceCause {
    Verdict,
    Timeout,
    HelperOff,
    TurnEnded,
    DispatchFailed,
}

impl SurfaceCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verdict => "verdict",
            Self::Timeout => "timeout",
            Self::HelperOff => "helper_off",
            Self::TurnEnded => "turn_ended",
            Self::DispatchFailed => "dispatch_failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperTurnKind {
    Learn,
    Reason,
}

#[derive(Clone, Debug)]
pub struct OwedHelperTurn {
    pub kind: HelperTurnKind,
    pub row: StoredDecisionLogRow,
}

#[derive(Clone, Debug, Default)]
pub struct OwedHelperTurns {
    pub turns: Vec<OwedHelperTurn>,
    pub next: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ReopenReturnedAsk {
    pub conversation_id: ConversationId,
    pub ask_id: String,
    pub reopened_ask_id: String,
    pub reopened_by: PrincipalId,
    pub reopened_at_ms: u64,
    pub summary: ConversationSummary,
    pub project_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceScreeningUpdate {
    pub conversation_id: ConversationId,
    pub ask_id: String,
    pub shown_at_ms: u64,
    pub cause: SurfaceCause,
    pub stakes: Option<String>,
    pub why_you: Option<String>,
    pub screening_note: Option<String>,
    pub prediction_json: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredHelperNote {
    pub project_id: String,
    pub note_id: String,
    pub text: String,
    pub source: String,
    pub topic_key: Option<String>,
    pub rule_id: Option<String>,
    pub rule_rev: Option<u64>,
    pub source_ask_id: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredHelperNotes {
    pub notes: Vec<StoredHelperNote>,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperNoteWrite {
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub owner_id: PrincipalId,
    pub note_id: Option<String>,
    pub new_note_id: String,
    pub text: String,
    pub source: String,
    pub topic_key: Option<String>,
    pub source_ask_id: Option<String>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperNoteRulePointer {
    pub organization_id: OrganizationId,
    pub project_id: String,
    pub owner_id: Option<PrincipalId>,
    pub topic_key: String,
    pub rule_id: String,
    pub rule_rev: u64,
    pub rule_text: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredHelperQueue {
    pub screening: u64,
    pub returned: Vec<StoredDecisionLogRow>,
    pub answered: Vec<StoredDecisionLogRow>,
    pub truncated: bool,
}

#[derive(Clone, Debug)]
pub enum ProjectRuleWrite {
    ConfirmNew {
        rule_id: String,
        base_rev: Option<u64>,
        text: String,
        source: StoredRuleSource,
        topic_key: Option<String>,
        actor_id: String,
        at_ms: u64,
    },
    Propose {
        proposal_id: String,
        rule_id: Option<String>,
        base_rev: u64,
        text: String,
        proposer: String,
        source: StoredRuleSource,
        at_ms: u64,
    },
    AcceptProposal {
        proposal_id: String,
        new_rule_id: String,
        expected_base_rev: Option<u64>,
        override_text: Option<String>,
        topic_key: Option<String>,
        actor_id: String,
        at_ms: u64,
    },
    RejectProposal {
        proposal_id: String,
        actor_id: String,
        at_ms: u64,
    },
    Edit {
        rule_id: String,
        base_rev: u64,
        text: String,
        topic_key: Option<String>,
        actor_id: String,
        at_ms: u64,
    },
    Retire {
        rule_id: String,
        base_rev: u64,
        actor_id: String,
        at_ms: u64,
    },
    Decline {
        rule_id: Option<String>,
        new_rule_id: String,
        base_rev: Option<u64>,
        text: Option<String>,
        source: StoredRuleSource,
        topic_key: Option<String>,
        actor_id: String,
        at_ms: u64,
    },
}

#[derive(Clone, Debug)]
pub struct ProjectRuleWriteOutcome {
    pub rule: Option<StoredProjectRule>,
    pub proposal: Option<StoredProjectRuleProposal>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DecisionChangeRecord {
    pub text: String,
    pub at_ms: u64,
    pub by: String,
    pub execution: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredDecisionLogRow {
    pub rowid: i64,
    pub conversation_id: ConversationId,
    pub organization_id: String,
    pub project_id: String,
    pub asked_of: Option<String>,
    pub ask: nessa_session_view::view::OwnerAsk,
    pub outcome: Option<nessa_session_view::view::OwnerDecisionOutcome>,
    pub settled_by_principal: Option<String>,
    pub settled_at_ms: Option<u64>,
    pub reason: Option<String>,
    pub explained_at_ms: Option<u64>,
    pub changes: Vec<DecisionChangeRecord>,
    pub asked_at_ms: u64,
    pub shown_at_ms: Option<u64>,
    pub prediction_choice: Option<u8>,
    pub surface_cause: Option<String>,
    pub reopened_ask_id: Option<String>,
}

pub(crate) const HELPER_ANSWER_WORDS: &str = ". Answered for me by my decision helper: ";

impl StoredDecisionLogRow {
    pub fn helper_answer(&self) -> Option<(&str, &str)> {
        match self.outcome.as_ref()? {
            nessa_session_view::view::OwnerDecisionOutcome::Decided {
                text,
                choice: Some(choice),
                settled_by: nessa_session_view::view::DecisionActor::Helper,
                ..
            } => {
                let label = self.ask.choices.get(usize::from(*choice))?.label.trim();
                let reason = text
                    .strip_prefix(label)?
                    .strip_prefix(HELPER_ANSWER_WORDS)?;
                Some((label, reason))
            }
            _ => None,
        }
    }

    pub fn can_show_anyway(&self) -> bool {
        can_show_anyway(self.outcome.as_ref(), self.reopened_ask_id.is_some())
    }
}

pub fn can_show_anyway(
    outcome: Option<&nessa_session_view::view::OwnerDecisionOutcome>,
    reopened: bool,
) -> bool {
    !reopened
        && matches!(
            outcome,
            Some(nessa_session_view::view::OwnerDecisionOutcome::Returned {
                settled_by: nessa_session_view::view::DecisionActor::Helper,
                ..
            })
        )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionLogPage {
    pub rows: Vec<StoredDecisionLogRow>,
    pub next_cursor_rowid: Option<i64>,
}

pub trait VoiceLeaseAuthority: Send + Sync {
    fn grant_live(
        &self,
        organization_id: &OrganizationId,
        principal_id: &PrincipalId,
        grant_id: &str,
    ) -> bool;
    fn lease_live(&self, organization_id: &OrganizationId, principal_id: &PrincipalId) -> bool;
    fn expired_lease_end_ms(
        &self,
        organization_id: &OrganizationId,
        principal_id: &PrincipalId,
    ) -> Option<u64>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingPersonAsk {
    pub conversation: ConversationId,
    pub title: String,
    pub running: bool,
    pub updated_at_ms: u64,
    pub ask: nessa_session_view::view::OwnerAsk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerAttempt {
    pub execution: ExecutionId,
    pub actor: ActionContext,
    pub settlement: Settlement,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DecisionsRead {
    pub decisions: Vec<OwnerDecision>,
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingAutoPick {
    pub conversation: ConversationId,
    pub organization: OrganizationId,
    pub owner: PrincipalId,
    pub ask: nessa_session_view::view::OwnerAsk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedImage {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmittedMessage {
    pub expected_ask_id: Option<String>,
    pub returns_ask: bool,
    pub follow_up_of: Option<String>,
    pub voice_grant_id: Option<String>,
    pub expected_selection: Option<(AgentId, ConversationModelId)>,
    pub uploads: Vec<SubmittedUpload>,
    pub text: String,
    pub images: Vec<SubmittedImage>,
    pub files: Vec<SubmittedFile>,
    pub artifact: Option<SubmittedArtifact>,
    pub person_words: Vec<SubmittedPersonWords>,
    pub sent_from: Option<SentFrom>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentFrom {
    pub client: String,
    pub spoken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedPersonWords {
    pub turn: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedArtifact {
    pub artifact: String,
    pub version: u32,
    pub quote: Option<String>,
    pub comment: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedFile {
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationFileLinkAuditRecord {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub execution_id: String,
    pub paths: Vec<String>,
    pub before: ConversationFileLinkState,
    pub after: ConversationFileLinkState,
    pub cause: ConversationFileLinkCause,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub observed_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationFileLinkState {
    NotNamed,
    Named,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationFileLinkCause {
    CallerSubmitted,
}

pub trait ConversationFileLinkAudit: Send + Sync {
    fn record_input(&self, _record: super::InputFileAudit) -> ConversationFuture<'_, ()> {
        Box::pin(async { Err(ConversationError::Audit) })
    }

    fn record(&self, record: ConversationFileLinkAuditRecord) -> ConversationFuture<'_, ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationTurnOriginAuditRecord {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub execution_id: String,
    pub request_id: String,
    pub origin: Option<super::TurnOrigin>,
    pub sent_from: Option<SentFrom>,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub observed_at_ms: u64,
}

pub trait ConversationTurnOriginAudit: Send + Sync {
    fn record(&self, record: ConversationTurnOriginAuditRecord) -> ConversationFuture<'_, ()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedFileNudgeDecision {
    Queued,
    NotQueued,
    AlreadyShown,
    PersonSpoke,
    LeaseChanged,
}

impl NamedFileNudgeDecision {
    pub fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::NotQueued => "not_queued",
            Self::AlreadyShown => "already_shown",
            Self::PersonSpoke => "person_spoke",
            Self::LeaseChanged => "lease_changed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedFileFound {
    Named,
    Created,
}

impl NamedFileFound {
    pub fn name(self) -> &'static str {
        match self {
            Self::Named => "named",
            Self::Created => "created",
        }
    }
}

pub const NAMED_FILE_NUDGE_SURFACE: &str = "nessa.named-file-nudge";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedFileNudgeAuditRecord {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub settled_execution: String,
    pub decision: NamedFileNudgeDecision,
    pub names: Vec<String>,
    pub found: Vec<NamedFileFound>,
    pub because: Option<String>,
    pub on_behalf_of_principal_id: PrincipalId,
    pub on_behalf_of_surface_id: String,
    pub observed_at_ms: u64,
}

pub trait NamedFileNudgeAudit: Send + Sync {
    fn record(&self, record: NamedFileNudgeAuditRecord) -> ConversationFuture<'_, ()>;
    fn decided(&self, conversation: &ConversationId, settled: &str)
        -> ConversationFuture<'_, bool>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentReleaseCause {
    ConversationClosed,
    ConversationDeleted,
    RevisionSettled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachmentRelease {
    pub organization_id: OrganizationId,
    pub conversation_id: ConversationId,
    pub cause: AttachmentReleaseCause,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub correlation_id: String,
}

pub trait ConversationAttachments: Send + Sync {
    fn holds_file<'a>(
        &'a self,
        _organization: &'a OrganizationId,
        _conversation: &'a ConversationId,
        _file: &'a nessa_agent_domain::agent_execution::prompts::UploadedFileReference,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async { Ok(false) })
    }

    fn offers_images(&self, agent: nessa_types::agents::AgentId, model: &str) -> bool;
    fn holds<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
        image: &'a ImageReference,
    ) -> ConversationFuture<'a, bool>;
    fn release(&self, release: AttachmentRelease) -> ConversationFuture<'_, ()>;
    fn release_file<'a>(
        &'a self,
        release: AttachmentRelease,
        file: &'a PublishedFile,
    ) -> ConversationFuture<'a, bool>;
    fn read_held(
        &self,
        range: HeldRange,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, HeldRangeError>> + Send + '_>>;

    fn read_held_whole(
        &self,
        whole: HeldRange,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, HeldRangeError>> + Send + '_>> {
        if whole.file.size() > whole.max_bytes as u64 {
            return Box::pin(async { Err(HeldRangeError::Unavailable) });
        }
        self.read_held_up_to(whole)
    }

    fn read_held_up_to(
        &self,
        range: HeldRange,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, HeldRangeError>> + Send + '_>> {
        Box::pin(async move {
            let left = range.file.size().saturating_sub(range.offset);
            let wanted = usize::try_from(left)
                .unwrap_or(usize::MAX)
                .min(range.max_bytes);
            let mut bytes = Vec::with_capacity(wanted);
            while bytes.len() < wanted {
                let read = self
                    .read_held(HeldRange {
                        offset: range.offset + bytes.len() as u64,
                        max_bytes: wanted - bytes.len(),
                        ..range.clone()
                    })
                    .await?;
                if read.is_empty() {
                    return Err(HeldRangeError::Unavailable);
                }
                bytes.extend_from_slice(&read);
            }
            Ok(bytes)
        })
    }
}

#[derive(Clone, Debug)]
pub struct HeldRange {
    pub organization_id: OrganizationId,
    pub principal_id: String,
    pub conversation_id: ConversationId,
    pub file: PublishedFile,
    pub offset: u64,
    pub max_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldRangeError {
    NotHeld,
    Busy,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedUpload {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
    pub name: String,
}
