use super::{ConversationCaller, HeldGrant, ReceiverBinding};
use crate::domain::{Capabilities, ChannelId, Conversation, ConversationRefusal, Setting};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_auth_ports::domain::{
    AppNamespace, Grant, MembershipRole, OrganizationId, Owner, OwnerRef, PrincipalId, Resource,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::{
    AutoPick, DecisionActor, DecisionSettings, OwnerAsk, OwnerAskChoice, OwnerAskKind, SettleKind,
};
use nessa_types::agents::AgentId;
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessSubject<'a> {
    AgentTurn {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        owner_initiated: bool,
        conversation: &'a str,
        is_helper: bool,
    },
    Person {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        app_namespace: &'a AppNamespace,
    },
    ReviewRecipient {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        membership: MembershipRole,
        app_namespace: &'a AppNamespace,
    },
    PairedReader {
        organization: &'a OrganizationId,
        signed_in_as: &'a PrincipalId,
        binding_owner: &'a PrincipalId,
        receiver: &'a str,
    },
    GrantHolder {
        receiver: &'a str,
    },
    WebhookReader {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        registration_owner: &'a PrincipalId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessAction {
    AgentTools,
    ReadTurns,
    CloseCreated,
    AskOwner,
    RequestAccess,
    StartThread,
    PublishFile,
    Locate,
    Act,
    Erase,
    List,
    Read,
    CatalogueEntry,
    Comment,
    Drive,
    Write,
    Share,
    Unshare,
    Shares,
    ArtifactRead,
    ArtifactDelete,
    ArtifactLink,
    ArtifactUnlink,
    ArtifactRevise,
    ArtifactEdit,
    ArtifactArrange,
    LibraryRead,
    LibraryEdit,
    AttachmentKeep,
    ArtifactComment,
    NoteDeliver,
    ReviewNotice,
    WorkspaceRead,
    WorkspaceControl,
    ChannelCreate,
    ChannelList,
    ChannelUse,
    ChannelRead,
    ChannelSettings,
    SettingChange,
    TerminalUse,
    ChangesRead,
    ChangesGuideWrite,
    PlanWrite,
    ViewShow,
    Post,
    AppRecordsRead,
    AppRecordsChange,
    AppMachinesRead,
    AppMachinesUse,
    WorkflowsRead,
    WorkflowsChange,
    BookmarksRead,
    BookmarksChange,
    WorkflowsStartDue,
    CompanionShow,
    CompanionSet,
    CompanionRemove,
    OwnerTransfer,
    Settle,
    Explain,
    DecisionRead,
    DecisionFollowUp,
    ShareGrant,
    ShareManage,
    ShareList,
    ProfileRead,
    ProfileManage,
    ConnectorAttach,
    ConnectorRead,
    ConnectorManage,
    SetProfile,
    Steer,
    ConnectorUse,
    SandboxReset,
    ChooseRuntime,
    ShareDrive,
    RuleChange,
    ProjectRulesRead,
    DecisionScreen,
    HelperContextRead,
    HelperNotesWrite,
    ReadProject,
    MessageProject,
    Move,
}

impl AccessAction {
    pub const ALL: [Self; 85] = [
        Self::AgentTools,
        Self::ReadTurns,
        Self::CloseCreated,
        Self::StartThread,
        Self::AskOwner,
        Self::RequestAccess,
        Self::PublishFile,
        Self::Locate,
        Self::Act,
        Self::Erase,
        Self::List,
        Self::Read,
        Self::CatalogueEntry,
        Self::Comment,
        Self::Drive,
        Self::Write,
        Self::Share,
        Self::Unshare,
        Self::Shares,
        Self::ArtifactRead,
        Self::ArtifactDelete,
        Self::ArtifactLink,
        Self::ArtifactUnlink,
        Self::ArtifactRevise,
        Self::ArtifactEdit,
        Self::ArtifactArrange,
        Self::LibraryRead,
        Self::LibraryEdit,
        Self::AttachmentKeep,
        Self::ArtifactComment,
        Self::NoteDeliver,
        Self::ReviewNotice,
        Self::WorkspaceRead,
        Self::WorkspaceControl,
        Self::ChannelCreate,
        Self::ChannelList,
        Self::ChannelUse,
        Self::ChannelRead,
        Self::ChannelSettings,
        Self::SettingChange,
        Self::TerminalUse,
        Self::ChangesRead,
        Self::ChangesGuideWrite,
        Self::PlanWrite,
        Self::ViewShow,
        Self::Post,
        Self::AppRecordsRead,
        Self::AppRecordsChange,
        Self::AppMachinesRead,
        Self::AppMachinesUse,
        Self::BookmarksRead,
        Self::BookmarksChange,
        Self::WorkflowsRead,
        Self::WorkflowsChange,
        Self::WorkflowsStartDue,
        Self::CompanionShow,
        Self::CompanionSet,
        Self::CompanionRemove,
        Self::OwnerTransfer,
        Self::Settle,
        Self::Explain,
        Self::DecisionRead,
        Self::DecisionFollowUp,
        Self::ShareGrant,
        Self::ShareManage,
        Self::ShareList,
        Self::ProfileRead,
        Self::ProfileManage,
        Self::ConnectorAttach,
        Self::ConnectorRead,
        Self::ConnectorManage,
        Self::SetProfile,
        Self::Steer,
        Self::ConnectorUse,
        Self::SandboxReset,
        Self::ChooseRuntime,
        Self::ShareDrive,
        Self::RuleChange,
        Self::ProjectRulesRead,
        Self::DecisionScreen,
        Self::HelperContextRead,
        Self::HelperNotesWrite,
        Self::ReadProject,
        Self::MessageProject,
        Self::Move,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::AgentTools => "conversation.agent_tools",
            Self::ReadTurns => "conversation.read_turns",
            Self::CloseCreated => "conversation.close_created",
            Self::StartThread => "conversation.start_thread",
            Self::AskOwner => "conversation.ask_owner",
            Self::RequestAccess => "conversation.request_access",
            Self::PublishFile => "conversation.publish_file",
            Self::Locate => "conversation.locate",
            Self::Act => "conversation.act",
            Self::Erase => "conversation.erase",
            Self::List => "conversation.list",
            Self::Read => "conversation.read",
            Self::CatalogueEntry => "catalogue.entry",
            Self::Comment => "conversation.comment",
            Self::Drive => "conversation.drive",
            Self::Write => "conversation.write",
            Self::Share => "conversation.share",
            Self::Unshare => "conversation.unshare",
            Self::Shares => "conversation.shares",
            Self::ArtifactRead => "artifact.read",
            Self::ArtifactDelete => "artifact.delete",
            Self::ArtifactLink => "artifact.link",
            Self::ArtifactUnlink => "artifact.unlink",
            Self::ArtifactRevise => "artifact.revise",
            Self::ArtifactEdit => "artifact.edit",
            Self::ArtifactArrange => "artifact.arrange",
            Self::LibraryRead => "library.read",
            Self::LibraryEdit => "library.edit",
            Self::AttachmentKeep => "attachment.keep",
            Self::ArtifactComment => "artifact.comment",
            Self::NoteDeliver => "note.deliver",
            Self::ReviewNotice => "review.notice",
            Self::WorkspaceRead => "workspace.read",
            Self::WorkspaceControl => "workspace.control",
            Self::ChannelCreate => "channel.create",
            Self::ChannelList => "channel.list",
            Self::ChannelUse => "channel.use",
            Self::ChannelRead => "channel.read",
            Self::ChannelSettings => "channel.settings",
            Self::SettingChange => "setting.change",
            Self::TerminalUse => "terminal.use",
            Self::ChangesRead => "changes.read",
            Self::ChangesGuideWrite => "changes.guide_write",
            Self::PlanWrite => "plan.write",
            Self::ViewShow => "view.show",
            Self::Post => "conversation.post",
            Self::AppRecordsRead => "app.records.read",
            Self::AppRecordsChange => "app.records.change",
            Self::AppMachinesRead => "app.machines.read",
            Self::AppMachinesUse => "app.machines.use",
            Self::BookmarksRead => "bookmarks.read",
            Self::BookmarksChange => "bookmarks.change",
            Self::WorkflowsRead => "workflows.read",
            Self::WorkflowsChange => "workflows.change",
            Self::WorkflowsStartDue => "workflows.start_due",
            Self::CompanionShow => "companion.show",
            Self::CompanionSet => "companion.set",
            Self::CompanionRemove => "companion.remove",
            Self::OwnerTransfer => "owner.transfer",
            Self::Settle => "decision.settle",
            Self::Explain => "decision.explain",
            Self::DecisionRead => "decision.read",
            Self::DecisionFollowUp => "decision.follow_up",
            Self::ShareGrant => "share.grant",
            Self::ShareManage => "share.manage",
            Self::ShareList => "share.list",
            Self::ProfileRead => "profile.read",
            Self::ProfileManage => "profile.manage",
            Self::ConnectorAttach => "connector.attach",
            Self::ConnectorRead => "connector.read",
            Self::ConnectorManage => "connector.manage",
            Self::SetProfile => "conversation.set_profile",
            Self::Steer => "conversation.steer",
            Self::ChooseRuntime => "conversation.choose_runtime",
            Self::ConnectorUse => "connector.use",
            Self::SandboxReset => "sandbox.reset",
            Self::ShareDrive => "conversation.share_drive",
            Self::RuleChange => "rule.change",
            Self::ProjectRulesRead => "project.rules",
            Self::DecisionScreen => "decision.screen",
            Self::HelperContextRead => "helper.context_read",
            Self::HelperNotesWrite => "helper.notes_write",
            Self::ReadProject => "conversation.read_project",
            Self::MessageProject => "conversation.message_project",
            Self::Move => "conversation.move",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessResource<'a> {
    Conversation {
        id: Option<&'a ConversationId>,
        owner: &'a Owner,
        app_namespace: &'a AppNamespace,
        deleted: bool,
        created_by: Option<&'a str>,
        project_lead: Option<&'a str>,
        asked_of: Option<&'a str>,
        agent: Option<AgentId>,
        made_for: Option<&'a PrincipalId>,
        full_access: bool,
        decision_helper: bool,
    },
    Catalogue {
        owner: &'a Owner,
        app_namespace: &'a AppNamespace,
    },
    Workspace {
        organization: &'a OrganizationId,
        owner: &'a PrincipalId,
    },
    Channel {
        id: Option<&'a ChannelId>,
        owner: &'a Owner,
        made_for: Option<&'a PrincipalId>,
    },
    Setting {
        organization: &'a OrganizationId,
        owner: &'a PrincipalId,
        setting: Setting,
    },
    Artifact {
        owner: &'a Owner,
        app_namespace: &'a AppNamespace,
    },
    Library {
        owner: &'a Owner,
        app_namespace: &'a AppNamespace,
    },
    Profile {
        organization: &'a OrganizationId,
        owner: &'a OwnerRef,
        owner_is_root: bool,
    },
    Connector {
        organization: &'a OrganizationId,
        id: &'a str,
        owner: &'a OwnerRef,
        owner_is_root: bool,
        kind: &'static str,
    },
}

impl<'a> AccessResource<'a> {
    pub fn of(conversation: &'a Conversation) -> Self {
        Self::Conversation {
            id: Some(conversation.id()),
            owner: conversation.owner(),
            app_namespace: conversation.app_namespace(),
            deleted: conversation.deletion().is_some(),
            agent: conversation.agent(),
            made_for: conversation.made_for(),
            full_access: conversation.approval_mode() == ConversationApprovalMode::Full,
            decision_helper: conversation.is_decision_helper(),
            created_by: None,
            project_lead: None,
            asked_of: None,
        }
    }

    pub fn unarrived(id: &'a ConversationId, owner: &'a Owner) -> Self {
        Self::Conversation {
            id: Some(id),
            owner,
            app_namespace: &AppNamespace::DEFAULT,
            deleted: false,
            agent: None,
            made_for: None,
            full_access: false,
            decision_helper: false,
            created_by: None,
            project_lead: None,
            asked_of: None,
        }
    }

    pub fn in_project_of(conversation: &'a Conversation, lead: Option<&'a str>) -> Self {
        match Self::of(conversation) {
            Self::Conversation {
                id,
                owner,
                app_namespace,
                deleted,
                created_by,
                project_lead: _,
                asked_of,
                agent,
                made_for,
                full_access,
                decision_helper,
            } => Self::Conversation {
                id,
                owner,
                app_namespace,
                deleted,
                created_by,
                project_lead: lead,
                asked_of,
                agent,
                made_for,
                full_access,
                decision_helper,
            },
            other => other,
        }
    }

    pub fn created(conversation: &'a Conversation, created_by: Option<&'a str>) -> Self {
        Self::Conversation {
            id: Some(conversation.id()),
            owner: conversation.owner(),
            app_namespace: conversation.app_namespace(),
            deleted: conversation.deletion().is_some(),
            agent: conversation.agent(),
            made_for: conversation.made_for(),
            full_access: conversation.approval_mode() == ConversationApprovalMode::Full,
            decision_helper: conversation.is_decision_helper(),
            created_by,
            project_lead: None,
            asked_of: None,
        }
    }

    pub fn asked(conversation: &'a Conversation, asked_of: Option<&'a str>) -> Self {
        Self::Conversation {
            id: Some(conversation.id()),
            owner: conversation.owner(),
            app_namespace: conversation.app_namespace(),
            deleted: conversation.deletion().is_some(),
            agent: conversation.agent(),
            made_for: conversation.made_for(),
            full_access: conversation.approval_mode() == ConversationApprovalMode::Full,
            decision_helper: conversation.is_decision_helper(),
            created_by: None,
            project_lead: None,
            asked_of,
        }
    }

    pub fn without_id(self) -> Self {
        match self {
            Self::Conversation {
                owner,
                app_namespace,
                deleted,
                created_by,
                project_lead,
                asked_of,
                agent,
                made_for,
                full_access,
                decision_helper,
                ..
            } => Self::Conversation {
                id: None,
                owner,
                app_namespace,
                deleted,
                created_by,
                project_lead,
                asked_of,
                agent,
                made_for,
                full_access,
                decision_helper,
            },
            Self::Channel {
                owner, made_for, ..
            } => Self::Channel {
                id: None,
                owner,
                made_for,
            },
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequestShape<'a> {
    pub attachments: bool,
    pub files: bool,
    pub receipt_operation: Option<&'a str>,
    pub grantee: Option<&'a OwnerRef>,
    pub actor_role: Option<MembershipRole>,
    pub profile: Option<ProfileFact<'a>>,
    pub connector: Option<ConnectorFact<'a>>,
    pub chat_owner: Option<&'a OwnerRef>,
    pub team_profiles: bool,
    pub thread_access: Option<ThreadAccess>,
    pub person_words: bool,
    pub settle: Option<SettleFact>,
    pub explain: Option<ExplainFact<'a>>,
    pub follow_up: Option<&'a Initiator>,
    pub rule_change: Option<RuleChangeFact>,
    pub app_holds: Option<&'a [PluginRight]>,
    pub app_needs: Option<PluginRight>,
    pub app_acts_for: Option<&'a PrincipalId>,
    pub companion_of: Option<CompanionOf<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompanionOf<'a> {
    Nessa,
    App(&'a ExtensionAppId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleChangeActor {
    Person,
    Helper,
    Agent,
}

impl RuleChangeActor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Helper => "helper",
            Self::Agent => "agent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleChangeOp {
    Propose,
    Confirm,
    Reject,
    Edit,
    Retire,
    Decline,
    AskQuestion,
}

impl RuleChangeOp {
    pub const ALL: [Self; 7] = [
        Self::Propose,
        Self::Confirm,
        Self::Reject,
        Self::Edit,
        Self::Retire,
        Self::Decline,
        Self::AskQuestion,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Propose => "propose",
            Self::Confirm => "confirm",
            Self::Reject => "reject",
            Self::Edit => "edit",
            Self::Retire => "retire",
            Self::Decline => "decline",
            Self::AskQuestion => "ask_question",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleChangeFact {
    pub actor: RuleChangeActor,
    pub operation: RuleChangeOp,
}

pub use nessa_conversation_core::decision_explain::EXPLAIN_WINDOW_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExplainFact<'a> {
    pub settled: bool,
    pub settler: Option<&'a str>,
    pub now_ms: u64,
    pub settled_at_ms: Option<u64>,
    pub window_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplainAdmission {
    Allowed,
    AskNotSettled,
    WindowExpired,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelperSettleFact {
    pub send_back_on: bool,
    pub answer_on: bool,
    pub choice_easy: bool,
    pub access: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettleFact {
    pub actor: DecisionActor,
    pub kind: SettleKind,
    pub ask_kind: OwnerAskKind,
    pub stale_rule_basis: bool,
    pub still_screening: bool,
    pub auto_pick: Option<AutoPickFact>,
    pub voice: Option<VoiceSettleFact>,
    pub helper: Option<HelperSettleFact>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceSettleFact {
    pub grant_live: bool,
    pub choice_easy: bool,
    pub own_words: bool,
    pub access: bool,
}

pub fn easy_choice(ask: &OwnerAsk, text: &str) -> bool {
    ask.named_choice(text)
        .and_then(|index| ask.choices.get(index))
        .is_some_and(OwnerAskChoice::may_be_sent_for_the_person)
}

impl VoiceSettleFact {
    pub fn of(ask: &OwnerAsk, text: &str, grant_live: bool) -> Self {
        Self {
            grant_live,
            choice_easy: easy_choice(ask, text),
            own_words: ask.named_choice(text).is_none(),
            access: ask.access.is_some(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoPickFact {
    pub agent_allowed: bool,
    pub recommended_easy: bool,
    pub access: bool,
    pub setting_on: bool,
    pub paused: bool,
    pub now_ms: u64,
    pub due_ms: Option<u64>,
}

impl AutoPickFact {
    pub fn of(ask: &OwnerAsk, settings: DecisionSettings, paused: bool, now_ms: u64) -> Self {
        Self {
            agent_allowed: ask.auto_pick == Some(AutoPick::Allowed),
            recommended_easy: ask.recommended_may_be_sent(),
            access: ask.access.is_some(),
            setting_on: settings.auto_pick,
            paused,
            now_ms,
            due_ms: ask.auto_pick_deadline(settings),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadAccess {
    pub asked: &'static str,
    pub current: &'static str,
    pub elsewhere: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileFact<'a> {
    pub owner: &'a OwnerRef,
    pub owner_is_root: bool,
    pub connectors: &'a [&'a str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectorFact<'a> {
    pub id: &'a str,
    pub owner: &'a OwnerRef,
    pub owner_is_root: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShareTarget<'a> {
    pub organization: &'a OrganizationId,
    pub binding_owner: &'a PrincipalId,
    pub grants: &'a [Grant],
    pub gateway: &'a Resource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessAsk<'a> {
    pub subject: AccessSubject<'a>,
    pub action: AccessAction,
    pub resource: AccessResource<'a>,
    pub held: Option<Capabilities>,
    pub request: RequestShape<'a>,
    pub target: Option<ShareTarget<'a>>,
}

impl<'a> AccessAsk<'a> {
    pub fn person(
        action: AccessAction,
        conversation: &'a Conversation,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
    ) -> Self {
        Self::person_in(
            action,
            conversation,
            organization,
            principal,
            &AppNamespace::DEFAULT,
        )
    }

    pub fn person_in(
        action: AccessAction,
        conversation: &'a Conversation,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        app_namespace: &'a AppNamespace,
    ) -> Self {
        Self {
            subject: AccessSubject::Person {
                organization,
                principal,
                app_namespace,
            },
            action,
            resource: AccessResource::of(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    Allow { policies: Vec<String> },
    Deny(AccessDenial),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDenial {
    Forbidden { policies: Vec<String> },
    NotPermitted,
    Unavailable,
}

pub trait ConversationAccessPolicyEvaluator: Send + Sync {
    fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision;

    fn built_from(&self) -> &str {
        ""
    }
}

pub const HOSTED_REFUSALS: [&str; 2] = ["hosted.no_person_owner", "hosted.no_person_conversation"];

pub fn hosted_refusal(policies: &[String]) -> bool {
    policies
        .iter()
        .any(|policy| HOSTED_REFUSALS.contains(&policy.as_str()))
}

#[derive(Clone, Copy, Debug)]
pub struct EgressAsk<'a> {
    pub organization: &'a OrganizationId,
    pub owner: &'a Owner,
    pub app_namespace: &'a AppNamespace,
    pub deleted: bool,
    pub host: &'a str,
    pub port: u16,
    pub origin: &'a str,
}

pub trait SandboxEgressPolicyEvaluator: Send + Sync {
    fn evaluate_egress(&self, ask: &EgressAsk<'_>) -> AccessDecision;
}

enum Answer {
    Allowed,
    Refused,
    Unavailable,
}

fn answer(policy: &dyn ConversationAccessPolicyEvaluator, ask: &AccessAsk<'_>) -> Answer {
    match policy.evaluate(ask) {
        AccessDecision::Allow { .. } => Answer::Allowed,
        AccessDecision::Deny(AccessDenial::Unavailable) => Answer::Unavailable,
        AccessDecision::Deny(denial) => {
            tracing::debug!(
                action = ask.action.name(),
                ?denial,
                "conversation access refused"
            );
            Answer::Refused
        }
    }
}

pub fn setting_change(
    policy: &dyn ConversationAccessPolicyEvaluator,
    subject: AccessSubject<'_>,
    organization: &OrganizationId,
    owner: &PrincipalId,
    setting: Setting,
) -> AccessDecision {
    policy.evaluate(&AccessAsk {
        subject,
        action: AccessAction::SettingChange,
        resource: AccessResource::Setting {
            organization,
            owner,
            setting,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct AskedOf {
    conversation: ConversationId,
}

impl AskedOf {
    pub fn conversation(&self) -> &ConversationId {
        &self.conversation
    }
}

#[derive(Clone, Copy)]
pub struct OwnerAccess<'a> {
    policy: &'a dyn ConversationAccessPolicyEvaluator,
}

impl<'a> OwnerAccess<'a> {
    pub fn new(policy: &'a dyn ConversationAccessPolicyEvaluator) -> Self {
        Self { policy }
    }

    pub fn admit(
        &self,
        conversation: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationRefusal> {
        match &caller.person {
            Some(person) => self.admit_to(
                AccessAction::Comment,
                conversation,
                &caller.organization_id,
                person,
            ),
            None => self.admit_to(
                AccessAction::Act,
                conversation,
                &caller.organization_id,
                &caller.principal_id,
            ),
        }
    }

    pub fn admit_reader(
        &self,
        conversation: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationRefusal> {
        self.admit_to(
            AccessAction::Read,
            conversation,
            &caller.organization_id,
            &caller.principal_id,
        )
    }

    pub fn admit_to(
        &self,
        action: AccessAction,
        conversation: &Conversation,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<(), ConversationRefusal> {
        self.admit_asking(
            action,
            conversation,
            organization,
            principal,
            RequestShape::default(),
        )
    }

    pub fn admit_asking(
        &self,
        action: AccessAction,
        conversation: &Conversation,
        organization: &OrganizationId,
        principal: &PrincipalId,
        request: RequestShape<'_>,
    ) -> Result<(), ConversationRefusal> {
        let ask = AccessAsk {
            request,
            ..AccessAsk::person(action, conversation, organization, principal)
        };
        match answer(self.policy, &ask) {
            Answer::Allowed => Ok(()),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
            Answer::Refused => Err(
                if conversation.deletion().is_some()
                    && self.locates(conversation, organization, principal)?
                {
                    ConversationRefusal::Deleted
                } else {
                    ConversationRefusal::NotFound
                },
            ),
        }
    }

    pub fn admits(
        &self,
        conversation: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationRefusal> {
        match answer(
            self.policy,
            &AccessAsk::person(
                AccessAction::Read,
                conversation,
                &caller.organization_id,
                &caller.principal_id,
            ),
        ) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }

    pub fn asked_of(
        &self,
        conversation: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
    ) -> Result<Option<AskedOf>, ConversationRefusal> {
        self.settle(conversation, asked_of, caller, None)
    }

    pub fn may_settle(
        &self,
        conversation: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
        fact: SettleFact,
    ) -> Result<Option<AskedOf>, ConversationRefusal> {
        self.settle(conversation, asked_of, caller, Some(fact))
    }

    pub fn may_read_decision(
        &self,
        conversation: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationRefusal> {
        let mut ask = AccessAsk::person(
            AccessAction::DecisionRead,
            conversation,
            &caller.organization_id,
            caller.answerer(),
        );
        ask.resource = AccessResource::asked(conversation, asked_of);
        match answer(self.policy, &ask) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }

    pub fn may_follow_up(
        &self,
        conversation: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
        initiator: &Initiator,
    ) -> Result<bool, ConversationRefusal> {
        let mut ask = AccessAsk::person(
            AccessAction::DecisionFollowUp,
            conversation,
            &caller.organization_id,
            caller.answerer(),
        );
        ask.resource = AccessResource::asked(conversation, asked_of);
        ask.request.follow_up = Some(initiator);
        match answer(self.policy, &ask) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }

    pub fn may_explain(
        &self,
        conversation: &Conversation,
        caller: &ConversationCaller,
        fact: ExplainFact<'_>,
    ) -> Result<bool, ConversationRefusal> {
        let mut ask = AccessAsk::person(
            AccessAction::Explain,
            conversation,
            &caller.organization_id,
            caller.answerer(),
        );
        ask.request.explain = Some(fact);
        match answer(self.policy, &ask) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }

    pub fn may_change_rule(
        &self,
        channel_owner: &Owner,
        channel_id: Option<&ChannelId>,
        made_for: Option<&PrincipalId>,
        subject: AccessSubject<'_>,
        fact: RuleChangeFact,
    ) -> Result<bool, ConversationRefusal> {
        let ask = AccessAsk {
            subject,
            action: AccessAction::RuleChange,
            resource: AccessResource::Channel {
                id: channel_id,
                owner: channel_owner,
                made_for,
            },
            held: None,
            request: RequestShape {
                rule_change: Some(fact),
                ..RequestShape::default()
            },
            target: None,
        };
        match answer(self.policy, &ask) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }

    pub fn admit_explain(
        &self,
        conversation: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
        fact: ExplainFact<'_>,
    ) -> Result<ExplainAdmission, ConversationRefusal> {
        if self.may_explain(conversation, caller, fact)? {
            return Ok(ExplainAdmission::Allowed);
        }
        if !fact.settled {
            return Ok(if self.may_read_decision(conversation, asked_of, caller)? {
                ExplainAdmission::AskNotSettled
            } else {
                ExplainAdmission::Refused
            });
        }
        let in_window = ExplainFact {
            settled_at_ms: Some(fact.now_ms),
            ..fact
        };
        if self.may_explain(conversation, caller, in_window)? {
            return Ok(ExplainAdmission::WindowExpired);
        }
        Ok(ExplainAdmission::Refused)
    }

    fn settle(
        &self,
        conversation: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
        fact: Option<SettleFact>,
    ) -> Result<Option<AskedOf>, ConversationRefusal> {
        let mut ask = AccessAsk::person(
            AccessAction::Settle,
            conversation,
            &caller.organization_id,
            caller.answerer(),
        );
        ask.resource = AccessResource::asked(conversation, asked_of);
        ask.request.settle = fact;
        match answer(self.policy, &ask) {
            Answer::Allowed => Ok(Some(AskedOf {
                conversation: conversation.id().clone(),
            })),
            Answer::Refused => Ok(None),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }

    pub fn admits_each<'c>(
        &self,
        conversations: impl IntoIterator<Item = &'c Conversation>,
        caller: &ConversationCaller,
    ) -> Result<Vec<bool>, ConversationRefusal> {
        let mut decided: HashMap<AccessResource<'c>, bool> = HashMap::new();
        conversations
            .into_iter()
            .map(|conversation| {
                let resource = AccessResource::of(conversation).without_id();
                if let Some(admitted) = decided.get(&resource) {
                    return Ok(*admitted);
                }
                let admitted = self.admits(conversation, caller)?;
                decided.insert(resource, admitted);
                Ok(admitted)
            })
            .collect()
    }

    pub fn locates(
        &self,
        conversation: &Conversation,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<bool, ConversationRefusal> {
        match answer(
            self.policy,
            &AccessAsk::person(AccessAction::Locate, conversation, organization, principal),
        ) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(ConversationRefusal::Unavailable),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairedParty<'a> {
    pub organization: &'a OrganizationId,
    pub signed_in_as: &'a PrincipalId,
    pub binding_owner: &'a PrincipalId,
    pub receiver: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairedRefusal {
    NotFound,
    Deleted,
    Forbidden,
    Unavailable,
}

#[derive(Clone, Copy)]
pub struct PairedAccess<'a> {
    policy: &'a dyn ConversationAccessPolicyEvaluator,
    party: PairedParty<'a>,
}

pub struct GrantedConversationRead {
    conversation: Conversation,
    binding: ReceiverBinding,
    grant: HeldGrant,
}

impl GrantedConversationRead {
    pub(super) fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    pub fn same_grant(&self, current: &Self) -> bool {
        self.conversation.id() == current.conversation.id()
            && self.conversation.owner() == current.conversation.owner()
            && self.binding == current.binding
            && self.grant == current.grant
    }
}

impl<'a> PairedAccess<'a> {
    pub fn new(policy: &'a dyn ConversationAccessPolicyEvaluator, party: PairedParty<'a>) -> Self {
        Self { policy, party }
    }

    fn ask<'b>(
        &'b self,
        action: AccessAction,
        resource: AccessResource<'b>,
        held: Option<Capabilities>,
        request: RequestShape<'b>,
    ) -> AccessAsk<'b> {
        AccessAsk {
            subject: AccessSubject::PairedReader {
                organization: self.party.organization,
                signed_in_as: self.party.signed_in_as,
                binding_owner: self.party.binding_owner,
                receiver: self.party.receiver,
            },
            action,
            resource,
            held,
            request,
            target: None,
        }
    }

    pub fn admit(
        &self,
        action: AccessAction,
        conversation: &Conversation,
        held: Option<Capabilities>,
        request: RequestShape<'_>,
    ) -> Result<(), PairedRefusal> {
        let resource = AccessResource::of(conversation);
        match answer(self.policy, &self.ask(action, resource, held, request)) {
            Answer::Allowed => return Ok(()),
            Answer::Unavailable => return Err(PairedRefusal::Unavailable),
            Answer::Refused => {}
        }
        if action != AccessAction::Read && self.allows(AccessAction::Read, conversation, held)? {
            return Err(PairedRefusal::Forbidden);
        }
        if !self.allows(AccessAction::CatalogueEntry, conversation, held)? {
            return Err(PairedRefusal::NotFound);
        }
        match OwnerAccess::new(self.policy).locates(
            conversation,
            self.party.organization,
            self.party.signed_in_as,
        ) {
            Ok(true) => Err(PairedRefusal::Deleted),
            Ok(false) => Err(PairedRefusal::NotFound),
            Err(_) => Err(PairedRefusal::Unavailable),
        }
    }

    pub fn admit_view(
        &self,
        conversation: Conversation,
        binding: &ReceiverBinding,
        grant: HeldGrant,
    ) -> Result<GrantedConversationRead, PairedRefusal> {
        self.admit(
            AccessAction::Read,
            &conversation,
            Some(grant.capabilities),
            RequestShape::default(),
        )?;
        Ok(GrantedConversationRead {
            conversation,
            binding: binding.clone(),
            grant,
        })
    }

    pub fn allows(
        &self,
        action: AccessAction,
        conversation: &Conversation,
        held: Option<Capabilities>,
    ) -> Result<bool, PairedRefusal> {
        match answer(
            self.policy,
            &self.ask(
                action,
                AccessResource::of(conversation),
                held,
                RequestShape::default(),
            ),
        ) {
            Answer::Allowed => Ok(true),
            Answer::Refused => Ok(false),
            Answer::Unavailable => Err(PairedRefusal::Unavailable),
        }
    }

    pub fn allows_each<'c>(
        &self,
        action: AccessAction,
        candidates: impl IntoIterator<Item = (&'c Conversation, Option<Capabilities>)>,
    ) -> Result<Vec<bool>, PairedRefusal> {
        let mut decided = HashMap::new();
        candidates
            .into_iter()
            .map(|(conversation, held)| {
                let key = (AccessResource::of(conversation).without_id(), held);
                if let Some(admitted) = decided.get(&key) {
                    return Ok(*admitted);
                }
                let admitted = self.allows(action, conversation, held)?;
                decided.insert(key, admitted);
                Ok(admitted)
            })
            .collect()
    }

    pub fn admit_catalogue(&self, action: AccessAction) -> Result<(), PairedRefusal> {
        let owner = Owner::person(
            self.party.organization.clone(),
            self.party.binding_owner.clone(),
        );
        let resource = AccessResource::Catalogue {
            owner: &owner,
            app_namespace: &AppNamespace::DEFAULT,
        };
        match answer(
            self.policy,
            &self.ask(action, resource, None, RequestShape::default()),
        ) {
            Answer::Allowed => Ok(()),
            Answer::Refused => Err(PairedRefusal::Forbidden),
            Answer::Unavailable => Err(PairedRefusal::Unavailable),
        }
    }
}
