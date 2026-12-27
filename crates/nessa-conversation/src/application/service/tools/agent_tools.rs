//! Resolve source authority before delegating to existing target operations.
use super::super::creating::owned_threads::CREATE_STEP;
use super::super::reviewing::decision_helper::validate_project_id_opt;
use super::super::sending::running::running_turn;
use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use super::project_messages::{messages_its_project, OWN_WORDS_ONLY, WAITS_FOR_PERSON};
use crate::application::source_permits::SourcePermit;
use crate::application::{
    is_app_tool, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, AgentToolAudit, AgentToolAuditRecord, AgentToolRequest, AgentToolSource,
    AppHoldings, DecisionsRead, PlaceRefused, RequestShape, StoredHelperSettings, ThreadAccess,
    CHANGE_WORKFLOWS_TOOL, LIST_RECORDS_TOOL, READ_MACHINES_TOOL, READ_RECORD_TOOL,
    READ_WORKFLOWS_TOOL, USE_MACHINES_TOOL, WRITE_RECORD_TOOL,
};
use crate::domain::Channel;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::sessions::SubmissionEffect;
use nessa_auth::application::app_credential::is_app_principal;
use nessa_auth::domain::{AppNamespace, Owner, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationSummary};
use nessa_session_view::view::{OwnerAsk, RaisedAccess};
use nessa_types::app_rights::PluginRight;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::sync::OwnedMutexGuard;

/// The one agent tool that only reads, and so is admitted under
/// [`AccessAction::ReadTurns`] in any turn of the owner's, one another agent
/// started included.
pub const READ_TURN_TOOL: &str = "read_turn";

/// The agent tool that asks the owner a question, and so is admitted under
/// [`AccessAction::AskOwner`] in any turn of the owner's.
pub const ASK_OWNER_TOOL: &str = "ask_owner";

/// The agent tool that asks the owner to raise the chat's access. It only
/// asks, as `ask_owner` does, and the owner's own access command is what
/// raises it; it is admitted under [`AccessAction::RequestAccess`], in a
/// turn the owner started only.
pub const REQUEST_ACCESS_TOOL: &str = "request_access";

/// The agent tool that reads its conversation's change, admitted under
/// [`AccessAction::ChangesRead`] in any turn of the owner's.
pub const READ_CHANGES_TOOL: &str = "read_changes";

/// The agent tool that writes the guide for that change, admitted under
/// [`AccessAction::ChangesGuideWrite`] in any turn of the owner's.
pub const SET_CHANGE_GUIDE_TOOL: &str = "set_change_guide";

/// What became of a request for more access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRequestOutcome {
    /// The owner is asked, on the red card.
    Asked,
    /// The chat already runs at that access or more: nothing to ask.
    Held,
}

/// The agent tool that, given another thread, closes it, and so is also
/// asked under [`AccessAction::CloseCreated`] on that thread.
pub const CLOSE_THREAD_TOOL: &str = "close_thread";

pub const CREATE_THREAD_TOOL: &str = "create_thread";

const START_THREAD_ABOVE: &str = "owner.start_thread_above";
const START_THREAD_ELSEWHERE: &str = "thread.start_elsewhere";
const MESSAGE_PROJECT_OWN_WORDS: &str = "agent.message_project_own_words";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThreadStart {
    pub access: Option<ConversationApprovalMode>,
    pub elsewhere: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::application::service) struct ToolAsks {
    pub(super) start: ThreadStart,
    pub(super) person_words: bool,
}

#[derive(Clone, Copy)]
enum ToolRefused {
    Above,
    Elsewhere,
    OwnWords,
    WaitsForPerson,
}

impl ToolRefused {
    fn by(policies: &[String]) -> Option<Self> {
        let named = |name| policies.iter().any(|policy| policy == name);
        if named(START_THREAD_ABOVE) {
            Some(Self::Above)
        } else if named(START_THREAD_ELSEWHERE) {
            Some(Self::Elsewhere)
        } else if named(MESSAGE_PROJECT_OWN_WORDS) {
            Some(Self::OwnWords)
        } else {
            None
        }
    }

    fn reason(self) -> &'static str {
        match self {
            Self::Above => ACCESS_ABOVE_CALLER,
            Self::Elsewhere => PLACE_REFUSED,
            Self::OwnWords => OWN_WORDS_ONLY,
            Self::WaitsForPerson => WAITS_FOR_PERSON,
        }
    }

    fn error(self) -> ConversationError {
        match self {
            Self::Above => ConversationError::AccessAboveCaller,
            Self::OwnWords => ConversationError::OwnWordsOnly,
            Self::WaitsForPerson => ConversationError::WaitsForPerson,
            Self::Elsewhere => ConversationError::PlaceRefused(PlaceRefused(
                "a thread on another machine needs access auto or full, since nobody can answer \
                 a review there, and an app's own chat can't start one"
                    .into(),
            )),
        }
    }
}

pub const ACCESS_ABOVE_CALLER: &str = "access_above_caller";
pub const PLACE_REFUSED: &str = "place_refused";

pub const PUBLISH_FILE_TOOL: &str = "publish_file";

pub const EDIT_ARTIFACT_TOOL: &str = "edit_artifact";

pub const READ_ARTIFACT_TOOL: &str = "read_artifact";

pub const LIST_ARTIFACT_COMMENTS_TOOL: &str = "list_artifact_comments";

pub const LIST_ARTIFACTS_TOOL: &str = "list_artifacts";

pub const REPLY_TO_ARTIFACT_COMMENT_TOOL: &str = "reply_to_artifact_comment";

/// The agent tool that records the agent's plan, admitted under
/// [`AccessAction::PlanWrite`] in any turn of the owner's.
pub const UPDATE_PLAN_TOOL: &str = nessa_session_view::plan::PLAN_TOOL;

pub const POST_MESSAGE_TOOL: &str = "post_message";

pub const LIST_THREADS_TOOL: &str = "list_threads";

pub const SEND_MESSAGE_TOOL: &str = "send_message";

pub(in crate::application::service) enum AnswerState {
    Waiting,
    Unconfirmed,
    Answered,
}

fn app_needs(tool: &str) -> Option<PluginRight> {
    match tool {
        CREATE_THREAD_TOOL | SEND_MESSAGE_TOOL | "stop_thread" | CLOSE_THREAD_TOOL => {
            Some(PluginRight::SessionsChange)
        }
        "subscribe" => Some(PluginRight::SessionsRead),
        PUBLISH_FILE_TOOL | EDIT_ARTIFACT_TOOL | REPLY_TO_ARTIFACT_COMMENT_TOOL => {
            Some(PluginRight::ArtifactsChange)
        }
        _ => None,
    }
}

impl ConversationService {
    pub(in crate::application::service) fn take_agent_tool_place(
        &self,
        source: &ConversationId,
    ) -> Option<SourcePermit> {
        self.inner.tools.agent_tool_admissions.try_acquire(source)
    }

    pub fn bind_app_holdings(&self, holdings: Arc<dyn AppHoldings>) {
        let _ = self.inner.tools.app_holdings.set(holdings);
    }

    pub async fn may_start_due_workflow(
        &self,
        owner: &Owner,
        maker: &PrincipalId,
    ) -> Result<bool, ConversationError> {
        let OwnerRef::Person(person) = owner.subject() else {
            return Ok(false);
        };
        let holds = if *maker == *person {
            None
        } else {
            Some(self.rights_of_app(maker).await?)
        };
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: owner.organization(),
                principal: person,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::WorkflowsStartDue,
            resource: AccessResource::Catalogue {
                owner,
                app_namespace: &AppNamespace::DEFAULT,
            },
            held: None,
            request: RequestShape {
                app_holds: holds.as_deref(),
                ..RequestShape::default()
            },
            target: None,
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    async fn app_holds(
        &self,
        source: &ConversationId,
        acting: Option<&PrincipalId>,
    ) -> Result<Vec<PluginRight>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), source)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let made_for = record.made_for();
        let Some(app) = made_for.filter(|app| acting.is_none_or(|acting| acting == *app)) else {
            return Ok(Vec::new());
        };
        self.rights_of_app(app).await
    }

    pub(in crate::application::service) async fn rights_of_app(
        &self,
        app: &PrincipalId,
    ) -> Result<Vec<PluginRight>, ConversationError> {
        let holdings = self.inner.tools.app_holdings.get();
        holdings
            .ok_or(ConversationError::Unavailable)?
            .holds(app)
            .await
    }

    pub(in crate::application::service) async fn project_of_app(
        &self,
        caller: &ConversationCaller,
        app: &PrincipalId,
    ) -> Result<Option<Channel>, ConversationError> {
        if !is_app_principal(app) {
            return Ok(None);
        }
        let holdings = self.inner.tools.app_holdings.get();
        let holdings = holdings.ok_or(ConversationError::Unavailable)?;
        let project = holdings.project_of(app).await?;
        match self.channel_for_creation(caller, project.as_ref()).await {
            Err(ConversationError::ChannelNotFound) => Ok(None),
            found => found,
        }
    }

    pub(in crate::application::service) async fn recover_answer(
        &self,
        id: &ConversationId,
        summary: Option<&ConversationSummary>,
        _writes: &OwnedMutexGuard<()>,
    ) -> Result<AnswerState, ConversationError> {
        let Some(summary) = summary else {
            return Ok(AnswerState::Waiting);
        };
        let Some(ask) = summary.ask() else {
            return Ok(AnswerState::Waiting);
        };
        let Some(attempt) = self.inner.summaries.answer_attempt(id, &ask.ask_id).await? else {
            return Ok(AnswerState::Waiting);
        };
        let history = self.committed_history(id).await?;
        let Some((invocation, effect)) = history
            .as_ref()
            .and_then(|history| history.snapshot())
            .map(|snapshot| snapshot.submission_effect(&attempt.execution))
            .transpose()?
            .flatten()
        else {
            return Ok(AnswerState::Waiting);
        };
        if invocation.actor != attempt.actor {
            return Err(ConversationError::Metadata);
        }
        let at_ms = match effect {
            SubmissionEffect::NotDelivered => return Ok(AnswerState::Waiting),
            SubmissionEffect::Unconfirmed => return Ok(AnswerState::Unconfirmed),
            SubmissionEffect::QueueAdmitted { at_ms }
            | SubmissionEffect::Injected { at_ms, .. } => {
                at_ms.ok_or(ConversationError::Unavailable)?
            }
        };
        let next = summary.clone().answering(
            Some(&ask.ask_id),
            invocation.request.user_message.text_str(),
            attempt.settlement,
            at_ms,
        );
        let settler = super::super::asked_of(invocation);
        self.record_summary(id, next, settler).await?;
        Ok(AnswerState::Answered)
    }

    pub(in crate::application::service) async fn repair_decision(
        &self,
        id: &ConversationId,
        expected: Option<&str>,
    ) -> Result<(), ConversationError> {
        let writes = self.inner.records.summary_writes().lock(id).await;
        let previous = self.inner.summaries.load(id).await?;
        let Some(ask) = previous.as_ref().and_then(ConversationSummary::ask) else {
            return Ok(());
        };
        if expected.is_none_or(|expected| ask.ask_id == expected) {
            self.recover_answer(id, previous.as_ref(), &writes).await?;
        }
        Ok(())
    }

    /// Keep the question an admitted turn asked its conversation's owner, in
    /// place of any earlier one, until the owner writes in the conversation,
    /// dated now. It is kept on the conversation's summary, written as every
    /// summary is, under the summary lock a delete erases it under: the list
    /// shows it from the next read, at the top and out of the archive, and
    /// the summary write that records the owner's answer takes it down.
    ///
    /// In a group's conversation the question is for `initiator`, the
    /// person who started the turn that asked it, not for every member.
    pub async fn ask_owner(
        &self,
        conversation: &ConversationId,
        initiator: &PrincipalId,
        ask: OwnerAsk,
    ) -> Result<(), ConversationError> {
        self.keep_ask(conversation, initiator, ask, None)
            .await
            .map(|_| ())
    }

    /// Ask the owner, as [`Self::ask_owner`] does, to raise the chat to
    /// `access`, for the agent's one-line `reason`. Nessa writes the question
    /// and the choices. A chat whose saved mode is already that access or
    /// more is not asked. That read is a courtesy, not a guard: the mode
    /// changes under its own lock, so a change landing at the same moment
    /// leaves at most one card too many or too few. Asking never raises the
    /// access, so neither grants anything.
    pub async fn request_access(
        &self,
        conversation: &ConversationId,
        initiator: &PrincipalId,
        access: RaisedAccess,
        ask_id: String,
        reason: String,
    ) -> Result<AccessRequestOutcome, ConversationError> {
        self.keep_ask(
            conversation,
            initiator,
            access.ask(ask_id, reason),
            Some(access),
        )
        .await
    }

    async fn keep_ask(
        &self,
        conversation: &ConversationId,
        asked_of: &PrincipalId,
        mut ask: OwnerAsk,
        raising: Option<RaisedAccess>,
    ) -> Result<AccessRequestOutcome, ConversationError> {
        ask.asked_at_ms = self.inner.clock.unix_milliseconds();
        ask.shown_at_ms = Some(ask.asked_at_ms);
        ask.check().map_err(|_| ConversationError::InvalidInput)?;
        let _writes = self.inner.records.summary_writes().lock(conversation).await;
        let record = match load_conversation(self.inner.metadata.as_ref(), conversation).await? {
            Some(record) if record.deletion().is_none() => {
                if raising.is_some_and(|access| access.held_at(record.approval_mode())) {
                    return Ok(AccessRequestOutcome::Held);
                }
                record
            }
            Some(_) => return Err(ConversationError::Deleted),
            None => return Err(ConversationError::NotFound),
        };
        ask.asked_of = Some(asked_of.as_str().to_owned());
        let mut previous = self.inner.summaries.load(conversation).await?;
        if matches!(
            self.recover_answer(conversation, previous.as_ref(), &_writes)
                .await?,
            AnswerState::Answered
        ) {
            previous = self.inner.summaries.load(conversation).await?;
        }
        let project_id = self.project_id_of(conversation).await?;
        self.validate_ask_rule_bases(record.organization(), &project_id, record.owner(), &ask)
            .await?;
        let entered_screening = self
            .prepare_ask_screening(&record, &project_id, asked_of, &mut ask)
            .await;
        let next = ConversationSummary::after_asking(previous.as_ref(), ask.clone());
        let replaced = next.settled().cloned();
        self.inner
            .summaries
            .record(conversation, next, &project_id, None)
            .await?;
        self.inner.live_changes.publish(conversation);
        let settings = self
            .auto_pick_settings(record.organization(), asked_of, &project_id)
            .await
            .ok();
        if let Some(replaced) = replaced {
            self.decision_traces()
                .settled(&self.telemetry(), conversation, &replaced);
            self.on_rule_question_settled(conversation, &project_id, &replaced, None)
                .await;
            self.after_ask_settled(conversation, &replaced);
        }
        self.decision_traces().asked(
            &self.telemetry(),
            conversation,
            record.agent(),
            &ask,
            settings,
        );
        if entered_screening {
            self.spawn_screen_turn(
                conversation.clone(),
                record.organization().clone(),
                project_id,
                asked_of.clone(),
                ask,
            );
        } else {
            self.wake_auto_pick();
        }
        Ok(AccessRequestOutcome::Asked)
    }

    /// What the conversation's agents asked its owner (`ask_owner`) and
    /// what became of each, newest first: for the owner alone, as the ask
    /// on a list row is.
    pub async fn decisions(
        &self,
        conversation: ConversationId,
        caller: ConversationCaller,
    ) -> Result<DecisionsRead, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), &conversation)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, &caller)?;
        self.repair_decision(&conversation, None).await?;
        let read = self.inner.summaries.decisions(&conversation).await?;
        let access = self.access();
        let mut decisions = Vec::with_capacity(read.decisions.len());
        for decision in read.decisions {
            if access
                .asked_of(&record, decision.ask.asked_of.as_deref(), &caller)?
                .is_some()
            {
                decisions.push(decision);
            }
        }
        if decisions.iter().any(|decision| decision.outcome.is_none()) {
            let answerer = ConversationCaller {
                principal_id: caller.answerer().clone(),
                person: None,
                ..caller.clone()
            };
            let lease_live = self.voice_lease_live(&caller.organization_id, caller.answerer());
            for decision in &mut decisions {
                if decision.outcome.is_none() {
                    if lease_live {
                        decision.auto_pick_paused = true;
                    }
                    decision.auto_pick_due_at_ms = self
                        .auto_pick_due(&record, &decision.ask, &answerer, decision.auto_pick_paused)
                        .await?;
                }
            }
        }
        Ok(DecisionsRead {
            decisions,
            complete: read.complete,
        })
    }

    pub async fn helper_settings(
        &self,
        caller: ConversationCaller,
        project_id: Option<String>,
    ) -> Result<StoredHelperSettings, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        validate_project_id_opt(project_id.as_deref())?;
        if let Some(project) = project_id.as_deref() {
            if !self.admits_project_read(&caller, project).await? {
                return Err(ConversationError::ChannelNotFound);
            }
        }
        self.inner
            .summaries
            .helper_settings(
                &caller.organization_id,
                caller.answerer(),
                project_id.as_deref(),
            )
            .await
    }

    /// Pause auto-pick on the caller's waiting ask `ask_id`, or resume it.
    /// The owner's alone, as the decisions are. False when that ask is not
    /// waiting, or was already so.
    pub async fn pause_auto_pick(
        &self,
        conversation: ConversationId,
        caller: ConversationCaller,
        ask_id: &str,
        paused: bool,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), &conversation)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, &caller)?;
        let _shared = self.shared_effect(&conversation, &caller).await?;
        // Read and written under the summary lock auto-pick records its
        // answer under: a pause either lands first and holds the pick, or
        // finds the ask answered and says it did not apply.
        let _writes = self
            .inner
            .records
            .summary_writes()
            .lock(&conversation)
            .await;
        let waiting = self
            .inner
            .summaries
            .decisions(&conversation)
            .await?
            .decisions
            .into_iter()
            .find(|decision| decision.ask.ask_id == ask_id && decision.outcome.is_none());
        let Some(waiting) = waiting else {
            return Ok(false);
        };
        if self
            .access()
            .asked_of(&record, waiting.ask.asked_of.as_deref(), &caller)?
            .is_none()
        {
            return Ok(false);
        }
        if waiting.auto_pick_paused == paused {
            return Ok(false);
        }
        let at_ms = paused.then(|| self.inner.clock.unix_milliseconds());
        let applied = self
            .inner
            .summaries
            .pause_auto_pick(&conversation, ask_id, at_ms)
            .await?;
        if applied {
            self.inner.live_changes.publish(&conversation);
            self.wake_auto_pick();
            self.decision_traces().event(
                &self.telemetry(),
                ask_id,
                if paused {
                    "auto_pick_paused"
                } else {
                    "auto_pick_resumed"
                },
                at_ms.unwrap_or_else(|| self.inner.clock.unix_milliseconds()),
            );
        }
        Ok(applied)
    }

    pub fn bind_agent_tool_audit(&self, audit: Arc<dyn AgentToolAudit>) {
        let _ = self.inner.tools.agent_tool_audit.set(audit);
    }

    /// The relay supplies the source identity; the saved running turn supplies
    /// its actor. Cedar decides whether it may represent the source owner.
    /// An admitted audit write is supervised even when its caller disappears.
    pub async fn admit_agent_tool(
        &self,
        source: ConversationId,
        call: String,
        tool: String,
        target: Option<ConversationId>,
        request: AgentToolRequest,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentToolSource, ConversationError> {
        self.admit_agent_tool_asking(
            source,
            call,
            tool,
            target,
            request,
            ToolAsks::default(),
            stop,
        )
        .await
    }

    pub async fn admit_agent_message(
        &self,
        source: ConversationId,
        call: String,
        target: ConversationId,
        request: AgentToolRequest,
        person_words: bool,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentToolSource, ConversationError> {
        self.admit_agent_tool_asking(
            source,
            call,
            SEND_MESSAGE_TOOL.to_owned(),
            Some(target),
            request,
            ToolAsks {
                person_words,
                ..ToolAsks::default()
            },
            stop,
        )
        .await
    }

    pub async fn admit_thread_start(
        &self,
        source: ConversationId,
        call: String,
        target: ConversationId,
        request: AgentToolRequest,
        start: ThreadStart,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentToolSource, ConversationError> {
        self.admit_agent_tool_asking(
            source,
            call,
            CREATE_THREAD_TOOL.to_owned(),
            Some(target),
            request,
            ToolAsks {
                start,
                ..ToolAsks::default()
            },
            stop,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn admit_agent_tool_asking(
        &self,
        source: ConversationId,
        call: String,
        tool: String,
        target: Option<ConversationId>,
        request: AgentToolRequest,
        asks: ToolAsks,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentToolSource, ConversationError> {
        if *stop.borrow() {
            return Err(ConversationError::Unavailable);
        }
        // Acquire before spawning, and transfer ownership into the detached
        // task. Source cancellation may release an observation slot, but not a
        // physical source admission still waiting for metadata or audit I/O.
        let physical = self
            .take_agent_tool_place(&source)
            .ok_or(ConversationError::Unavailable)?;
        let service = self.clone();
        tokio::spawn(async move {
            let _physical = physical;
            let _admission = service.admit().await?;
            service
                .authorize_admitted_agent_tool(
                    source,
                    call,
                    tool,
                    target,
                    request,
                    asks,
                    stop,
                    _physical,
                    &_admission,
                )
                .await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    /// Resolve and audit authority under the caller's existing admission. The
    /// held read prevents export/retirement from cutting this operation in two.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn authorize_admitted_agent_tool(
        &self,
        source: ConversationId,
        call: String,
        tool: String,
        target: Option<ConversationId>,
        request: AgentToolRequest,
        ToolAsks {
            start,
            person_words,
        }: ToolAsks,
        stop: watch::Receiver<bool>,
        _physical: crate::application::SourcePermit,
        _admission: &tokio::sync::RwLockReadGuard<'_, ()>,
    ) -> Result<AgentToolSource, ConversationError> {
        // Preserve an early existence diagnostic; this record is not the
        // source authority used after waiting for runtime evidence.
        load_conversation(self.inner.metadata.as_ref(), &source)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let live = self
            .live(&source)
            .await
            .ok_or(ConversationError::Unavailable)?;
        let snapshot = live
            .agent
            .session()
            .snapshot()
            .await
            .ok_or(ConversationError::Unavailable)?;
        let (lease, execution, actor, initiation) =
            running_turn(&snapshot, &call).ok_or(ConversationError::Unavailable)?;
        let principal =
            PrincipalId::new(actor.principal_id()).map_err(|_| ConversationError::InvalidInput)?;
        let owner_initiated = self
            .owner_alone_asked(
                &source,
                &snapshot,
                &execution,
                actor.principal_id(),
                initiation.initiator(),
            )
            .await?;
        let shared = match initiation.initiator() {
            Initiator::Shared(person) => Some(
                PrincipalId::new(person.person()).map_err(|_| ConversationError::InvalidInput)?,
            ),
            Initiator::Owner | Initiator::Grant(_) | Initiator::Agent(_) => None,
        };
        // A shared person's turn calls a tool only while a share still lets
        // them use the chat, asked as each of the agent's own calls is.
        let share_holds = match &shared {
            Some(person) => {
                self.shared_call(
                    &source,
                    person.as_str(),
                    super::super::sharing::shared_use::SharedToolCall {
                        turn: Some(execution.as_str()),
                        call: &call,
                        tool: &tool,
                    },
                )
                .await?
            }
            None => true,
        };
        let app_needs = app_needs(&tool);
        let app_holds = if app_needs.is_some() {
            Some(self.app_holds(&source, Some(&principal)).await?)
        } else if is_app_tool(&tool) {
            Some(self.app_holds(&source, None).await?)
        } else {
            None
        };
        let to_project = tool == SEND_MESSAGE_TOOL
            && messages_its_project(&source, target.as_ref(), initiation.initiator());
        let project_chat = match (tool.as_str(), &target) {
            (SEND_MESSAGE_TOOL, Some(target)) if to_project => Some(target),
            (LIST_THREADS_TOOL, _) => Some(&source),
            (
                super::super::reading::transcript::READ | super::super::reading::transcript::SEARCH,
                Some(target),
            ) => Some(target),
            _ => None,
        };
        let project_facts = match project_chat {
            Some(chat) => Some(self.project_facts(chat).await?),
            None => None,
        };
        // The snapshot fixes provenance; current metadata fixes resource
        // authority. In particular, a fence may have landed during live()
        // or snapshot(). Read it last, directly before synchronous Cedar.
        let record = load_conversation(self.inner.metadata.as_ref(), &source)
            .await?
            .ok_or(ConversationError::NotFound)?;
        // Closing another thread is also asked on that thread, with the
        // thread that created it, as the SDK's record of the spawn says, as
        // a fact: the policy decides whether this turn's thread is it.
        let closed = match (&target, tool.as_str()) {
            (Some(target), CLOSE_THREAD_TOOL) => Some((
                load_conversation(self.inner.metadata.as_ref(), target).await?,
                self.thread_creator(target),
            )),
            _ => None,
        };
        let conversation = source.to_string();
        // A turn a share started is asked about as the person who started
        // it, whose share decides it (`share.turn_tools`), never as the name
        // the chat was opened in, which may no longer act on it.
        let asked_as = shared.as_ref().unwrap_or(&principal);
        let subject = AccessSubject::AgentTurn {
            organization: record.organization(),
            principal: asked_as,
            owner_initiated,
            conversation: &conversation,
            is_helper: record.is_decision_helper(),
        };
        let in_project = project_facts.as_ref().map(|facts| {
            if to_project {
                self.decide_project_message(subject, facts, person_words)
            } else {
                self.decide_project_read(subject, facts)
            }
        });
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject,
            action: match tool.as_str() {
                READ_TURN_TOOL
                | LIST_ARTIFACTS_TOOL
                | READ_ARTIFACT_TOOL
                | LIST_ARTIFACT_COMMENTS_TOOL
                | super::super::reading::transcript::WHOAMI
                | super::super::reading::transcript::READ
                | super::super::reading::transcript::SEARCH
                | super::super::reading::transcript::ATTACHMENT
                | LIST_THREADS_TOOL => AccessAction::ReadTurns,
                SEND_MESSAGE_TOOL if to_project => AccessAction::ReadTurns,
                ASK_OWNER_TOOL => AccessAction::AskOwner,
                super::super::PROJECT_RULES_TOOL => AccessAction::ProjectRulesRead,
                super::super::DECISION_SCREEN_TOOL => AccessAction::DecisionScreen,
                super::super::HELPER_READ_PROJECT_CONTEXT_TOOL
                | super::super::HELPER_READ_CHAT_TOOL
                | super::super::HELPER_LIST_PROJECT_ARTIFACTS_TOOL
                | super::super::HELPER_READ_PROJECT_ARTIFACT_TOOL
                | super::super::HELPER_NOTES_EDIT_TOOL
                | super::super::HELPER_PROPOSE_RULE_TOOL => AccessAction::HelperContextRead,
                REQUEST_ACCESS_TOOL => AccessAction::RequestAccess,
                READ_CHANGES_TOOL => AccessAction::ChangesRead,
                SET_CHANGE_GUIDE_TOOL => AccessAction::ChangesGuideWrite,
                PUBLISH_FILE_TOOL | EDIT_ARTIFACT_TOOL | REPLY_TO_ARTIFACT_COMMENT_TOOL => {
                    AccessAction::PublishFile
                }
                UPDATE_PLAN_TOOL => AccessAction::PlanWrite,
                POST_MESSAGE_TOOL => AccessAction::Post,
                LIST_RECORDS_TOOL | READ_RECORD_TOOL => AccessAction::AppRecordsRead,
                WRITE_RECORD_TOOL => AccessAction::AppRecordsChange,
                READ_MACHINES_TOOL => AccessAction::AppMachinesRead,
                USE_MACHINES_TOOL => AccessAction::AppMachinesUse,
                READ_WORKFLOWS_TOOL => AccessAction::WorkflowsRead,
                CHANGE_WORKFLOWS_TOOL => AccessAction::WorkflowsChange,
                _ => AccessAction::AgentTools,
            },
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape {
                app_holds: app_holds.as_deref(),
                app_needs,
                ..RequestShape::default()
            },
            target: None,
        });
        let decision = match (decision, &closed) {
            (AccessDecision::Allow { mut policies }, Some((child, creator))) => {
                // A thread that is not saved is never another's to close.
                let Some(child) = child else {
                    return Err(ConversationError::NotFound);
                };
                match self.inner.access_policy.evaluate(&AccessAsk {
                    subject,
                    action: AccessAction::CloseCreated,
                    resource: AccessResource::created(child, creator.as_deref()),
                    held: None,
                    request: RequestShape::default(),
                    target: None,
                }) {
                    AccessDecision::Allow { policies: closing } => {
                        policies.extend(closing);
                        AccessDecision::Allow { policies }
                    }
                    refused => refused,
                }
            }
            (decision, _) => decision,
        };
        let mut refused_by = None;
        let decision = match (decision, in_project) {
            (AccessDecision::Allow { mut policies }, Some(in_project)) => match in_project {
                AccessDecision::Allow { policies: also } => {
                    policies.extend(also);
                    AccessDecision::Allow { policies }
                }
                refused => {
                    if let AccessDecision::Deny(AccessDenial::Forbidden { policies }) = &refused {
                        refused_by = ToolRefused::by(policies);
                    }
                    refused
                }
            },
            (decision, _) => decision,
        };
        let fresh_start = (start.access.is_some() || start.elsewhere)
            && tool == CREATE_THREAD_TOOL
            && !self.creation_spawned(
                principal.as_str(),
                actor.surface_id(),
                &AgentToolSource::step_action(&request.command, CREATE_STEP),
            );
        let starting = (fresh_start && target.is_some()).then(|| ThreadAccess {
            asked: start
                .access
                .unwrap_or(ConversationApprovalMode::Ask)
                .as_str(),
            current: record.approval_mode().as_str(),
            elsewhere: start.elsewhere,
        });
        let decision = match (decision, starting) {
            (AccessDecision::Allow { mut policies }, Some(thread_access)) => {
                match self.inner.access_policy.evaluate(&AccessAsk {
                    subject,
                    action: AccessAction::StartThread,
                    resource: AccessResource::of(&record),
                    held: None,
                    request: RequestShape {
                        thread_access: Some(thread_access),
                        ..RequestShape::default()
                    },
                    target: None,
                }) {
                    AccessDecision::Allow { policies: starting } => {
                        policies.extend(starting);
                        AccessDecision::Allow { policies }
                    }
                    AccessDecision::Deny(AccessDenial::Unavailable) => {
                        AccessDecision::Deny(AccessDenial::Unavailable)
                    }
                    refused => {
                        if let AccessDecision::Deny(AccessDenial::Forbidden { policies }) = &refused
                        {
                            refused_by = ToolRefused::by(policies);
                        }
                        refused
                    }
                }
            }
            (decision, _) => decision,
        };
        if to_project
            && matches!(decision, AccessDecision::Allow { .. })
            && self
                .waits_for_person(&source, &snapshot.invocations)
                .await?
        {
            refused_by = Some(ToolRefused::WaitsForPerson);
        }
        let (allowed, policies, reason) = match decision {
            AccessDecision::Allow { .. } if !share_holds => {
                (false, Vec::new(), Some("share_ended".into()))
            }
            AccessDecision::Allow { policies } => (
                refused_by.is_none(),
                policies,
                refused_by.map(|refused| refused.reason().to_owned()),
            ),
            AccessDecision::Deny(AccessDenial::Forbidden { policies }) => {
                let reason = refused_by.map_or("forbidden", ToolRefused::reason);
                (false, policies, Some(reason.into()))
            }
            AccessDecision::Deny(AccessDenial::NotPermitted) => {
                (false, Vec::new(), Some("not_permitted".into()))
            }
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                (false, Vec::new(), Some("policy_unavailable".into()))
            }
        };
        let audit = self
            .inner
            .tools
            .agent_tool_audit
            .get()
            .ok_or(ConversationError::Audit)?;
        audit
            .record(AgentToolAuditRecord {
                source: source.clone(),
                execution: execution.as_str().into(),
                lease: lease.as_str().into(),
                call,
                request: request.logical,
                command: request.command.clone(),
                tool,
                target,
                principal: actor.principal_id().into(),
                surface: actor.surface_id().into(),
                owner_initiated,
                allowed,
                policies,
                reason,
            })
            .await?;
        if !allowed {
            return Err(refused_by.map_or(ConversationError::NotFound, ToolRefused::error));
        }
        if *stop.borrow() {
            return Err(ConversationError::Unavailable);
        }
        let caller = ConversationCaller {
            organization_id: record.organization().clone(),
            principal_id: principal,
            surface_id: actor.surface_id().into(),
            action_id: request.command,
            // A tool of a turn a share started opens the chat on that share,
            // as every command a share admitted does.
            person: shared.clone(),
        };
        caller.actor()?;
        let asked_of = shared.unwrap_or_else(|| caller.principal_id.clone());
        Ok(AgentToolSource {
            caller,
            source,
            execution,
            lease,
            asked_of,
            made_for: record.made_for().cloned(),
            owned_by: match record.owner().subject() {
                OwnerRef::Person(person) => Some(person.clone()),
                OwnerRef::Group(_) => None,
            },
            owner_initiated,
        })
    }
}
