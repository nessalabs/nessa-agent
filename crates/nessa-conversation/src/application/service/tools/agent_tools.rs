use super::super::creating::owned_threads::CREATE_STEP;
use super::super::reviewing::decision_helper::validate_project_id_opt;
use super::super::sending::running::running_turn;
use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use super::project_messages::{messages_its_project, OWN_WORDS_ONLY, WAITS_FOR_PERSON};
use crate::application::source_permits::SourcePermit;
use crate::application::ScreenTurn;
use crate::application::{
    is_app_tool, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, AgentToolAuditRecord, AgentToolRequest, AgentToolSource, DecisionsRead,
    PlaceRefused, RequestShape, StoredHelperSettings, ThreadAccess, CHANGE_WORKFLOWS_TOOL,
    LIST_RECORDS_TOOL, READ_MACHINES_TOOL, READ_RECORD_TOOL, READ_WORKFLOWS_TOOL,
    USE_MACHINES_TOOL, WRITE_RECORD_TOOL,
};
use crate::domain::Channel;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::sessions::SubmissionEffect;
use nessa_auth_ports::{
    application::app_credential::is_app_principal,
    domain::{AppNamespace, Owner, OwnerRef, PrincipalId},
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationSummary};
use nessa_session_view::view::{OwnerAsk, RaisedAccess};
use nessa_types::app_rights::PluginRight;
use tokio::sync::watch;
use tokio::sync::OwnedMutexGuard;

pub use super::tool_names::{
    ASK_OWNER_TOOL, CHANGE_BOOKMARKS_TOOL, CLOSE_THREAD_TOOL, CREATE_THREAD_TOOL,
    EDIT_ARTIFACT_TOOL, LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL, LIST_THREADS_TOOL,
    POST_MESSAGE_TOOL, PUBLISH_FILE_TOOL, READ_ARTIFACT_TOOL, READ_BOOKMARKS_TOOL,
    READ_CHANGES_TOOL, READ_FIELD_TOOL, READ_TURN_TOOL, REPLY_TO_ARTIFACT_COMMENT_TOOL,
    REQUEST_ACCESS_TOOL, SCREEN_TOOLS, SEND_MESSAGE_TOOL, SET_CHANGE_GUIDE_TOOL, SHOW_CARD_TOOL,
    SHOW_VIEW_TOOL, TYPE_TEXT_TOOL, UPDATE_PLAN_TOOL,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRequestOutcome {
    Asked,
    Held,
}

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

pub(in crate::application::service) enum AnswerState {
    Waiting,
    Unconfirmed,
    Answered,
}

fn needs_person(tool: &str) -> bool {
    [READ_BOOKMARKS_TOOL, CHANGE_BOOKMARKS_TOOL].contains(&tool)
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
        let holdings = self.inner.tools.app_holdings.as_ref();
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
        let holdings = self.inner.tools.app_holdings.as_ref();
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

    pub async fn ask_owner(
        &self,
        conversation: &ConversationId,
        initiator: &PrincipalId,
        ask: OwnerAsk,
    ) -> Result<(), ConversationError> {
        self.keep_ask(conversation, initiator, ask, None, None)
            .await
            .map(|_| ())
    }

    pub async fn ask_owner_in(
        &self,
        turn: &AgentToolSource,
        ask: OwnerAsk,
    ) -> Result<(), ConversationError> {
        let (conversation, asked_of) = (turn.conversation(), turn.asked_of());
        let turn = ScreenTurn {
            conversation: conversation.clone(),
            execution: turn.execution().to_owned(),
        };
        self.keep_ask(conversation, asked_of, ask, None, Some(&turn))
            .await
            .map(|_| ())
    }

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
            None,
        )
        .await
    }

    async fn keep_ask(
        &self,
        conversation: &ConversationId,
        asked_of: &PrincipalId,
        mut ask: OwnerAsk,
        raising: Option<RaisedAccess>,
        turn: Option<&ScreenTurn>,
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
        if let Some(turn) = turn {
            self.inner.tools.screen_asks.asked_person(turn, &ask.ask_id);
        }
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
        let physical = self
            .take_agent_tool_place(&source)
            .ok_or(ConversationError::Unavailable)?;
        let service = self.clone();
        let task = tokio::spawn(async move {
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
        });
        task.await.map_err(|_| ConversationError::Unavailable)?
    }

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
        let owner_initiated = owner_initiated
            && (!needs_person(&tool)
                || self
                    .person_wrote(&source, &snapshot.invocations, &execution)
                    .await?);
        let shared = match initiation.initiator() {
            Initiator::Shared(person) => Some(
                PrincipalId::new(person.person()).map_err(|_| ConversationError::InvalidInput)?,
            ),
            Initiator::Owner | Initiator::Grant(_) | Initiator::Agent(_) => None,
        };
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
        let record = load_conversation(self.inner.metadata.as_ref(), &source)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let closed = match (&target, tool.as_str()) {
            (Some(target), CLOSE_THREAD_TOOL) => Some((
                load_conversation(self.inner.metadata.as_ref(), target).await?,
                self.thread_creator(target),
            )),
            _ => None,
        };
        let conversation = source.to_string();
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
        let screen_offered = SCREEN_TOOLS.contains(&tool.as_str()).then(|| {
            let asks = &self.inner.tools.screen_asks;
            let turn = ScreenTurn {
                conversation: source.clone(),
                execution: execution.as_str().to_owned(),
            };
            asks.offered(&turn).is_some()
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
                SHOW_VIEW_TOOL => AccessAction::ViewShow,
                tool if SCREEN_TOOLS.contains(&tool) => AccessAction::ScreenUse,
                POST_MESSAGE_TOOL => AccessAction::Post,
                LIST_RECORDS_TOOL | READ_RECORD_TOOL => AccessAction::AppRecordsRead,
                WRITE_RECORD_TOOL => AccessAction::AppRecordsChange,
                READ_MACHINES_TOOL => AccessAction::AppMachinesRead,
                USE_MACHINES_TOOL => AccessAction::AppMachinesUse,
                READ_BOOKMARKS_TOOL => AccessAction::BookmarksRead,
                CHANGE_BOOKMARKS_TOOL => AccessAction::BookmarksChange,
                READ_WORKFLOWS_TOOL => AccessAction::WorkflowsRead,
                CHANGE_WORKFLOWS_TOOL => AccessAction::WorkflowsChange,
                _ => AccessAction::AgentTools,
            },
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape {
                app_holds: app_holds.as_deref(),
                app_needs,
                screen_offered,
                ..RequestShape::default()
            },
            target: None,
        });
        let decision = match (decision, &closed) {
            (AccessDecision::Allow { mut policies }, Some((child, creator))) => {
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
            .as_ref()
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
