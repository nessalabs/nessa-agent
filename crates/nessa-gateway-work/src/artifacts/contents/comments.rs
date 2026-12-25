use async_trait::async_trait;
use nessa_artifacts::domain::{CommentAnchor, CommentId, CommentText};
use nessa_contract_work::methods::{
    ArtifactsAddComment, ArtifactsAddCommentError, ArtifactsAddReply, ArtifactsAddReplyError,
    ArtifactsResolveComment, ArtifactsResolveCommentError,
};
use nessa_contract_work::shapes::{
    ArtifactCommentResult, ArtifactsAddCommentParams, ArtifactsAddReplyParams,
    ArtifactsResolveCommentParams,
};
use nessa_conversation::application::{CommentAnswer, CommentAsk};
use nessa_conversation::artifact_wire::{people_in, thread_told};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ArtifactAnchor;
use nessa_product_values::Method;

use super::super::{artifact, malformed};
use super::refusals::{unchanged, Told};
use super::{Commenting, ContentsArea};

fn text<E>(text: String) -> Result<CommentText, Refused<E>> {
    CommentText::new(text).map_err(|_| malformed())
}

fn thread<E>(id: &str) -> Result<CommentId, Refused<E>> {
    CommentId::parse(id).map_err(|_| malformed())
}

fn anchor<E>(anchor: &ArtifactAnchor) -> Result<CommentAnchor, Refused<E>> {
    CommentAnchor::new(&anchor.quote, &anchor.prefix, &anchor.suffix).map_err(|_| malformed())
}

impl ContentsArea {
    async fn write<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        chat: Option<&str>,
        id: &str,
        request_id: String,
        ask: CommentAsk,
    ) -> Result<ArtifactCommentResult, Refused<M::Error>> {
        let contents = self.contents()?;
        let id = artifact(id)?;
        let way = self.commenting::<M>(caller, chat, &request_id).await?;
        let by = Commenting {
            opens: way.opens,
            signs: way.signs,
        };
        let CommentAnswer { thread, change } = contents
            .write(by, way.reach, id, ask)
            .await
            .map_err(unchanged)?;
        let people = people_in(std::iter::once(&thread.thread));
        let names = self.names(caller, people).await;
        Ok(ArtifactCommentResult {
            request_id,
            comment: thread_told(thread, &id, &names),
            revision: change,
        })
    }
}

#[async_trait]
impl Handle<ArtifactsAddComment> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsAddCommentParams,
    ) -> Result<ArtifactCommentResult, Refused<ArtifactsAddCommentError>> {
        let ask = CommentAsk::Thread {
            version: u32::try_from(params.version).map_err(|_| malformed())?,
            anchor: params.anchor.as_ref().map(anchor).transpose()?,
            text: text(params.text)?,
        };
        self.write::<ArtifactsAddComment>(
            caller,
            params.session_id.as_deref(),
            &params.artifact_id,
            params.request_id,
            ask,
        )
        .await
    }
}

#[async_trait]
impl Handle<ArtifactsAddReply> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsAddReplyParams,
    ) -> Result<ArtifactCommentResult, Refused<ArtifactsAddReplyError>> {
        let ask = CommentAsk::Reply {
            thread: thread(&params.comment_id)?,
            text: text(params.text)?,
        };
        self.write::<ArtifactsAddReply>(
            caller,
            params.session_id.as_deref(),
            &params.artifact_id,
            params.request_id,
            ask,
        )
        .await
    }
}

#[async_trait]
impl Handle<ArtifactsResolveComment> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsResolveCommentParams,
    ) -> Result<ArtifactCommentResult, Refused<ArtifactsResolveCommentError>> {
        let ask = CommentAsk::Resolve {
            thread: thread(&params.comment_id)?,
            resolved: params.resolved,
        };
        self.write::<ArtifactsResolveComment>(
            caller,
            params.session_id.as_deref(),
            &params.artifact_id,
            params.request_id,
            ask,
        )
        .await
    }
}
