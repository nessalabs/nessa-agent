use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, DecisionForCall, VoiceRead,
    VoiceReadAnswer, VoiceReadFailure,
};
use nessa_session_view::domain::ConversationId;

use crate::voice::application::AutoPickPause;
use crate::voice::{DecisionsUnread, WaitingDecisions};

pub struct ServiceDecisions(pub ConversationService);

fn unread(failure: VoiceReadFailure) -> DecisionsUnread {
    match failure {
        VoiceReadFailure::NotWaiting => DecisionsUnread::NotWaiting,
        VoiceReadFailure::NotFound => DecisionsUnread::NotFound,
        VoiceReadFailure::Unavailable => DecisionsUnread::Unavailable,
    }
}

#[async_trait]
impl WaitingDecisions for ServiceDecisions {
    async fn waiting(
        &self,
        by: &ConversationCaller,
    ) -> Result<Vec<DecisionForCall>, DecisionsUnread> {
        self.0.decisions_for_call(by).await.map_err(unread)
    }

    async fn chat_of(
        &self,
        by: &ConversationCaller,
        ask: &str,
    ) -> Result<ConversationId, DecisionsUnread> {
        self.0.ask_conversation(by, ask).await.map_err(unread)
    }

    async fn read(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        ask: &str,
        what: VoiceRead,
    ) -> Result<VoiceReadAnswer, DecisionsUnread> {
        self.0.voice_read(by, chat, ask, what).await.map_err(unread)
    }
}

#[async_trait]
impl AutoPickPause for ServiceDecisions {
    async fn began(&self, organization: &OrganizationId, person: &PrincipalId) {
        self.0.voice_lease_started(organization, person).await;
    }

    async fn ended(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        at_ms: u64,
    ) -> Result<(), ConversationError> {
        self.0
            .record_call_pause_ended(organization, person, at_ms)
            .await
    }
}
