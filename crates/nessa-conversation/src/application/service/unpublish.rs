use super::{load_conversation, ConversationService};
use crate::application::{
    AccessAction, AttachmentRelease, AttachmentReleaseCause, ConversationCaller, ConversationError,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    ArtifactId, ArtifactRemoval, ArtifactRemoveError,
};

impl ConversationService {
    pub async fn unpublish(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<(), ConversationError> {
        caller.actor()?;
        let _admission = self.admit().await?;
        let _submissions = self.inner.records.mode_changes().lock(&id).await;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactUnpublish,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(ConversationError::ArtifactNotFound)?;
        let live = self.resolve(&id, &Self::opener(&record, &caller)?).await?;
        self.access().admit_to(
            AccessAction::ArtifactUnpublish,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let writer = match self.writing_app(&caller)? {
            Some(app) => Self::written_by(&caller, &app),
            None => caller.clone(),
        };
        let actor = writer.actor()?;
        let release = AttachmentRelease {
            organization_id: caller.organization_id.clone(),
            conversation_id: id.clone(),
            cause: AttachmentReleaseCause::FileUnpublished,
            initiator_principal_id: writer.principal_id,
            initiator_surface_id: writer.surface_id,
            correlation_id: caller.action_id.clone(),
        };
        let outcome = live
            .agent
            .session_manager()
            .remove_artifact(&artifact, &actor, |held| {
                let attachments = attachments.clone();
                let release = release.clone();
                async move { attachments.release_file(release, &held).await }
            })
            .await;
        self.remove_owed_artifact_comments(&id, &live).await;
        self.inner.live_changes.publish(&id);
        removal_answer(outcome)
    }
}

pub(in crate::application) fn removal_answer(
    outcome: Result<ArtifactRemoval, ArtifactRemoveError<ConversationError>>,
) -> Result<(), ConversationError> {
    match outcome {
        Ok(ArtifactRemoval::Removed) => Ok(()),
        Ok(ArtifactRemoval::Released | ArtifactRemoval::NotFound) => {
            Err(ConversationError::ArtifactNotFound)
        }
        Err(ArtifactRemoveError::NotLoaded) => Err(ConversationError::Unavailable),
        Err(ArtifactRemoveError::Storage(error)) => Err(ConversationError::Storage(error)),
        Err(ArtifactRemoveError::Release(error)) => Err(error),
    }
}
