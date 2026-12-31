use super::super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{AskedStart, ChosenStart, SavedStart, SavedStartProblem, ToldStart};
use nessa_conversation_core::ConversationId;

impl ConversationService {
    pub(in crate::application::service) async fn chosen_start(
        &self,
        caller: &ConversationCaller,
        asked: &AskedStart,
    ) -> Result<ChosenStart, ConversationError> {
        let starts = self.inner.creating.saved_starts.as_ref();
        let starts = starts.ok_or(ConversationError::SavedStart(SavedStartProblem::NotFound))?;
        starts
            .choose(&caller.organization_id, &caller.principal_id, asked)
            .await
            .map_err(ConversationError::SavedStart)
    }

    pub(in crate::application::service) async fn told(
        &self,
        start: Option<SavedStart>,
    ) -> Result<Option<ToldStart>, ConversationError> {
        let Some(start) = start else { return Ok(None) };
        let starts = self.inner.creating.saved_starts.as_ref();
        let starts = starts.ok_or(ConversationError::SavedStart(
            SavedStartProblem::Unavailable,
        ))?;
        let text = starts.told(&start).await;
        let text = text.map_err(ConversationError::SavedStart)?;
        Ok(Some(ToldStart { start, text }))
    }

    pub async fn started_with(
        &self,
        id: &ConversationId,
    ) -> Result<Option<SavedStart>, ConversationError> {
        Ok(self.pinned_start(id).await?.and_then(|start| start.saved))
    }
}
