use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::Written;
use nessa_artifacts::domain::CommentId;
use nessa_chat_artifacts::{
    ArtifactCommentsView, ArtifactListing, ArtifactReach, ArtifactRepliesView, ChatArtifacts,
    CommentAnswer, CommentAsk,
};
use nessa_chat_ports::ChatCaller;
use nessa_contract_work::methods::{
    ArtifactsAddComment, ArtifactsAddReply, ArtifactsAddVersion, ArtifactsListComments,
    ArtifactsListReplies, ArtifactsListVersions, ArtifactsResolveComment,
};
use nessa_conversation::application::{
    comes_before_the_work, trace_refusal_causes, ArtifactRevise as Revision, ConversationCaller,
    ConversationError, ConversationService,
};
use nessa_product_values::Method;
use nessa_session_view::domain::ConversationId;

use super::{Commenting, ContentRule, Contents, Failed};

pub struct ServiceContents {
    pub artifacts: Arc<ChatArtifacts>,
    pub conversations: Arc<ConversationService>,
}

fn failed(method: &str, error: ConversationError) -> Failed {
    trace_refusal_causes(method, &error);
    Failed::Refused(match error {
        ConversationError::ArtifactNotFound => ContentRule::ArtifactNotFound,
        ConversationError::NotFound | ConversationError::Deleted => ContentRule::ChatNotFound,
        ConversationError::CapabilitiesRefused { .. } => ContentRule::OthersChat,
        ConversationError::CommentTargetGone => ContentRule::CommentGone,
        ConversationError::CommentsFull | ConversationError::Quota => ContentRule::Full,
        ConversationError::CommentRateLimited => ContentRule::TooOften,
        ConversationError::IdempotencyConflict => ContentRule::RequestReused,
        ConversationError::StaleVersion => ContentRule::Stale,
        ConversationError::ReplaceRequired => ContentRule::ReplaceRequired,
        ConversationError::NotADocument => ContentRule::NotADocument,
        ConversationError::VersionCap => ContentRule::VersionCap,
        ConversationError::AttachmentNotFound => ContentRule::UploadNotHeld,
        ConversationError::MethodUnavailable => ContentRule::NoneKept,
        ConversationError::InvalidInput => ContentRule::Malformed,
        ConversationError::AfterItBegan(_) => return Failed::Lost,
        error if comes_before_the_work(&error) => return Failed::NotStarted,
        _ => return Failed::Lost,
    })
}

#[async_trait]
impl Contents for ServiceContents {
    async fn versions(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
    ) -> Result<ArtifactListing, Failed> {
        let reader = ChatCaller::from(&reader);
        self.artifacts
            .artifact_versions(&reach, &reader, &artifact)
            .await
            .map_err(|error| failed(ArtifactsListVersions::NAME, ConversationError::from(error)))
    }

    async fn comments(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
        after: Option<u64>,
    ) -> Result<ArtifactCommentsView, Failed> {
        let reader = ChatCaller::from(&reader);
        self.artifacts
            .artifact_comments(reach, reader, artifact, after)
            .await
            .map_err(|error| failed(ArtifactsListComments::NAME, ConversationError::from(error)))
    }

    async fn replies(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<ArtifactRepliesView, Failed> {
        let reader = ChatCaller::from(&reader);
        self.artifacts
            .artifact_replies(reach, reader, artifact, thread, before)
            .await
            .map_err(|error| failed(ArtifactsListReplies::NAME, ConversationError::from(error)))
    }

    async fn write(
        &self,
        by: Commenting,
        reach: ArtifactReach,
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<CommentAnswer, Failed> {
        let method = match &ask {
            CommentAsk::Thread { .. } => ArtifactsAddComment::NAME,
            CommentAsk::Reply { .. } => ArtifactsAddReply::NAME,
            CommentAsk::Resolve { .. } => ArtifactsResolveComment::NAME,
        };
        self.artifacts
            .write_artifact_comment(
                reach,
                ChatCaller::from(&by.opens),
                ChatCaller::from(&by.signs),
                artifact,
                ask,
            )
            .await
            .map_err(|error| failed(method, ConversationError::from(error)))
    }

    async fn revise(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: Revision,
    ) -> Result<Written, Failed> {
        self.conversations
            .revise(chat, by, ask)
            .await
            .map_err(|error| failed(ArtifactsAddVersion::NAME, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_025_each_refusal_of_the_service_is_one_rule() {
        use ContentRule as Rule;
        use ConversationError as Error;
        for (error, rule) in [
            (Error::ArtifactNotFound, Rule::ArtifactNotFound),
            (Error::NotFound, Rule::ChatNotFound),
            (Error::Deleted, Rule::ChatNotFound),
            (Error::CommentTargetGone, Rule::CommentGone),
            (Error::CommentsFull, Rule::Full),
            (Error::Quota, Rule::Full),
            (Error::CommentRateLimited, Rule::TooOften),
            (Error::IdempotencyConflict, Rule::RequestReused),
            (Error::StaleVersion, Rule::Stale),
            (Error::ReplaceRequired, Rule::ReplaceRequired),
            (Error::NotADocument, Rule::NotADocument),
            (Error::VersionCap, Rule::VersionCap),
            (Error::AttachmentNotFound, Rule::UploadNotHeld),
            (Error::MethodUnavailable, Rule::NoneKept),
            (Error::InvalidInput, Rule::Malformed),
        ] {
            assert_eq!(failed("artifacts.addReply", error), Failed::Refused(rule));
        }
        assert_eq!(
            failed("artifacts.addReply", Error::Unavailable),
            Failed::Lost
        );
        assert_eq!(
            failed("artifacts.addVersion", Error::ModelChangeNotApplied),
            Failed::NotStarted
        );
        for late in [Error::ArtifactNotFound, Error::ModelChangeNotApplied] {
            let late = Error::AfterItBegan(Box::new(late));
            assert_eq!(failed("artifacts.addReply", late), Failed::Lost);
        }
    }
}
