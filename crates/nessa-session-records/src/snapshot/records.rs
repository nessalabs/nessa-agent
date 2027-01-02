use super::{
    cancellation::Cancellation as InvocationCancellation,
    errors::{decode_result, Outcome, SavedError, StorageFailure},
    initiation::Initiation,
    permissions::{self, Actor, Cancellation, Choice, Input},
    settlement::Settlement,
    tools::{corrupt, Tool},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::{
    agent_execution::{
        executions::{ExecutionId, HostTurnFacts, Initiator, MessageChunk, MessageId, MessageKind},
        permissions::{
            PermissionEffect, PermissionId, PermissionReviewDeadline, PermissionToolClass,
            RefusalOutcome, ReviewDecline, ReviewDeclineId, ReviewDeclineReason,
            ReviewDeclineStage,
        },
        prompts::{
            AnsweredAsk, AppModelContext as DomainAppModelContext, ArtifactAsk, ImageReference,
            LinkedFile, McpAppSource, MessageSender, PersonWords,
            ProjectRuleContext as DomainProjectRuleContext, PromptText, UploadedFileReference,
            UserMessage, ViewId, ViewPress, ViewVersion,
        },
        questions::{
            AgentQuestion, AnswerOption, AnswerShape, Question, QuestionChoice, QuestionId,
        },
        sessions::ExecutionSessionId,
        tools::{McpTool, ToolCallId},
    },
    common::value_objects::{ImageMediaType, MediaType, Sha256Digest},
};
use nessa_agent_ports::agent_execution::{
    executions::{
        limits::validate_observation_id, ExecutionEvent, ExecutionRequest, ExecutionUpdate,
        PlanProgress, SubmissionMode,
    },
    permissions::{ApprovalRuleReference, DeclinedReview},
    providers::{ExecutionReport, ProviderIdentity},
    sessions::{
        storage::{InvocationRecord, StorageError, SubmissionAcknowledgement},
        HandoffId, NoteId,
    },
};
use nessa_types::app_identity::ExtensionAppId;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Provider {
    pub(super) name: String,
    pub(super) model_id: String,
    pub(super) context: String,
}
/// One image a saved user message refers to; the bytes are never saved here.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Image {
    pub(super) digest: String,
    pub(super) media_type: String,
    pub(super) size: u64,
}
impl From<&ImageReference> for Image {
    fn from(value: &ImageReference) -> Self {
        Self {
            digest: value.digest().to_string(),
            media_type: value.media_type().as_str().into(),
            size: value.size(),
        }
    }
}
impl Image {
    fn decode(self) -> Result<ImageReference, StorageError> {
        ImageReference::new(
            Sha256Digest::parse(&self.digest).map_err(corrupt)?,
            ImageMediaType::parse(&self.media_type).map_err(corrupt)?,
            self.size,
        )
        .map_err(corrupt)
    }
}
/// A durable uploaded input, independent of its eventual placement path.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UploadedFile {
    digest: String,
    media_type: String,
    size: u64,
    name: String,
}
impl From<&UploadedFileReference> for UploadedFile {
    fn from(file: &UploadedFileReference) -> Self {
        Self {
            digest: file.digest().to_string(),
            media_type: file.media_type().as_str().into(),
            size: file.size(),
            name: file.name().into(),
        }
    }
}
impl UploadedFile {
    fn decode(self) -> Result<UploadedFileReference, StorageError> {
        UploadedFileReference::new(
            Sha256Digest::parse(&self.digest).map_err(corrupt)?,
            MediaType::parse(&self.media_type).map_err(corrupt)?,
            self.size,
            self.name,
        )
        .map_err(corrupt)
    }
}
/// One file a saved user message points at. The path is all there is to save:
/// nothing was opened when the message was written and nothing is opened when
/// it is read back, so there is no content to have gone stale.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileLink {
    pub(super) path: String,
}
impl From<&LinkedFile> for FileLink {
    fn from(value: &LinkedFile) -> Self {
        Self {
            path: value.path().into(),
        }
    }
}
impl FileLink {
    /// Rebuild the value object, so a path edited on disk into one the domain
    /// would never have accepted is a corrupt record rather than a link the
    /// agent is handed.
    fn decode(self) -> Result<LinkedFile, StorageError> {
        LinkedFile::new(self.path).map_err(corrupt)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UserArtifact {
    pub(super) artifact: String,
    pub(super) version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) comment: Option<String>,
}
impl From<&ArtifactAsk> for UserArtifact {
    fn from(value: &ArtifactAsk) -> Self {
        Self {
            artifact: value.artifact().to_string(),
            version: value.version(),
            quote: value.quote().map(Into::into),
            comment: value.comment(),
        }
    }
}
impl UserArtifact {
    fn decode(self) -> Result<ArtifactAsk, StorageError> {
        ArtifactAsk::new(
            &self.artifact,
            self.version,
            self.quote.as_deref(),
            self.comment.as_deref(),
        )
        .map_err(corrupt)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UserPress {
    pub(super) view: String,
    pub(super) version: String,
    pub(super) action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) words: Option<String>,
}
impl From<&ViewPress> for UserPress {
    fn from(value: &ViewPress) -> Self {
        Self {
            view: value.view().to_string(),
            version: value.version().to_string(),
            action: value.action().to_owned(),
            words: value.words().map(str::to_owned),
        }
    }
}
impl UserPress {
    fn decode(self) -> Result<ViewPress, StorageError> {
        ViewPress::new(
            ViewId::read(&self.view).ok_or_else(|| corrupt("press view"))?,
            ViewVersion::read(&self.version).ok_or_else(|| corrupt("press version"))?,
            &self.action,
        )
        .and_then(|press| press.showing(self.words.as_deref()))
        .map_err(corrupt)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UserAnswered {
    pub(super) ask: String,
    pub(super) question: String,
    pub(super) options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) picked: Option<u8>,
}
impl From<&AnsweredAsk> for UserAnswered {
    fn from(value: &AnsweredAsk) -> Self {
        Self {
            ask: value.ask().to_owned(),
            question: value.question().to_owned(),
            options: value.options().map(str::to_owned).collect(),
            picked: value.picked(),
        }
    }
}
impl UserAnswered {
    fn decode(self) -> Result<AnsweredAsk, StorageError> {
        let options = self.options.iter().map(String::as_str);
        AnsweredAsk::new(&self.ask, &self.question, options, self.picked).map_err(corrupt)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedPersonWords {
    pub(super) turn: String,
    pub(super) text: String,
}
impl From<&PersonWords> for SavedPersonWords {
    fn from(value: &PersonWords) -> Self {
        Self {
            turn: value.turn().as_str().to_owned(),
            text: value.text().to_owned(),
        }
    }
}
impl SavedPersonWords {
    fn decode(self) -> Result<PersonWords, StorageError> {
        PersonWords::new(
            ExecutionId::new(self.turn).map_err(corrupt)?,
            PromptText::new(self.text).map_err(corrupt)?,
        )
        .map_err(corrupt)
    }
}
/// The MCP App a saved user message was written by, or carries the context
/// of: its tool call, and the server and tool that call was to.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct App {
    pub(super) execution_id: String,
    pub(super) tool_id: String,
    pub(super) server: String,
    pub(super) tool: String,
}
impl From<&McpAppSource> for App {
    fn from(value: &McpAppSource) -> Self {
        Self {
            execution_id: value.execution_id().as_str().into(),
            tool_id: value.tool_id().as_str().into(),
            server: value.tool().server().into(),
            tool: value.tool().tool().into(),
        }
    }
}
impl App {
    /// Rebuild the value object, so an identity or name edited on disk into
    /// one the domain refuses is a corrupt record.
    fn decode(self) -> Result<McpAppSource, StorageError> {
        McpAppSource::new(
            ExecutionId::new(self.execution_id).map_err(corrupt)?,
            ToolCallId::new(self.tool_id).map_err(corrupt)?,
            McpTool::new(self.server, self.tool).map_err(corrupt)?,
        )
        .map_err(corrupt)
    }
}
/// What one app gave the model to know, saved with the message it went
/// with, so a restored message sends what was taken for it
/// (`semantic_admission_restores_who_wrote_it_and_what_apps_gave_with_it`).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppModelContext {
    pub(super) app: App,
    pub(super) update: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(super) text: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(super) structured_content: Option<String>,
}
impl From<&DomainAppModelContext> for AppModelContext {
    fn from(value: &DomainAppModelContext) -> Self {
        Self {
            app: value.app().into(),
            update: value.update_id().into(),
            text: value.text().map(str::to_owned),
            structured_content: value.structured_content().map(str::to_owned),
        }
    }
}
impl AppModelContext {
    /// Rebuild the value object. An empty text is refused rather than read
    /// as none: no context is saved with one, so a record holding one was
    /// changed, and is not repaired.
    fn decode(self) -> Result<DomainAppModelContext, StorageError> {
        if self.text.as_deref() == Some("") {
            return Err(corrupt("an app context saved with an empty text"));
        }
        DomainAppModelContext::new(
            self.app.decode()?,
            &self.update,
            self.text,
            self.structured_content,
        )
        .map_err(corrupt)?
        .ok_or_else(|| corrupt("an app context saved with neither part"))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedProjectRule {
    pub(super) id: String,
    pub(super) rev: u64,
    pub(super) text: String,
}
impl From<&DomainProjectRuleContext> for SavedProjectRule {
    fn from(value: &DomainProjectRuleContext) -> Self {
        Self {
            id: value.id().to_owned(),
            rev: value.rev(),
            text: value.text().to_owned(),
        }
    }
}
impl SavedProjectRule {
    fn decode(self) -> Result<DomainProjectRuleContext, StorageError> {
        DomainProjectRuleContext::new(self.id, self.rev, self.text).map_err(corrupt)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Metadata {
    /// Absence is no resumption evidence; never infer origin from input shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) resumed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) decline: Option<SavedDecline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) cancellation_delivery: Option<SavedCancellation>,
    pub(super) target_event_offset: Option<usize>,
    pub(super) submission: Submission,
    pub(super) execution_id: String,
    /// Empty for a message of images or files alone.
    pub(super) user_message: String,
    pub(super) user_images: Vec<Image>,
    /// Empty when a message has no linked files.
    pub(super) user_files: Vec<FileLink>,
    /// Absent in records written before stored-file input existed means none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) user_uploads: Vec<UploadedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) user_artifact: Option<UserArtifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) user_press: Option<UserPress>,
    /// The agent's question the message answered; absent when it answered none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) user_answered: Option<UserAnswered>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) user_person_words: Vec<SavedPersonWords>,
    /// The app that wrote the message on the person's behalf; `null` when
    /// the person did. Required: a record without it is not of this shape
    /// (`deserialize_with` keeps serde from reading its absence as `None`).
    #[serde(deserialize_with = "Option::deserialize")]
    pub(super) user_app: Option<App>,
    /// The installed plugin that wrote the message; absent when none did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) user_plugin: Option<String>,
    /// Application-generated continuation, never simultaneously an app message.
    pub(super) user_internal: bool,
    /// What apps gave the model with this message; empty when none did.
    pub(super) user_app_model_context: Vec<AppModelContext>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) user_project_rules: Vec<SavedProjectRule>,
    pub(super) estimated_input_tokens: u64,
    pub(super) reserved_output_tokens: u32,
    pub(super) actor: Actor,
    /// Who started the turn and whether its tools were checked.
    pub(super) initiation: Initiation,
    /// The host's facts about the turn, base64; absent when it gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) host_facts: Option<String>,
    /// The notes the turn took, in the order it took them; absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) notes: Vec<String>,
    /// The handoff the turn took; absent when it took none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) handoff: Option<String>,
    pub(super) acknowledgement: Acknowledgement,
    pub(super) provider_report: Option<Settlement>,
    pub(super) local_cancellation: Option<InvocationCancellation>,
    pub(super) local_outcome: Option<Outcome>,
    /// The stop of this turn alone that was accepted; absent when none was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) stop_asked: Option<InvocationCancellation>,
    pub(super) result: Option<Result<Outcome, SavedError>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Acknowledgement {
    Pending,
    Acknowledged,
    Failed {
        audit: Option<SavedError>,
        storage: Option<StorageFailure>,
    },
}
impl From<&SubmissionAcknowledgement> for Acknowledgement {
    fn from(value: &SubmissionAcknowledgement) -> Self {
        match value {
            SubmissionAcknowledgement::Pending => Self::Pending,
            SubmissionAcknowledgement::Acknowledged => Self::Acknowledged,
            SubmissionAcknowledgement::Failed { audit, storage } => Self::Failed {
                audit: audit.clone().map(Into::into),
                storage: storage.clone().map(Into::into),
            },
        }
    }
}
impl TryFrom<Acknowledgement> for SubmissionAcknowledgement {
    type Error = StorageError;

    fn try_from(value: Acknowledgement) -> Result<Self, Self::Error> {
        Ok(match value {
            Acknowledgement::Pending => Self::Pending,
            Acknowledgement::Acknowledged => Self::Acknowledged,
            Acknowledgement::Failed { audit, storage } => Self::Failed {
                audit: audit.map(TryInto::try_into).transpose()?,
                storage: storage.map(TryInto::try_into).transpose()?,
            },
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event<T = String> {
    pub(super) message_id: Option<String>,
    pub(super) execution_id: String,
    pub(super) update: Update<T>,
    /// The hooks choice of the process start that produced the event. Absent
    /// for a start without one, and on events saved before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) native_hooks: Option<bool>,
    /// When the session received the event, in Unix milliseconds. Absent on
    /// events saved before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) at_ms: Option<u64>,
    /// The session stamped `at_ms` when it queued the report. Absent means a
    /// provider time, which the session may replace.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) session_arrival: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Update<T = String> {
    Finished(Outcome),
    Text(T),
    Thought(T),
    Tool(Tool),
    SubagentTool {
        parent_id: String,
        tool: Tool,
    },
    PermissionCancelled(Cancellation),
    ReviewDeclined {
        id: String,
        tool: Option<String>,
        reason: DeclineReason,
        outcome: DeclineOutcome,
        delivery: DeclineDelivery,
        /// Present exactly when `outcome` stops the turn or closes the session.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<StoppingRule>,
    },
    PermissionRequested {
        id: String,
        tool: Tool,
        input: Input,
        options: Vec<Choice>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deadline: Option<SavedDeadline>,
    },
    PermissionAnswered {
        id: String,
        tool_id: String,
        effect: SavedEffect,
        basis: permissions::AnsweredBasis,
    },
    DeadlineAnswered {
        id: String,
        effect: SavedEffect,
        reason: String,
    },
    QuestionAsked {
        id: String,
        message: String,
        questions: Vec<Asked>,
    },
    QuestionAnswered {
        id: String,
        choices: Option<Vec<Picked>>,
    },
    QuestionClosed {
        id: String,
    },
    Plan {
        completed: u16,
        in_progress: u16,
        total: u16,
    },
}
/// One saved question: what was asked, and what could be chosen.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asked {
    pub(super) key: String,
    pub(super) prompt: String,
    pub(super) header: Option<String>,
    pub(super) many: bool,
    /// The field the asker named for prose. A restored ask that lost it would
    /// send the answerer's words to a field the schema does not have.
    pub(super) free_text_key: Option<String>,
    /// Whether the asker said this may not be skipped. Lost on restore, a
    /// required question would quietly become an optional one.
    pub(super) required: bool,
    pub(super) options: Vec<AskedOption>,
}
/// What was saved as chosen for one question.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Picked {
    pub(super) key: String,
    pub(super) values: Vec<String>,
    pub(super) own_words: Option<String>,
}
/// One saved answer a question offered.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AskedOption {
    pub(super) value: String,
    pub(super) label: String,
    pub(super) description: Option<String>,
}
/// A deadline saved with the review that was waiting on it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedDeadline {
    pub(super) class: SavedClass,
    pub(super) wait_ms: u64,
    pub(super) effect: SavedEffect,
    pub(super) reason: String,
    /// Whether the selected refusal stops the turn.
    pub(super) stops_turn: bool,
    /// Unix milliseconds the live worker promised, when it promised one.
    /// Restoring it does not re-arm the review.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) due_at_ms: Option<u64>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum SavedClass {
    ReadOnly,
    Other,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum SavedEffect {
    Allow,
    Deny,
}
impl From<PermissionEffect> for SavedEffect {
    fn from(effect: PermissionEffect) -> Self {
        match effect {
            PermissionEffect::Allow => Self::Allow,
            PermissionEffect::Deny => Self::Deny,
        }
    }
}
impl From<SavedEffect> for PermissionEffect {
    fn from(effect: SavedEffect) -> Self {
        match effect {
            SavedEffect::Allow => Self::Allow,
            SavedEffect::Deny => Self::Deny,
        }
    }
}
/// The configured rule that required a stop, saved with the declined review.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoppingRule {
    pub(super) rule_id: String,
    pub(super) revision: String,
    pub(super) granted_by: Actor,
}

#[derive(Serialize, Deserialize)]
pub(super) enum DeclineReason {
    ToolNotReviewable,
    UnreadableRequest,
    UnusableOptions,
}
#[derive(Serialize, Deserialize)]
pub(super) enum DeclineOutcome {
    Continue,
    EndTurn,
    CloseSession,
}
#[derive(Serialize, Deserialize)]
pub(super) enum DeclineDelivery {
    Selected,
    WriteConfirmed,
    WriteUnconfirmed,
    WriteNotAttempted,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedDecline {
    event: super::scheduling::SchedulingEvent,
    acknowledged: bool,
}
impl From<&nessa_agent_ports::agent_execution::sessions::DeclineDecision> for SavedDecline {
    fn from(value: &nessa_agent_ports::agent_execution::sessions::DeclineDecision) -> Self {
        Self {
            event: value.event().clone().into(),
            acknowledged: value.acknowledged(),
        }
    }
}
impl SavedDecline {
    pub(super) fn decode(
        self,
    ) -> Result<nessa_agent_ports::agent_execution::sessions::DeclineDecision, StorageError> {
        Ok(
            nessa_agent_ports::agent_execution::sessions::DeclineDecision::new(
                self.event.decode()?,
                self.acknowledged,
            ),
        )
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedCancellation {
    event: super::scheduling::SchedulingEvent,
    acknowledged: bool,
}
impl From<&nessa_agent_ports::agent_execution::sessions::CancellationDecision>
    for SavedCancellation
{
    fn from(value: &nessa_agent_ports::agent_execution::sessions::CancellationDecision) -> Self {
        Self {
            event: value.event().clone().into(),
            acknowledged: value.acknowledged(),
        }
    }
}
impl SavedCancellation {
    pub(super) fn decode(
        self,
    ) -> Result<nessa_agent_ports::agent_execution::sessions::CancellationDecision, StorageError>
    {
        Ok(
            nessa_agent_ports::agent_execution::sessions::CancellationDecision::new(
                self.event.decode()?,
                self.acknowledged,
            ),
        )
    }
}
impl From<&InvocationRecord> for Metadata {
    fn from(value: &InvocationRecord) -> Self {
        Self {
            resumed_from: value.resumed_from.as_ref().map(|id| id.as_str().into()),
            decline: value.decline.as_ref().map(Into::into),
            cancellation_delivery: value.cancellation_delivery.as_ref().map(Into::into),
            target_event_offset: value.target_event_offset,
            submission: value.submission.into(),
            execution_id: value.request.execution_id.as_str().into(),
            user_message: value.request.user_message.text_str().into(),
            user_images: value
                .request
                .user_message
                .images()
                .iter()
                .map(Into::into)
                .collect(),
            user_uploads: value
                .request
                .user_message
                .uploads()
                .iter()
                .map(UploadedFile::from)
                .collect(),
            user_files: value
                .request
                .user_message
                .files()
                .iter()
                .map(Into::into)
                .collect(),
            user_press: value.request.user_message.press().map(UserPress::from),
            user_answered: value
                .request
                .user_message
                .answered()
                .map(UserAnswered::from),
            user_artifact: value
                .request
                .user_message
                .artifact()
                .map(UserArtifact::from),
            user_person_words: value
                .request
                .user_message
                .person_words()
                .iter()
                .map(Into::into)
                .collect(),
            user_app: match value.request.user_message.sender() {
                MessageSender::Person | MessageSender::Internal => None,
                MessageSender::App(app) => Some(app.into()),
                MessageSender::Agent(_) | MessageSender::Plugin(_) => None,
            },
            user_plugin: match value.request.user_message.sender() {
                MessageSender::Plugin(plugin) => Some(plugin.as_str().to_owned()),
                _ => None,
            },
            user_internal: matches!(value.request.user_message.sender(), MessageSender::Internal),
            user_app_model_context: value
                .request
                .user_message
                .app_model_context()
                .iter()
                .map(Into::into)
                .collect(),
            user_project_rules: value
                .request
                .user_message
                .project_rules()
                .iter()
                .map(Into::into)
                .collect(),
            estimated_input_tokens: value.request.estimated_input_tokens,
            reserved_output_tokens: value.request.reserved_output_tokens,
            actor: (&value.actor).into(),
            initiation: (&value.initiation).into(),
            host_facts: value
                .host_facts
                .as_ref()
                .map(|facts| STANDARD.encode(facts.as_bytes())),
            notes: value.notes.iter().map(|id| id.as_str().into()).collect(),
            handoff: value.handoff.as_ref().map(|id| id.as_str().into()),
            acknowledgement: (&value.acknowledgement).into(),
            provider_report: value.provider_report.clone().map(Into::into),
            local_cancellation: value.local_cancellation.as_ref().map(Into::into),
            local_outcome: value.local_outcome.map(Into::into),
            stop_asked: value.stop_asked.as_ref().map(Into::into),
            result: value
                .result
                .clone()
                .map(|result| result.map(Into::into).map_err(Into::into)),
        }
    }
}
fn saved_effect(effect: PermissionEffect) -> SavedEffect {
    effect.into()
}

pub(super) fn saved_deadline(deadline: &PermissionReviewDeadline) -> SavedDeadline {
    SavedDeadline {
        class: match deadline.class() {
            PermissionToolClass::ReadOnly => SavedClass::ReadOnly,
            PermissionToolClass::Other => SavedClass::Other,
        },
        wait_ms: nessa_agent_domain::agent_execution::permissions::wait_ms(deadline.wait()),
        effect: saved_effect(deadline.effect()),
        reason: deadline.reason().to_owned(),
        stops_turn: deadline.stops_turn(),
        due_at_ms: deadline.due_at_ms(),
    }
}

/// A deadline that is not one this build can record is absent. The review
/// then waits for a person, and the card does not promise a decision. A
/// wrong-typed deadline never reaches here: serde rejects it as corrupt
/// before this runs. Restoring does not arm the deadline: the provider
/// request died with the process that saved it.
pub(super) fn restore_deadline(saved: SavedDeadline) -> Option<PermissionReviewDeadline> {
    let class = match saved.class {
        SavedClass::ReadOnly => PermissionToolClass::ReadOnly,
        SavedClass::Other => PermissionToolClass::Other,
    };
    PermissionReviewDeadline::new(
        class,
        std::time::Duration::from_millis(saved.wait_ms),
        saved.effect.into(),
        saved.reason,
    )
    .ok()
    .and_then(|deadline| deadline.restored(saved.stops_turn, saved.due_at_ms).ok())
}

impl<'a> From<&'a ExecutionEvent> for Event<&'a str> {
    fn from(event: &'a ExecutionEvent) -> Self {
        Self {
            message_id: match event.update() {
                ExecutionUpdate::Message(chunk) => chunk.message_id().map(str::to_owned),
                _ => None,
            },
            execution_id: event.execution_id().as_str().into(),
            native_hooks: event.native_hooks(),
            at_ms: event.observed_at_ms(),
            session_arrival: event.session_arrival(),
            update: match event.update() {
                ExecutionUpdate::Finished(outcome) => Update::Finished((*outcome).into()),
                ExecutionUpdate::Message(chunk) => match chunk.kind() {
                    MessageKind::Text => Update::Text(chunk.as_str()),
                    MessageKind::Thought => Update::Thought(chunk.as_str()),
                },
                ExecutionUpdate::Tool(tool) => Update::Tool(tool.into()),
                ExecutionUpdate::SubagentTool { parent_id, update } => Update::SubagentTool {
                    parent_id: parent_id.as_str().into(),
                    tool: update.into(),
                },
                ExecutionUpdate::PermissionCancelled(cancellation) => {
                    Update::PermissionCancelled(cancellation.into())
                }
                ExecutionUpdate::ReviewDeclined(review) => Update::ReviewDeclined {
                    id: review.id().as_str().into(),
                    tool: review.decline().declared().map(str::to_owned),
                    reason: match review.decline().reason() {
                        ReviewDeclineReason::ToolNotReviewable => DeclineReason::ToolNotReviewable,
                        ReviewDeclineReason::UnreadableRequest => DeclineReason::UnreadableRequest,
                        ReviewDeclineReason::UnusableOptions => DeclineReason::UnusableOptions,
                    },
                    outcome: match review.decline().outcome() {
                        RefusalOutcome::Continue => DeclineOutcome::Continue,
                        RefusalOutcome::EndTurn => DeclineOutcome::EndTurn,
                        RefusalOutcome::CloseSession => DeclineOutcome::CloseSession,
                    },
                    delivery: match review.stage() {
                        ReviewDeclineStage::Selected => DeclineDelivery::Selected,
                        ReviewDeclineStage::WriteConfirmed => DeclineDelivery::WriteConfirmed,
                        ReviewDeclineStage::WriteUnconfirmed => DeclineDelivery::WriteUnconfirmed,
                        ReviewDeclineStage::WriteNotAttempted => DeclineDelivery::WriteNotAttempted,
                    },
                    rule: review.rule().map(|rule| StoppingRule {
                        rule_id: rule.rule_id().into(),
                        revision: rule.revision().into(),
                        granted_by: rule.granted_by().into(),
                    }),
                },
                ExecutionUpdate::PermissionRequested {
                    id,
                    tool_id,
                    observation,
                    input,
                    options,
                    deadline,
                } => Update::PermissionRequested {
                    id: id.as_str().into(),
                    tool: Tool::observation(tool_id, observation),
                    input: input.into(),
                    options: permissions::choices(options),
                    deadline: deadline.as_ref().map(saved_deadline),
                },
                ExecutionUpdate::PermissionAnswered {
                    id,
                    tool_id,
                    effect,
                    basis,
                } => Update::PermissionAnswered {
                    id: id.as_str().into(),
                    tool_id: tool_id.as_str().into(),
                    effect: saved_effect(*effect),
                    basis: basis.into(),
                },
                ExecutionUpdate::DeadlineAnswered { id, effect, reason } => {
                    Update::DeadlineAnswered {
                        id: id.as_str().into(),
                        effect: saved_effect(*effect),
                        reason: reason.as_str().into(),
                    }
                }
                ExecutionUpdate::QuestionAnswered { id, choices } => Update::QuestionAnswered {
                    id: id.as_str().into(),
                    choices: choices.as_ref().map(|choices| {
                        choices
                            .iter()
                            .map(|choice| Picked {
                                key: choice.key().into(),
                                values: choice.values().map(str::to_owned).collect(),
                                own_words: choice.own_words().map(str::to_owned),
                            })
                            .collect()
                    }),
                },
                ExecutionUpdate::QuestionClosed { id } => Update::QuestionClosed {
                    id: id.as_str().into(),
                },
                ExecutionUpdate::Plan(plan) => Update::Plan {
                    completed: plan.completed(),
                    in_progress: plan.in_progress(),
                    total: plan.total(),
                },
                ExecutionUpdate::QuestionAsked { id, question } => Update::QuestionAsked {
                    id: id.as_str().into(),
                    message: question.message().into(),
                    questions: question
                        .questions()
                        .iter()
                        .map(|asked| Asked {
                            key: asked.key().into(),
                            prompt: asked.prompt().into(),
                            header: asked.header().map(str::to_owned),
                            many: asked.shape() == AnswerShape::Many,
                            free_text_key: asked.free_text_key().map(str::to_owned),
                            required: asked.required(),
                            options: asked
                                .options()
                                .iter()
                                .map(|option| AskedOption {
                                    value: option.value().into(),
                                    label: option.label().into(),
                                    description: option.description().map(str::to_owned),
                                })
                                .collect(),
                        })
                        .collect(),
                },
            },
        }
    }
}
impl From<&ProviderIdentity> for Provider {
    fn from(value: &ProviderIdentity) -> Self {
        Self {
            name: value.name().into(),
            model_id: value.model_id().into(),
            context: value.context().into(),
        }
    }
}
impl Provider {
    pub(super) fn decode(self) -> Result<ProviderIdentity, StorageError> {
        ProviderIdentity::new(self.name, self.model_id, self.context).map_err(corrupt)
    }
}
impl Metadata {
    pub(super) fn decode(self) -> Result<InvocationRecord, StorageError> {
        let initiation = self.initiation.decode()?;
        let sender = match (
            initiation.initiator(),
            self.user_internal,
            self.user_app,
            self.user_plugin,
        ) {
            (Initiator::Agent(source), false, None, None) => MessageSender::Agent(source.clone()),
            (Initiator::Agent(_), ..)
            | (_, true, Some(_), _)
            | (_, true, _, Some(_))
            | (_, _, Some(_), Some(_)) => return Err(corrupt("input has two senders")),
            (_, false, None, None) => MessageSender::Person,
            (_, true, None, None) => MessageSender::Internal,
            (_, false, Some(app), None) => MessageSender::App(app.decode()?),
            (_, false, None, Some(plugin)) => {
                MessageSender::Plugin(ExtensionAppId::new(plugin).map_err(corrupt)?)
            }
        };
        Ok(InvocationRecord {
            decline: self.decline.map(SavedDecline::decode).transpose()?,
            cancellation_delivery: self
                .cancellation_delivery
                .map(SavedCancellation::decode)
                .transpose()?,
            resumed_from: self
                .resumed_from
                .map(ExecutionId::new)
                .transpose()
                .map_err(corrupt)?,
            target_event_offset: self.target_event_offset,
            submission: self.submission.into(),
            request: ExecutionRequest {
                execution_id: ExecutionId::new(self.execution_id).map_err(corrupt)?,
                user_message: UserMessage::new(
                    (!self.user_message.is_empty())
                        .then(|| PromptText::new(self.user_message))
                        .transpose()
                        .map_err(corrupt)?,
                    self.user_images
                        .into_iter()
                        .map(Image::decode)
                        .collect::<Result<_, _>>()?,
                    self.user_files
                        .into_iter()
                        .map(FileLink::decode)
                        .collect::<Result<_, _>>()?,
                    self.user_uploads
                        .into_iter()
                        .map(UploadedFile::decode)
                        .collect::<Result<_, _>>()?,
                )
                .map_err(corrupt)?
                .sent_by(sender)
                .asking(self.user_artifact.map(UserArtifact::decode).transpose()?)
                .pressing(self.user_press.map(UserPress::decode).transpose()?)
                .answering(self.user_answered.map(UserAnswered::decode).transpose()?)
                .passing_on(
                    self.user_person_words
                        .into_iter()
                        .map(SavedPersonWords::decode)
                        .collect::<Result<_, _>>()?,
                )
                .map_err(corrupt)?
                .with_app_model_context(
                    self.user_app_model_context
                        .into_iter()
                        .map(AppModelContext::decode)
                        .collect::<Result<_, _>>()?,
                )
                .map_err(corrupt)?
                .with_project_rules(
                    self.user_project_rules
                        .into_iter()
                        .map(SavedProjectRule::decode)
                        .collect::<Result<_, _>>()?,
                )
                .map_err(corrupt)?,
                estimated_input_tokens: self.estimated_input_tokens,
                reserved_output_tokens: self.reserved_output_tokens,
            },
            actor: self.actor.decode()?,
            initiation,
            host_facts: self
                .host_facts
                .map(|text| {
                    STANDARD
                        .decode(text)
                        .ok()
                        .and_then(HostTurnFacts::new)
                        .ok_or_else(|| corrupt("host turn facts"))
                })
                .transpose()?,
            notes: self
                .notes
                .into_iter()
                .map(|id| NoteId::new(id).map_err(corrupt))
                .collect::<Result<_, _>>()?,
            handoff: self.handoff.map(HandoffId::new).transpose()?,
            acknowledgement: self.acknowledgement.try_into()?,
            events: Vec::new(),
            scheduling: Vec::new(),
            provider_report: self
                .provider_report
                .map(ExecutionReport::try_from)
                .transpose()?,
            local_cancellation: self
                .local_cancellation
                .map(InvocationCancellation::decode)
                .transpose()?,
            local_outcome: self.local_outcome.map(Into::into),
            stop_asked: self
                .stop_asked
                .map(InvocationCancellation::decode)
                .transpose()?,
            result: self.result.map(decode_result).transpose()?,
        })
    }
}
/// The provider context a stored cancellation is read against. A cancellation
/// names the context in force when it was recorded.
pub(super) enum CancellationContext<'a> {
    /// A semantic fact, read with the context in force at that fact: the
    /// cancellation must name it.
    AtFact(&'a ExecutionSessionId),
    /// A checkpoint, which keeps only the final context. A cancellation from
    /// an earlier context is accepted: each was checked against its own
    /// context when its fact was recorded, and a checkpoint is written only
    /// from that validated state.
    Checkpoint,
}

impl Event {
    pub(super) fn decode(
        self,
        provider_context: CancellationContext<'_>,
        execution_id: &ExecutionId,
    ) -> Result<ExecutionEvent, StorageError> {
        if self.execution_id != execution_id.as_str() {
            return Err(corrupt("event belongs to a different invocation"));
        }
        let update = match self.update {
            Update::Finished(outcome) => ExecutionUpdate::Finished(outcome.into()),
            Update::Text(text) => ExecutionUpdate::Message(MessageChunk::text(text)),
            Update::Thought(text) => ExecutionUpdate::Message(MessageChunk::thought(text)),
            Update::Tool(tool) => ExecutionUpdate::Tool(tool.decode()?),
            Update::SubagentTool { parent_id, tool } => {
                validate_observation_id(&parent_id).map_err(corrupt)?;
                let parent_id = ToolCallId::new(parent_id).map_err(corrupt)?;
                let update = tool.decode()?;
                if parent_id == *update.id() {
                    return Err(corrupt("subagent tool cannot be its own parent"));
                }
                ExecutionUpdate::SubagentTool { parent_id, update }
            }
            Update::PermissionCancelled(cancellation) => {
                let cancellation = cancellation.decode()?;
                let named = match provider_context {
                    CancellationContext::AtFact(context) => cancellation.session_id() == context,
                    CancellationContext::Checkpoint => true,
                };
                if !named || cancellation.request().execution_id() != execution_id {
                    return Err(corrupt(
                        "cancellation belongs to a different session or invocation",
                    ));
                }
                ExecutionUpdate::PermissionCancelled(cancellation)
            }
            Update::ReviewDeclined {
                id,
                tool,
                reason,
                outcome,
                delivery,
                rule,
            } => {
                let outcome = match outcome {
                    DeclineOutcome::Continue => RefusalOutcome::Continue,
                    DeclineOutcome::EndTurn => RefusalOutcome::EndTurn,
                    DeclineOutcome::CloseSession => RefusalOutcome::CloseSession,
                };
                let rule = rule
                    .map(|rule| {
                        ApprovalRuleReference::new(
                            rule.rule_id,
                            rule.revision,
                            rule.granted_by.decode()?,
                        )
                        .map_err(corrupt)
                    })
                    .transpose()?;
                ExecutionUpdate::ReviewDeclined(
                    DeclinedReview::restore(
                        ReviewDeclineId::new(id).map_err(corrupt)?,
                        ReviewDecline::restore(
                            tool,
                            match reason {
                                DeclineReason::ToolNotReviewable => {
                                    ReviewDeclineReason::ToolNotReviewable
                                }
                                DeclineReason::UnreadableRequest => {
                                    ReviewDeclineReason::UnreadableRequest
                                }
                                DeclineReason::UnusableOptions => {
                                    ReviewDeclineReason::UnusableOptions
                                }
                            },
                            outcome,
                        )
                        .map_err(corrupt)?,
                        match delivery {
                            DeclineDelivery::Selected => ReviewDeclineStage::Selected,
                            DeclineDelivery::WriteConfirmed => ReviewDeclineStage::WriteConfirmed,
                            DeclineDelivery::WriteUnconfirmed => {
                                ReviewDeclineStage::WriteUnconfirmed
                            }
                            DeclineDelivery::WriteNotAttempted => {
                                ReviewDeclineStage::WriteNotAttempted
                            }
                        },
                        rule,
                    )
                    .map_err(corrupt)?,
                )
            }
            Update::PermissionRequested {
                id,
                tool,
                input,
                options,
                deadline,
            } => {
                validate_observation_id(&id).map_err(corrupt)?;
                let (tool_id, observation) = tool.decode_observation()?;
                ExecutionUpdate::PermissionRequested {
                    id: PermissionId::new(id).map_err(corrupt)?,
                    tool_id,
                    observation,
                    input: input.into(),
                    options: permissions::decode_choices(options)?,
                    deadline: deadline.and_then(restore_deadline),
                }
            }
            Update::PermissionAnswered {
                id,
                tool_id,
                effect,
                basis,
            } => {
                validate_observation_id(&id).map_err(corrupt)?;
                validate_observation_id(&tool_id).map_err(corrupt)?;
                ExecutionUpdate::PermissionAnswered {
                    id: PermissionId::new(id).map_err(corrupt)?,
                    tool_id: ToolCallId::new(tool_id).map_err(corrupt)?,
                    effect: effect.into(),
                    basis: basis.decode()?,
                }
            }
            Update::DeadlineAnswered { id, effect, reason } => {
                validate_observation_id(&id).map_err(corrupt)?;
                let reason =
                    nessa_agent_domain::agent_execution::permissions::value_objects::checked_deadline_reason(
                        reason,
                    )
                    .map_err(corrupt)?;
                ExecutionUpdate::DeadlineAnswered {
                    id: PermissionId::new(id).map_err(corrupt)?,
                    effect: effect.into(),
                    reason,
                }
            }
            Update::Plan {
                completed,
                in_progress,
                total,
            } => {
                ExecutionUpdate::Plan(PlanProgress::new(completed, in_progress, total).ok_or_else(
                    || StorageError::Corrupt("saved plan counts do not add up".into()),
                )?)
            }
            Update::QuestionAnswered { id, choices } => {
                validate_observation_id(&id).map_err(corrupt)?;
                ExecutionUpdate::QuestionAnswered {
                    id: QuestionId::new(id).map_err(corrupt)?,
                    choices: choices
                        .map(|choices| {
                            choices
                                .into_iter()
                                .map(|picked| {
                                    QuestionChoice::new(picked.key, picked.values, picked.own_words)
                                        .map_err(corrupt)
                                })
                                .collect::<Result<Vec<_>, _>>()
                        })
                        .transpose()?,
                }
            }
            Update::QuestionClosed { id } => {
                validate_observation_id(&id).map_err(corrupt)?;
                ExecutionUpdate::QuestionClosed {
                    id: QuestionId::new(id).map_err(corrupt)?,
                }
            }
            Update::QuestionAsked {
                id,
                message,
                questions,
            } => {
                validate_observation_id(&id).map_err(corrupt)?;
                let questions = questions
                    .into_iter()
                    .map(|asked| {
                        let options = asked
                            .options
                            .into_iter()
                            .map(|option| {
                                AnswerOption::new(option.value, option.label, option.description)
                                    .map_err(corrupt)
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        Question::new(
                            asked.key,
                            asked.prompt,
                            asked.header,
                            if asked.many {
                                AnswerShape::Many
                            } else {
                                AnswerShape::One
                            },
                            options,
                            asked.free_text_key,
                            asked.required,
                        )
                        .map_err(corrupt)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                ExecutionUpdate::QuestionAsked {
                    id: QuestionId::new(id).map_err(corrupt)?,
                    question: AgentQuestion::new(message, questions).map_err(corrupt)?,
                }
            }
        };
        let update = match (update, self.message_id) {
            (ExecutionUpdate::Message(chunk), Some(id)) => {
                let id = MessageId::new(id).map_err(corrupt)?;
                ExecutionUpdate::Message(chunk.with_message_id(id))
            }
            (update, None) => update,
            (_, Some(_)) => return Err(corrupt("message identity on a non-message observation")),
        };
        let event = ExecutionEvent::new(execution_id.clone(), update);
        let event = match self.native_hooks {
            Some(allowed) => event.with_native_hooks(allowed),
            None => event,
        };
        if self.session_arrival && self.at_ms.is_none() {
            return Err(corrupt("an arrival stamp needs the queue time"));
        }
        Ok(match self.at_ms {
            Some(at_ms) if self.session_arrival => event.stamped_at_arrival(at_ms),
            Some(at_ms) => event.with_observed_at_ms(at_ms),
            None => event,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(super) enum Submission {
    Queued,
    BoundarySteering,
    Steering,
}
impl From<SubmissionMode> for Submission {
    fn from(value: SubmissionMode) -> Self {
        match value {
            SubmissionMode::Queued => Self::Queued,
            SubmissionMode::BoundarySteering => Self::BoundarySteering,
            SubmissionMode::Steering => Self::Steering,
        }
    }
}
impl From<Submission> for SubmissionMode {
    fn from(value: Submission) -> Self {
        match value {
            Submission::Queued => Self::Queued,
            Submission::BoundarySteering => Self::BoundarySteering,
            Submission::Steering => Self::Steering,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/session_records/snapshot/borrowed_events.rs"]
mod borrowed_event_tests;

#[cfg(test)]
#[path = "../../tests/session_records/snapshot/asked_artifacts.rs"]
mod asked_artifact_tests;

#[cfg(test)]
#[path = "../../tests/session_records/snapshot/person_words.rs"]
mod person_words_tests;
