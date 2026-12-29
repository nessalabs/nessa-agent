use crate::domain::{ConversationDeletion, DeletionContradiction};
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId, LATEST_TIME_MS};
use nessa_types::agents::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationRefusal {
    NotFound,
    Deleted,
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
    side_of: Option<ConversationId>,
    deletion: Option<ConversationDeletion>,
}
impl Conversation {
    pub const MAX_CREATOR_CONTEXT_BYTES: usize = 256;

    #[must_use]
    pub fn transferred_to(self, to: Owner) -> Self {
        Self { owner: to, ..self }
    }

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

    #[must_use]
    pub fn beside(mut self, source: Option<ConversationId>) -> Self {
        self.side_of = source;
        self
    }

    pub fn side_of(&self) -> Option<&ConversationId> {
        self.side_of.as_ref()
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
    pub fn with_agent_selection(mut self, agent: AgentId, model: ConversationModelId) -> Self {
        self.agent = Some(agent);
        self.model = model;
        self
    }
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
            side_of: None,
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
            side_of: None,
            deletion: None,
        })
    }
    pub fn deleted(self, deletion: ConversationDeletion) -> Result<Self, DeletionContradiction> {
        let deletion = match &self.deletion {
            Some(stored) => stored.followed_by(&deletion),
            None => deletion,
        };
        let initiator_contradicts = match self.owner.subject() {
            OwnerRef::Person(owner) => self.side_of.is_none() && owner != deletion.initiator(),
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
    pub fn creation(&self) -> &Creation {
        &self.creation
    }
    pub fn agent(&self) -> Option<AgentId> {
        self.agent
    }
    pub fn model(&self) -> &ConversationModelId {
        &self.model
    }
    pub fn approval_mode(&self) -> ConversationApprovalMode {
        self.approval_mode
    }
    pub fn app_namespace(&self) -> &AppNamespace {
        &self.app_namespace
    }
    pub fn deletion(&self) -> Option<&ConversationDeletion> {
        self.deletion.as_ref()
    }
    pub fn allows(&self, owner: &Owner) -> bool {
        self.owner == *owner
    }
}
