use super::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationSummary, LATEST_TIME_MS,
};
use nessa_conversation_core::ConversationId;
use nessa_types::agents::AgentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueMetadata {
    id: ConversationId,
    created_at_ms: u64,
    agent: Option<AgentId>,
    model: ConversationModelId,
    approval_mode: ConversationApprovalMode,
    summary: Option<ConversationSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogueMetadataError {
    CreationTime,
}

impl CatalogueMetadata {
    pub fn new(
        id: ConversationId,
        created_at_ms: u64,
        agent: Option<AgentId>,
        model: ConversationModelId,
        approval_mode: ConversationApprovalMode,
        summary: Option<ConversationSummary>,
    ) -> Result<Self, CatalogueMetadataError> {
        if created_at_ms > LATEST_TIME_MS {
            return Err(CatalogueMetadataError::CreationTime);
        }
        Ok(Self {
            id,
            created_at_ms,
            agent,
            model,
            approval_mode,
            summary,
        })
    }

    pub fn id(&self) -> &ConversationId {
        &self.id
    }
    pub fn created_at_ms(&self) -> u64 {
        self.created_at_ms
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
    pub fn summary(&self) -> Option<&ConversationSummary> {
        self.summary.as_ref()
    }
}
