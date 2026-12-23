use std::collections::BTreeSet;

use async_trait::async_trait;
use nessa_artifacts::domain::{ArtifactCommentLimits, CommentId};
use nessa_auth::domain::PrincipalId;
use nessa_contract_work::methods::{
    ArtifactComments, ArtifactCommentsError, ArtifactGet, ArtifactGetError, ArtifactReplies,
    ArtifactRepliesError, ArtifactVersions, ArtifactVersionsError,
};
use nessa_contract_work::shapes::{
    ArtifactCommentsParams, ArtifactCommentsResult, ArtifactGetParams, ArtifactGetResult,
    ArtifactRepliesParams, ArtifactRepliesResult, ArtifactVersionsParams, ArtifactVersionsResult,
};
use nessa_conversation::application::ArtifactListing;
use nessa_conversation::artifact_wire::{
    artifact_people, name_artifacts, people_in, reply_told, thread_told, version_told,
};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationArtifact;
use nessa_product_values::{Method, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::super::{artifact, malformed};
use super::refusals::{unread, Told};
use super::{ContentRule, ContentsArea, Failed};

fn cursor<E>(value: &str) -> Result<u64, Refused<E>> {
    value
        .parse::<u64>()
        .ok()
        .filter(|position| *position <= ArtifactCommentLimits::PAST_NEWEST)
        .ok_or_else(malformed)
}

impl ContentsArea {
    async fn listed<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        chat: Option<&str>,
        (id, after): (&str, u64),
    ) -> Result<(Vec<ConversationArtifact>, u64), Refused<M::Error>> {
        let contents = self.contents()?;
        let id = artifact(id)?;
        let way = self.reading::<M>(caller, chat).await?;
        let ArtifactListing { artifact, versions } = contents
            .versions(way.signs, way.reach, id)
            .await
            .map_err(unread)?;
        let mut told = versions
            .iter()
            .filter(|version| u64::from(version.number) > after)
            .map(|version| version_told(&artifact, version))
            .collect::<Option<Vec<_>>>()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        let people = artifact_people(&told)
            .filter_map(|person| PrincipalId::new(person).ok())
            .collect::<BTreeSet<_>>();
        let names = self.names(caller, people.into_iter().collect()).await;
        name_artifacts(&mut told, &names);
        Ok((told, artifact.change))
    }
}

#[async_trait]
impl Handle<ArtifactGet> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactGetParams,
    ) -> Result<ArtifactGetResult, Refused<ArtifactGetError>> {
        let (versions, change) = self
            .listed::<ArtifactGet>(
                caller,
                params.conversation_id.as_deref(),
                (&params.artifact_id, 0),
            )
            .await?;
        let artifact = versions
            .into_iter()
            .last()
            .ok_or_else(|| unread(Failed::Refused(ContentRule::ArtifactNotFound)))?;
        Ok(ArtifactGetResult { artifact, change })
    }
}

#[async_trait]
impl Handle<ArtifactVersions> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactVersionsParams,
    ) -> Result<ArtifactVersionsResult, Refused<ArtifactVersionsError>> {
        let (versions, change) = self
            .listed::<ArtifactVersions>(
                caller,
                params.conversation_id.as_deref(),
                (&params.artifact_id, params.after.unwrap_or(0)),
            )
            .await?;
        let (versions, complete) = fit(versions, usize::MAX, LISTED_ROOM_BYTES);
        Ok(ArtifactVersionsResult {
            artifact_id: params.artifact_id,
            versions,
            more: !complete,
            change,
        })
    }
}

#[async_trait]
impl Handle<ArtifactComments> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactCommentsParams,
    ) -> Result<ArtifactCommentsResult, Refused<ArtifactCommentsError>> {
        let contents = self.contents()?;
        let id = artifact(&params.artifact_id)?;
        let after = params.cursor.as_deref().map(cursor).transpose()?;
        let way = self
            .reading::<ArtifactComments>(caller, params.conversation_id.as_deref())
            .await?;
        let view = contents
            .comments(way.opens, way.reach, id, after)
            .await
            .map_err(unread)?;
        let people = people_in(view.threads.iter().map(|shown| &shown.thread));
        let names = self.names(caller, people).await;
        Ok(ArtifactCommentsResult {
            artifact_id: params.artifact_id,
            comments: view
                .threads
                .into_iter()
                .map(|shown| thread_told(shown, &id, &names))
                .collect(),
            next: view.next.map(|position| position.to_string()),
            change: view.change,
        })
    }
}

#[async_trait]
impl Handle<ArtifactReplies> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactRepliesParams,
    ) -> Result<ArtifactRepliesResult, Refused<ArtifactRepliesError>> {
        let contents = self.contents()?;
        let id = artifact(&params.artifact_id)?;
        let thread = CommentId::parse(&params.comment_id).map_err(|_| malformed())?;
        let before = cursor(&params.before)?;
        let way = self
            .reading::<ArtifactReplies>(caller, params.conversation_id.as_deref())
            .await?;
        let view = contents
            .replies(way.opens, way.reach, id, thread, before)
            .await
            .map_err(unread)?;
        let people = view
            .page
            .replies
            .iter()
            .filter_map(|reply| PrincipalId::new(&reply.author.person).ok())
            .collect::<BTreeSet<_>>();
        let names = self.names(caller, people.into_iter().collect()).await;
        Ok(ArtifactRepliesResult {
            artifact_id: params.artifact_id,
            comment_id: params.comment_id,
            replies: view
                .page
                .replies
                .iter()
                .map(|reply| reply_told(reply, &names))
                .collect(),
            earlier: view.page.earlier.map(|position| position.to_string()),
            change: view.change,
        })
    }
}
