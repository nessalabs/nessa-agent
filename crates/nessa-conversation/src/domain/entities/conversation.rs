use crate::domain::{ConversationDeletion, DeletionContradiction};
use nessa_auth::domain::{AppNamespace, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId, LATEST_TIME_MS};
use nessa_types::agents::AgentId;

/// Why a caller may not act on a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationRefusal {
    /// Not this caller's, or not there at all: the same answer on purpose.
    NotFound,
    /// This caller's, and somebody deleted it. Its identity is not reused.
    Deleted,
    /// The access policy could not decide; it has logged why. Refused, as
    /// storage that cannot be read is.
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Creation {
    owner: Owner,
    creator: PrincipalId,
    surface: String,
    action: String,
    requested_at_ms: u64,
}

impl Creation {
    pub fn new(
        owner: Owner,
        creator: PrincipalId,
        surface: String,
        action: String,
        requested_at_ms: u64,
    ) -> Result<Self, &'static str> {
        Conversation::check_creator_context(&surface, &action)?;
        if requested_at_ms > LATEST_TIME_MS {
            return Err("conversation creation time out of range");
        }
        Ok(Self {
            owner,
            creator,
            surface,
            action,
            requested_at_ms,
        })
    }
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    pub fn creator(&self) -> &PrincipalId {
        &self.creator
    }
    pub fn surface(&self) -> &str {
        &self.surface
    }
    pub fn action(&self) -> &str {
        &self.action
    }
    pub fn requested_at_ms(&self) -> u64 {
        self.requested_at_ms
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConversationRole {
    #[default]
    Standard,
    DecisionHelper,
}

impl ConversationRole {
    pub const MAX_BYTES: usize = "decision_helper".len();

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::DecisionHelper => "decision_helper",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "standard" => Some(Self::Standard),
            "decision_helper" => Some(Self::DecisionHelper),
            _ => None,
        }
    }
}

/// Durable ownership of one conversation, shared by the owner's authenticated surfaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    id: ConversationId,
    owner: Owner,
    creation: Creation,
    agent: Option<AgentId>,
    model: ConversationModelId,
    approval_mode: ConversationApprovalMode,
    app_namespace: AppNamespace,
    made_for: Option<PrincipalId>,
    role: ConversationRole,
    deletion: Option<ConversationDeletion>,
}
impl Conversation {
    /// Maximum UTF-8 bytes in each persisted creator surface/action field.
    pub const MAX_CREATOR_CONTEXT_BYTES: usize = 256;

    /// This conversation under `to`, its creation kept: what an owner
    /// transfer writes.
    #[must_use]
    pub fn transferred_to(self, to: Owner) -> Self {
        Self { owner: to, ..self }
    }

    /// Bind this conversation to an explicit owning app namespace.
    pub fn with_app_namespace(mut self, app_namespace: AppNamespace) -> Self {
        self.app_namespace = app_namespace;
        self
    }

    #[must_use]
    pub fn in_project_made_for(mut self, app: Option<PrincipalId>) -> Self {
        self.made_for = app;
        self
    }

    pub fn made_for(&self) -> Option<&PrincipalId> {
        self.made_for.as_ref()
    }

    #[must_use]
    pub fn with_role(mut self, role: ConversationRole) -> Self {
        self.role = role;
        self
    }

    pub fn role(&self) -> ConversationRole {
        self.role
    }

    pub fn is_decision_helper(&self) -> bool {
        self.role == ConversationRole::DecisionHelper
    }

    pub fn with_approval_mode(mut self, mode: ConversationApprovalMode) -> Self {
        self.approval_mode = mode;
        self
    }
    pub fn with_model_selection(
        mut self,
        model: ConversationModelId,
        approval_mode: ConversationApprovalMode,
    ) -> Self {
        self.model = model;
        self.approval_mode = approval_mode;
        self
    }
    /// The agent and model a settled switch leaves the conversation on.
    pub fn with_agent_selection(mut self, agent: AgentId, model: ConversationModelId) -> Self {
        self.agent = Some(agent);
        self.model = model;
        self
    }
    /// A new conversation, owned by the owner it is made under. Ownership
    /// and creator come from the authenticated caller, never from prompt
    /// data.
    pub fn new(
        id: ConversationId,
        creation: Creation,
        agent: AgentId,
        model: ConversationModelId,
        approval_mode: ConversationApprovalMode,
    ) -> Self {
        Self {
            id,
            owner: creation.owner().clone(),
            creation,
            agent: Some(agent),
            model,
            approval_mode,
            app_namespace: AppNamespace::DEFAULT,
            made_for: None,
            role: ConversationRole::Standard,
            deletion: None,
        }
    }
    pub fn restore(
        id: ConversationId,
        owner: Owner,
        creation: Creation,
        agent: Option<AgentId>,
        model: ConversationModelId,
        approval_mode: ConversationApprovalMode,
    ) -> Result<Self, &'static str> {
        if owner.organization() != creation.owner().organization() {
            return Err("conversation owner outside its creation organization");
        }
        Ok(Self {
            id,
            owner,
            creation,
            agent,
            model,
            approval_mode,
            app_namespace: AppNamespace::DEFAULT,
            made_for: None,
            role: ConversationRole::Standard,
            deletion: None,
        })
    }
    /// This conversation, deleted by `deletion`. Deletion is for good: no
    /// method of this type takes a deletion away.
    ///
    /// Already deleted, the first decision stands: `deletion` is recorded
    /// over it by [`ConversationDeletion::followed_by`], so a later delete by
    /// another request or surface never becomes the one that decided, and the
    /// same decision only carries it further. The one place that rule is
    /// applied; a repository only persists what this returns
    /// (`the_first_decision_stands_whatever_the_repository_does`).
    ///
    /// # Errors
    /// A tombstone that cannot be this conversation's is refused rather than
    /// attached: one naming anybody but a person owner, or outside its
    /// organization, as deleting it (any member may delete a group's work,
    /// as the policy decides), or dated before the conversation was created
    /// (`a_restored_tombstone_that_contradicts_itself_or_its_conversation_is_refused`).
    pub fn deleted(self, deletion: ConversationDeletion) -> Result<Self, DeletionContradiction> {
        let deletion = match &self.deletion {
            Some(stored) => stored.followed_by(&deletion),
            None => deletion,
        };
        let initiator_contradicts = match self.owner.subject() {
            OwnerRef::Person(owner) => owner != deletion.initiator(),
            OwnerRef::Group(_) => false,
        };
        if deletion.organization() != self.owner.organization() || initiator_contradicts {
            return Err(DeletionContradiction::InitiatorNotOwner);
        }
        if deletion.requested_at_ms() < self.creation.requested_at_ms() {
            return Err(DeletionContradiction::BeforeCreation);
        }
        Ok(Self {
            deletion: Some(deletion),
            ..self
        })
    }
    /// Whether a surface and action are fit to be recorded against a
    /// conversation, before there is one to record them against.
    ///
    /// Held apart from [`Self::new`] because the two questions are asked at
    /// different moments. A creation for a conversation that already exists
    /// builds nothing — it reopens what is on record — and the caller context
    /// still travels with it, into the reopen's own audit record. Leaving the
    /// check inside the constructor meant the same surface and action were
    /// refused for a new conversation and accepted for a reopen, where a
    /// control character then landed unvalidated in a durable
    /// `correlation_id`.
    ///
    /// The authenticated session has already said who this is. What this adds
    /// is that what gets written down is readable: not blank, not unbounded,
    /// and carrying nothing that rewrites a terminal or splits a log line.
    pub fn check_creator_context(
        creator_surface: &str,
        creation_action: &str,
    ) -> Result<(), &'static str> {
        for value in [creator_surface, creation_action] {
            if value.trim().is_empty()
                || value.len() > Self::MAX_CREATOR_CONTEXT_BYTES
                || value.chars().any(char::is_control)
            {
                return Err("invalid conversation creator context");
            }
        }
        Ok(())
    }
    pub fn id(&self) -> &ConversationId {
        &self.id
    }
    pub fn organization(&self) -> &OrganizationId {
        self.owner.organization()
    }
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    /// What it was made as: never changed by a move.
    pub fn creation(&self) -> &Creation {
        &self.creation
    }
    /// The agent this conversation runs on, fixed when it was created.
    ///
    /// Fixed rather than chosen per prompt: the transcript, the restored
    /// provider session and the permissions already answered all belong to one
    /// agent, and handing them to another is not a switch, it is a different
    /// conversation wearing this one's identity.
    pub fn agent(&self) -> Option<AgentId> {
        self.agent
    }
    /// The last durably committed model selected for this conversation.
    pub fn model(&self) -> &ConversationModelId {
        &self.model
    }
    /// The last durably committed approval choice.
    pub fn approval_mode(&self) -> ConversationApprovalMode {
        self.approval_mode
    }
    /// The owning app namespace for this conversation (`nessa` by default).
    pub fn app_namespace(&self) -> &AppNamespace {
        &self.app_namespace
    }
    /// The decision that deleted it, if somebody did.
    pub fn deletion(&self) -> Option<&ConversationDeletion> {
        self.deletion.as_ref()
    }
    /// The whole owner must agree; knowing an ID grants no access.
    ///
    /// Ownership alone, deleted or not, as a record-integrity check: a stored
    /// record against the row columns it was selected by. Whether a caller may
    /// locate, act on or share the conversation is the access policy's
    /// (`ConversationAccessPolicyEvaluator`).
    pub fn allows(&self, owner: &Owner) -> bool {
        self.owner == *owner
    }
}
