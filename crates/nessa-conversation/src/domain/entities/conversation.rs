use crate::domain::{ConversationDeletion, DeletionContradiction};
use nessa_auth::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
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

/// Durable ownership of one conversation, shared by the owner's authenticated surfaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    id: ConversationId,
    owner: Owner,
    /// The person who made it, when that is not its owner: set for work a
    /// group owns.
    creator: Option<PrincipalId>,
    /// The owner it was made under, when that is not its owner now: set once
    /// it has moved. A creation fact, never changed by a move.
    created_under: Option<Owner>,
    creator_surface: String,
    creation_action: String,
    creation_requested_at_ms: u64,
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

    /// Record `creator` as the person who made this conversation. A person
    /// owner who made it is kept as the owner alone, so a conversation reads
    /// back equal to the one that was saved.
    #[must_use]
    pub fn with_creator(mut self, creator: PrincipalId) -> Self {
        self.creator = (self.owner_person() != Some(&creator)).then_some(creator);
        self
    }

    /// This conversation under `to`, its creator kept: what an owner transfer
    /// writes.
    #[must_use]
    pub fn transferred_to(mut self, to: Owner) -> Self {
        let creator = self.creator().cloned();
        let created_under = self.creation_owner().clone();
        self.owner = to;
        self.creator = None;
        self = self.with_creation_owner(created_under);
        match creator {
            Some(creator) => self.with_creator(creator),
            None => self,
        }
    }

    /// Record `owner` as the owner this conversation was made under. The
    /// owner it has now is kept as that alone, so a conversation never moved
    /// reads back equal to the one that was saved.
    #[must_use]
    pub fn with_creation_owner(mut self, owner: Owner) -> Self {
        self.created_under = (owner != self.owner).then_some(owner);
        self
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
    /// Bind an identity to the authenticated creator. Ownership never comes from prompt data.
    #[expect(
        clippy::too_many_arguments,
        reason = "the persisted conversation has eight distinct creation facts"
    )]
    pub fn new(
        id: ConversationId,
        owner: Owner,
        creator_surface: String,
        creation_action: String,
        creation_requested_at_ms: u64,
        agent: AgentId,
        model: ConversationModelId,
        approval_mode: ConversationApprovalMode,
    ) -> Result<Self, &'static str> {
        Self::restore(
            id,
            owner,
            creator_surface,
            creation_action,
            creation_requested_at_ms,
            Some(agent),
            model,
            approval_mode,
        )
    }
    /// A conversation read back from its ownership record. `agent` is `None`
    /// for a record naming an agent this build has no adapter for — one a
    /// newer build added, say. Such a conversation is still its owner's: it is
    /// listed, and it can be deleted; it cannot be opened
    /// (`a_conversation_naming_an_unknown_agent_is_listed_and_deleted_but_not_opened`).
    #[expect(
        clippy::too_many_arguments,
        reason = "restoration names every persisted creation fact explicitly"
    )]
    pub fn restore(
        id: ConversationId,
        owner: Owner,
        creator_surface: String,
        creation_action: String,
        creation_requested_at_ms: u64,
        agent: Option<AgentId>,
        model: ConversationModelId,
        approval_mode: ConversationApprovalMode,
    ) -> Result<Self, &'static str> {
        Self::check_creator_context(&creator_surface, &creation_action)?;
        // Listed as `createdAtMs`: never a time a list could not carry
        // (`a_record_created_past_the_latest_time_is_refused`).
        if creation_requested_at_ms > LATEST_TIME_MS {
            return Err("conversation creation time out of range");
        }
        Ok(Self {
            id,
            owner,
            creator: None,
            created_under: None,
            creator_surface,
            creation_action,
            creation_requested_at_ms,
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
        if deletion.organization() != self.owner.organization()
            || self
                .owner_person()
                .is_some_and(|owner| owner != deletion.initiator())
        {
            return Err(DeletionContradiction::InitiatorNotOwner);
        }
        if deletion.requested_at_ms() < self.creation_requested_at_ms {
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
    /// The person its agents act as: the owner, while the owner is a person.
    /// A conversation a group owns has none.
    pub fn owner_person(&self) -> Option<&PrincipalId> {
        self.owner.subject().as_person()
    }
    /// The person who made it: its recorded creator, else its owner while
    /// the owner is a person.
    pub fn creator(&self) -> Option<&PrincipalId> {
        self.creator.as_ref().or_else(|| self.owner_person())
    }
    /// The owner this conversation was made under, whoever owns it now.
    pub fn creation_owner(&self) -> &Owner {
        self.created_under.as_ref().unwrap_or(&self.owner)
    }
    pub fn creator_surface(&self) -> &str {
        &self.creator_surface
    }
    pub fn creation_action(&self) -> &str {
        &self.creation_action
    }
    pub fn creation_requested_at_ms(&self) -> u64 {
        self.creation_requested_at_ms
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
