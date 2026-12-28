use crate::domain::Conversation;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderSessionLink {
    Unread,
    Absent,
    Recorded(ExecutionSessionId),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderSessionErasure {
    NoProviderSession,
    SessionUnknown,
    Deleted,
    Archived,
    Acknowledged,
    NotListed,
    NotSupported,
    NoHandler,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeletionContradiction {
    InitiatorNotOwner,
    BeforeCreation,
    ImpossibleProgress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationDeletion {
    organization: OrganizationId,
    initiator: PrincipalId,
    surface: String,
    request: String,
    requested_at_ms: u64,
    with_artifacts: bool,
    provider_session: ProviderSessionLink,
    provider_erasure: Option<ProviderSessionErasure>,
    erased: bool,
}
impl ConversationDeletion {
    pub fn new(
        organization: OrganizationId,
        initiator: PrincipalId,
        surface: String,
        request: String,
        requested_at_ms: u64,
    ) -> Result<Self, &'static str> {
        Conversation::check_creator_context(&surface, &request)?;
        Ok(Self {
            organization,
            initiator,
            surface,
            request,
            requested_at_ms,
            with_artifacts: false,
            provider_session: ProviderSessionLink::Unread,
            provider_erasure: None,
            erased: false,
        })
    }
    pub fn with_artifacts(self, with_artifacts: bool) -> Self {
        Self {
            with_artifacts,
            ..self
        }
    }
    pub fn takes_artifacts(&self) -> bool {
        self.with_artifacts
    }
    pub fn restore(
        decision: Self,
        provider_session: ProviderSessionLink,
        provider_erasure: Option<ProviderSessionErasure>,
        erased: bool,
    ) -> Result<Self, DeletionContradiction> {
        let settled_as_expected = match (&provider_session, provider_erasure) {
            (ProviderSessionLink::Unread, erasure) => erasure.is_none(),
            (ProviderSessionLink::Absent, erasure) => {
                erasure == Some(ProviderSessionErasure::NoProviderSession)
            }
            (ProviderSessionLink::Unknown, erasure) => {
                erasure == Some(ProviderSessionErasure::SessionUnknown)
            }
            (ProviderSessionLink::Recorded(_), None) => true,
            (ProviderSessionLink::Recorded(_), Some(erasure)) => !matches!(
                erasure,
                ProviderSessionErasure::NoProviderSession | ProviderSessionErasure::SessionUnknown
            ),
        };
        if !settled_as_expected || (erased && provider_erasure.is_none()) {
            return Err(DeletionContradiction::ImpossibleProgress);
        }
        Ok(Self {
            provider_session,
            provider_erasure,
            erased,
            ..decision
        })
    }
    pub fn is_same_decision(&self, other: &Self) -> bool {
        self.organization == other.organization
            && self.initiator == other.initiator
            && self.surface == other.surface
            && self.request == other.request
    }
    pub fn chose_otherwise(&self, other: &Self) -> bool {
        self.is_same_decision(other) && self.with_artifacts != other.with_artifacts
    }
    pub fn after_reading(&self, session: Option<ExecutionSessionId>) -> Self {
        if self.provider_session != ProviderSessionLink::Unread {
            return self.clone();
        }
        let (provider_session, provider_erasure) = match session {
            Some(session) => (ProviderSessionLink::Recorded(session), None),
            None => (
                ProviderSessionLink::Absent,
                Some(ProviderSessionErasure::NoProviderSession),
            ),
        };
        Self {
            provider_session,
            provider_erasure,
            ..self.clone()
        }
    }
    pub fn after_losing_history(&self) -> Self {
        if self.provider_session != ProviderSessionLink::Unread {
            return self.clone();
        }
        Self {
            provider_session: ProviderSessionLink::Unknown,
            provider_erasure: Some(ProviderSessionErasure::SessionUnknown),
            ..self.clone()
        }
    }
    pub fn after_provider_erasure(&self, erasure: ProviderSessionErasure) -> Self {
        let recorded = matches!(self.provider_session, ProviderSessionLink::Recorded(_));
        if !recorded
            || self.provider_erasure.is_some()
            || matches!(
                erasure,
                ProviderSessionErasure::NoProviderSession | ProviderSessionErasure::SessionUnknown
            )
        {
            return self.clone();
        }
        Self {
            provider_erasure: Some(erasure),
            ..self.clone()
        }
    }
    pub fn after_erasure(&self) -> Option<Self> {
        self.provider_erasure.is_some().then(|| Self {
            erased: true,
            ..self.clone()
        })
    }
    pub fn followed_by(&self, later: &Self) -> Self {
        if !self.is_same_decision(later) {
            return self.clone();
        }
        let read = match &later.provider_session {
            ProviderSessionLink::Unread => self.clone(),
            ProviderSessionLink::Absent => self.after_reading(None),
            ProviderSessionLink::Recorded(session) => self.after_reading(Some(session.clone())),
            ProviderSessionLink::Unknown => self.after_losing_history(),
        };
        let settled = match later.provider_erasure {
            Some(erasure) => read.after_provider_erasure(erasure),
            None => read,
        };
        match later.erased.then(|| settled.after_erasure()).flatten() {
            Some(finished) => finished,
            None => settled,
        }
    }
    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }
    pub fn initiator(&self) -> &PrincipalId {
        &self.initiator
    }
    pub fn surface(&self) -> &str {
        &self.surface
    }
    pub fn request(&self) -> &str {
        &self.request
    }
    pub fn requested_at_ms(&self) -> u64 {
        self.requested_at_ms
    }
    pub fn provider_session(&self) -> &ProviderSessionLink {
        &self.provider_session
    }
    pub fn provider_erasure(&self) -> Option<ProviderSessionErasure> {
        self.provider_erasure
    }
    pub fn erased(&self) -> bool {
        self.erased
    }
}
