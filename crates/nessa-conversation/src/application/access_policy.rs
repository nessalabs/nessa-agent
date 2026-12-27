//! The one question conversation access answers: may this principal take
//! this action on this conversation, or on this owner's catalogue, now?
//! (ADR 803 step 3, gate 18.)
//!
//! ```text
//! service / passive read / store transaction / attachments
//!   ──▶ AccessAsk{subject, action, resource, held, request, target}
//!   ──▶ ConversationAccessPolicyEvaluator::evaluate
//!       ──▶ Allow{policies} | Deny(Forbidden{policies} | NotPermitted | Unavailable)
//! OwnerAccess::admit(conversation, caller)
//!   ──▶ conversation.act ── Allow ──▶ Ok
//!                        └─ Deny ──▶ conversation.locate ── Allow ──▶ Deleted
//!                                                        └─ Deny ──▶ NotFound
//!   ──▶ Unavailable on either ──▶ Unavailable
//! PairedAccess::admit(action, conversation, held, request)
//!   ──▶ action ── Allow ──▶ Ok
//!              └─ Deny ──▶ conversation.read ── Allow ──▶ Forbidden
//!                       └─ Deny ──▶ catalogue.entry ── Deny ──▶ NotFound
//!                                                    └─ Allow ──▶ locate (Person)
//!                                                           ── Allow ──▶ Deleted
//!                                                           └─ Deny ──▶ NotFound
//!   ──▶ Unavailable on any ──▶ Unavailable
//! PairedAccess::admit_catalogue(action) on the binding owner's catalogue
//!   ──▶ Allow ──▶ Ok | Deny ──▶ Forbidden | Unavailable
//! ```
//!
//! Arrows are calls. The facts are what is true: who asks (an owner's own
//! surface, an authenticated review recipient, a paired reader with the owner
//! its binding names, or a grant
//! holder), the conversation's organization, owner and whether it was
//! deleted, the role a grant holds, what a request carries, and what a share
//! target holds. The answer is the policy's: no role ordering, ownership
//! comparison or method set is decided here. Composition injects the Cedar
//! adapter (`infrastructure::access_policy::cedar`); an evaluator fails
//! closed, answering `Deny(Unavailable)` on any error of its own.
//!
//! The port is synchronous so the store can ask it inside the transaction
//! that writes a share grant, where a delete cannot land between the
//! question and the write.
use super::{ConversationCaller, HeldGrant, ReceiverBinding};
use crate::domain::{Capabilities, ChannelId, Conversation, ConversationRefusal, Setting};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_auth::domain::{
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

/// Who is asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessSubject<'a> {
    /// A source turn asking to act as its owner through gateway tools.
    AgentTurn {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        owner_initiated: bool,
        conversation: &'a str,
        is_helper: bool,
    },
    /// A person on one of their own surfaces, by the organization, principal,
    /// and app namespace their session is in.
    Person {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        app_namespace: &'a AppNamespace,
    },
    /// An unpaired authenticated review recipient, with its current role.
    /// Cedar decides whether that membership may reveal the conversation.
    ReviewRecipient {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        membership: MembershipRole,
        app_namespace: &'a AppNamespace,
    },
    /// A paired party reading through its receiver binding: a device signs
    /// in as `binding_owner`, a peer gateway as itself.
    PairedReader {
        /// The organization the binding and session are in.
        organization: &'a OrganizationId,
        /// The principal the session signed in as.
        signed_in_as: &'a PrincipalId,
        /// The grantor whose conversations the binding reads.
        binding_owner: &'a PrincipalId,
        /// The receiver the binding names.
        receiver: &'a str,
    },
    /// The holder of a share grant, by its receiver, with no session: a note
    /// it left being delivered later.
    GrantHolder { receiver: &'a str },
    /// Outbound-only registered principal. Registration ownership is an
    /// authoritative fact; there is no receiver and no owner fallback.
    WebhookReader {
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        registration_owner: &'a PrincipalId,
    },
}

/// What the subject asks to do. Each is one Cedar action of the same name
/// ([`Self::name`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessAction {
    /// Delegate the source owner's authority to its running agent turn.
    AgentTools,
    /// Let a running agent turn read where the owner's saved turns came from
    /// (`read_turn`). Reading only: a turn another agent started may ask it.
    ReadTurns,
    /// Close a thread, from another thread's turn: `close_thread` with a
    /// `threadId`.
    CloseCreated,
    /// Let a running agent turn ask the owner a question (`ask_owner`). It
    /// only asks and changes nothing: a turn another agent started may too.
    AskOwner,
    /// Let a running agent turn ask the owner to raise the conversation's
    /// access (`request_access`), the red card. Only a turn the owner
    /// started: an agent nobody asked to work never puts Nessa's own words
    /// "Allow full access" in front of the owner.
    RequestAccess,
    StartThread,
    PublishFile,
    /// Find the conversation, deleted or not: whether it is the subject's
    /// to be told about at all.
    Locate,
    /// Act on the conversation: every owner command on a live conversation.
    Act,
    /// Finish deleting a conversation whose tombstone is already committed.
    Erase,
    /// List the owner's conversations, on the catalogue.
    List,
    /// Read the conversation.
    Read,
    /// See the conversation as an entry of the owner's catalogue, a
    /// tombstone included.
    CatalogueEntry,
    /// Leave a note in the conversation.
    Comment,
    /// Start, steer and stop turns in the conversation.
    Drive,
    /// Any other owner command, asked by a paired reader on the catalogue
    /// its binding reads: one no grant role names, whatever conversation it
    /// would act on.
    Write,
    /// Grant a paired party a share of the conversation.
    Share,
    /// Revoke a share of the conversation.
    Unshare,
    /// List the shares of the conversation.
    Shares,
    /// Read the bytes of a file the conversation holds.
    ArtifactRead,
    /// Delete a file the conversation's agent published.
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
    /// Deliver a note a grant holder left.
    NoteDeliver,
    /// Receive a waiting-review notice for the conversation.
    ReviewNotice,
    /// Read what the owner's desktop windows show, on their workspace.
    WorkspaceRead,
    /// Change what the owner's desktop windows show, on their workspace.
    WorkspaceControl,
    /// Make a channel, on the owner's catalogue.
    ChannelCreate,
    /// List the owner's channels, on their catalogue.
    ChannelList,
    /// Create a conversation in a channel.
    ChannelUse,
    ChannelRead,
    /// Read or edit a channel's runtime settings.
    ChannelSettings,
    /// Change one Nessa setting, as far as its level lets the subject: the
    /// owner any, a turn the owner started only one an agent may change.
    SettingChange,
    /// Open and drive a terminal on the owner's machine, on their catalogue.
    /// A person only: no agent turn opens or types into one.
    TerminalUse,
    /// Read what changed in the repository that holds the conversation's
    /// folder, a file's two sides, and its guide: the owner, or a turn of
    /// the owner's agent (`read_changes`).
    ChangesRead,
    /// Write the guide for that change: the owner, or a turn of the owner's
    /// agent (`set_change_guide`).
    ChangesGuideWrite,
    /// Record the agent's plan for its own conversation (`update_plan`):
    /// any turn of the owner's agent. A person never writes it.
    PlanWrite,
    Post,
    AppRecordsRead,
    AppRecordsChange,
    AppMachinesRead,
    AppMachinesUse,
    WorkflowsRead,
    WorkflowsChange,
    WorkflowsStartDue,
    CompanionShow,
    CompanionSet,
    CompanionRemove,
    /// Move a conversation or channel to another owner: asked on the work
    /// itself and on the catalogue of the owner it goes to.
    OwnerTransfer,
    /// See and answer a question an agent asked, asked on the conversation
    /// with the person it was asked of.
    Settle,
    Explain,
    DecisionRead,
    DecisionFollowUp,
    /// Share a conversation or channel with a person or a team.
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
    /// Choose the agent or model a conversation runs (`setModel`,
    /// `switchAgent`): a team chat runs its profile's.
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
    /// Every action, in declaration order.
    pub const ALL: [Self; 82] = [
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
        Self::Post,
        Self::AppRecordsRead,
        Self::AppRecordsChange,
        Self::AppMachinesRead,
        Self::AppMachinesUse,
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

    /// The action's name, as the policy spells it.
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
            Self::Post => "conversation.post",
            Self::AppRecordsRead => "app.records.read",
            Self::AppRecordsChange => "app.records.change",
            Self::AppMachinesRead => "app.machines.read",
            Self::AppMachinesUse => "app.machines.use",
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

/// What the subject asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessResource<'a> {
    /// One conversation.
    Conversation {
        id: Option<&'a ConversationId>,
        owner: &'a Owner,
        app_namespace: &'a AppNamespace,
        /// Whether somebody deleted it.
        deleted: bool,
        /// The thread whose agent created it with `create_thread`, as the
        /// SDK's record of the spawn says; `None` when no agent did, or the
        /// ask is not about who created it.
        created_by: Option<&'a str>,
        project_lead: Option<&'a str>,
        /// The person a question on it was asked of; `None` when the ask is
        /// not about a question.
        asked_of: Option<&'a str>,
        /// The agent it runs, whose credential a share's use is asked with.
        agent: Option<AgentId>,
        made_for: Option<&'a PrincipalId>,
        full_access: bool,
        decision_helper: bool,
    },
    /// One owner's catalogue: the list of their conversations.
    Catalogue {
        owner: &'a Owner,
        app_namespace: &'a AppNamespace,
    },
    /// One owner's workspace: what their desktop windows show.
    Workspace {
        organization: &'a OrganizationId,
        owner: &'a PrincipalId,
    },
    /// One of an owner's channels.
    Channel {
        id: Option<&'a ChannelId>,
        owner: &'a Owner,
        made_for: Option<&'a PrincipalId>,
    },
    /// One of an owner's Nessa settings, with the level that decides what an
    /// agent may do with it.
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
    /// `conversation` as the facts a policy decides on.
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

    /// `conversation` as [`Self::of`], with the thread that created it.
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

    /// `conversation` as [`Self::of`], with the person a question on it was
    /// asked of.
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

/// What a request carries, as far as a policy may care.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequestShape<'a> {
    /// It names images from the owner's attachment store.
    pub attachments: bool,
    /// It links files by a path on the owner's machine.
    pub files: bool,
    /// For a receipt lookup, the operation whose receipt it asks for.
    pub receipt_operation: Option<&'a str>,
    /// For a share grant, the person or team it would name.
    pub grantee: Option<&'a OwnerRef>,
    pub actor_role: Option<MembershipRole>,
    pub profile: Option<ProfileFact<'a>>,
    pub connector: Option<ConnectorFact<'a>>,
    /// For a turn's use of a connector, who owns the chat the turn runs in.
    pub chat_owner: Option<&'a OwnerRef>,
    /// The gateway binds team chats to team profiles.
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

/// The party a share would grant to, as the receiver authority and the
/// credential registry answer for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShareTarget<'a> {
    /// The organization its receiver binding is in.
    pub organization: &'a OrganizationId,
    /// The owner its receiver binding names.
    pub binding_owner: &'a PrincipalId,
    /// What its credential holds.
    pub grants: &'a [Grant],
    /// This gateway, the resource its reads are asked on.
    pub gateway: &'a Resource,
}

/// One question for the access policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessAsk<'a> {
    pub subject: AccessSubject<'a>,
    pub action: AccessAction,
    pub resource: AccessResource<'a>,
    /// The capabilities of the share grant the subject holds on the resource,
    /// read now; `None` when it holds none.
    pub held: Option<Capabilities>,
    pub request: RequestShape<'a>,
    /// For a share, the party it grants to.
    pub target: Option<ShareTarget<'a>>,
}

impl<'a> AccessAsk<'a> {
    /// A person's `action` on `conversation` in the default `nessa` namespace,
    /// with no grant, request or target to speak of.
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

    /// A person's `action` on `conversation` in an explicit `app_namespace`.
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

/// The policy's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    /// Admitted, by these policies.
    Allow { policies: Vec<String> },
    /// Refused, and why.
    Deny(AccessDenial),
}

/// Why access was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDenial {
    /// These policies forbid it.
    Forbidden { policies: Vec<String> },
    /// No policy allowed it.
    NotPermitted,
    /// The evaluator could not decide; it has logged why.
    Unavailable,
}

/// Whether a principal may access a conversation, decided by the access
/// policy.
pub trait ConversationAccessPolicyEvaluator: Send + Sync {
    /// The decision for `ask`. Never an error: an evaluator that cannot
    /// decide logs why and answers [`AccessDenial::Unavailable`].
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

/// Allowed, refused, or undecided, with a refusal's policies logged.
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

/// Whether `subject` may change one of `owner`'s settings, as its level
/// lets it (`setting.change`): the policy's decision whole, so an allow
/// names the rule that allowed it and a refusal says why, for the caller's
/// audit record.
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

/// Whether a person may take an owner's action on a conversation, as the
/// refusal a caller is told: only someone the policy lets locate it learns
/// that it was deleted; to anybody else it is not found.
#[derive(Clone, Copy)]
pub struct OwnerAccess<'a> {
    policy: &'a dyn ConversationAccessPolicyEvaluator,
}

impl<'a> OwnerAccess<'a> {
    pub fn new(policy: &'a dyn ConversationAccessPolicyEvaluator) -> Self {
        Self { policy }
    }

    /// Whether `caller` may act on `conversation` (`conversation.act`), or,
    /// for a command a share admitted (`caller.person`), whether a share
    /// still lets its person reach it (`conversation.comment`).
    ///
    /// # Errors
    /// As [`Self::admit_to`].
    pub fn admit(
        &self,
        conversation: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationRefusal> {
        match &caller.person {
            // A command a share admitted opens the chat in its owner's name,
            // but the share is what lets it in: whoever that name is may have
            // left the team that owns the chat. Opening needs the least any
            // shared command needs, comment; each effect asks again for its
            // own use under the share guard.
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

    /// Whether `caller` may read `conversation` (`conversation.read`): its
    /// owner, or a person it is shared with.
    ///
    /// # Errors
    /// As [`Self::admit_to`].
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

    /// Whether `principal` in `organization` may take `action` on
    /// `conversation`. Locating is asked only on a refusal, to say which.
    ///
    /// # Errors
    /// `Deleted` when the policy refuses `action` and lets the principal
    /// locate the conversation, `NotFound` when it refuses both, and
    /// `Unavailable` when it could not decide either.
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

    /// [`Self::admit_to`] for a request whose shape the policy reads.
    ///
    /// # Errors
    /// As [`Self::admit_to`].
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

    /// # Errors
    /// `Unavailable` when the policy could not decide.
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

    /// Which of `conversations` `caller` may act on, in order, each as
    /// [`Self::admits`] answers it. Within one call the ask varies by row
    /// only in the conversation's organization, owner, app namespace and
    /// deletion, so each distinct four is asked once: a list of one owner's rows costs a
    /// couple of evaluations however long it is.
    ///
    /// # Errors
    /// `Unavailable` when the policy could not decide any one of them.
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

    /// Whether `principal` in `organization` may be told about
    /// `conversation` at all, deleted or not (`conversation.locate`).
    ///
    /// # Errors
    /// `Unavailable` when the policy could not decide.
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

/// A paired party reading through its receiver binding, as the session and
/// the binding say who it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairedParty<'a> {
    /// The organization the binding and session are in.
    pub organization: &'a OrganizationId,
    /// The principal the session signed in as.
    pub signed_in_as: &'a PrincipalId,
    /// The grantor whose conversations the binding reads.
    pub binding_owner: &'a PrincipalId,
    /// The receiver the binding names.
    pub receiver: &'a str,
}

/// Why the policy refused a paired party, as the party is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairedRefusal {
    /// The conversation is not one it may see: to it, it does not exist
    /// (row G1).
    NotFound,
    /// It may see that the conversation was deleted, and is told so.
    Deleted,
    /// It may see the conversation but not do this.
    Forbidden,
    /// The policy could not decide.
    Unavailable,
}

/// Whether a paired party may take an action on a conversation, as the
/// refusal it is told. Every answer is the policy's; which refusal is told
/// is asked of it too: a party that may read the conversation is forbidden
/// what it asked, one the catalogue shows only its tombstone is told it was
/// deleted when the person it signed in as may locate it, as that person
/// would be, and anybody else is told it does not exist.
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

    /// Whether the party, holding `held` on `conversation`, may take
    /// `action` on it with a request carrying `request`.
    ///
    /// # Errors
    /// The refusal it is told, as [`PairedAccess`] says.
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

    /// Whether the policy lets the party, holding `held` on `conversation`,
    /// take `action` on it, without asking which refusal it would be told.
    ///
    /// # Errors
    /// `Unavailable` when the policy could not decide.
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

    /// Admit candidates in order through [`Self::allows`], sharing a decision
    /// only when the resource facts and held capabilities are identical.
    /// The action and paired party are fixed for this call.
    ///
    /// # Errors
    /// `Unavailable` when any candidate's policy decision is unavailable.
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

    /// Whether the party may take `action` on the owner's catalogue its
    /// binding reads: `conversation.list`, or `conversation.write` for a
    /// command no grant role names.
    ///
    /// # Errors
    /// `Forbidden` when the policy refuses, `Unavailable` when it could not
    /// decide.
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
