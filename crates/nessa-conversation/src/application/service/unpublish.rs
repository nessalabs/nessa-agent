use super::{load_conversation, ConversationService};
use crate::application::{
    AccessAction, AttachmentRelease, AttachmentReleaseCause, ConversationCaller, ConversationError,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    ArtifactRemoval, ArtifactRemoveError, PublishedFile,
};

impl ConversationService {
    /// Delete `file` from conversation `id` for its owner: every record of
    /// it and of the names it was published under and, unless a message the
    /// person sent or a remaining record shows the same bytes, the hold on
    /// each removed file's bytes (`docs/state/services/gateway/output-unpublish.md`).
    /// It waits for a message being sent to the chat, which checks the files
    /// it names are held before it is accepted, so a message is never
    /// accepted naming bytes this let go of.
    ///
    /// # Errors
    /// `NotFound` or `Deleted` for a conversation that is not the caller's
    /// or was deleted; `AttachmentNotFound` when nothing records or holds the
    /// file; `AttachmentCleanup` when the records are gone and letting go of
    /// the bytes did not complete, which asking again finishes.
    pub async fn unpublish(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        file: PublishedFile,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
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
            .ok_or(ConversationError::AttachmentNotFound)?;
        let live = self.resolve(&id, &caller).await?;
        let release = AttachmentRelease {
            organization_id: caller.organization_id.clone(),
            conversation_id: id.clone(),
            cause: AttachmentReleaseCause::FileUnpublished,
            initiator_principal_id: caller.principal_id.clone(),
            initiator_surface_id: caller.surface_id.clone(),
            correlation_id: caller.action_id.clone(),
        };
        let outcome = live
            .agent
            .session_manager()
            .remove_artifact(&file, &actor, |held| {
                let attachments = attachments.clone();
                let release = release.clone();
                async move { attachments.release_file(release, &held).await }
            })
            .await;
        self.inner.live_changes.publish(&id);
        match outcome {
            Ok(ArtifactRemoval::Removed | ArtifactRemoval::Released) => Ok(()),
            Ok(ArtifactRemoval::NotFound) => Err(ConversationError::AttachmentNotFound),
            Err(ArtifactRemoveError::NotLoaded) => Err(ConversationError::Unavailable),
            Err(ArtifactRemoveError::Storage(error)) => Err(ConversationError::Storage(error)),
            Err(ArtifactRemoveError::Release(error)) => Err(error),
        }
    }
}
