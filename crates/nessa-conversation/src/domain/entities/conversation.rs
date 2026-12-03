use crate::domain::{ConversationDeletion, DeletionContradiction};
use nessa_auth::domain::{AppNamespace, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId, LATEST_TIME_MS,
};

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

/// What a conversation was made as, fixed when it was made: the owner it
/// was made under, the person who made it, through which surface and under
/// which action, and when. No move or later change rewrites any of it; a
/// fact about who made the work is read here, never derived from who owns
/// it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Creation {
    owner: Owner,
    creator: PrincipalId,
    surface: String,
    action: String,
    requested_at_ms: u64,
}

impl Creation {
    /// `creator` making work under `owner`, through `surface` under
    /// `action`, at `requested_at_ms`.
    ///
    /// # Errors
    /// A surface or action unfit to be written down
    /// ([`Conversation::check_creator_context`]), or a time a list could not
    /// carry (`a_record_created_past_the_latest_time_is_refused`).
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
    /// The owner it was made under, whoever owns it now.
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    /// The person who made it.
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

/// Durable ownership of one conversation, shared by the owner's authenticated surfaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    id: ConversationId,
    owner: Owner,
    creation: Creation,
    /// `None` for a record naming an agent this build has no adapter for.
    agent: Option<AgentId>,
    model: ConversationModelId,
    approval_mode: ConversationApprovalMode,
    app_namespace: AppNamespace,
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
            deletion: None,
        }
    }
    /// A conversation read back from its ownership record. `agent` is `None`
    /// for a record naming an agent this build has no adapter for — one a
    /// newer build added, say. Such a conversation is still its owner's: it is
    /// listed, and it can be deleted; it cannot be opened
    /// (`a_conversation_naming_an_unknown_agent_is_listed_and_deleted_but_not_opened`).
    ///
    /// # Errors
    /// An owner outside the organization it was made in: work never moves
    /// between organizations.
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
    ///
    /// `None` when the record names an agent this build has no adapter for.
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
