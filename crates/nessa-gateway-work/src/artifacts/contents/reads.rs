use std::collections::BTreeSet;

use async_trait::async_trait;
use nessa_artifacts::domain::{ArtifactCommentLimits, CommentId};
use nessa_auth_ports::domain::PrincipalId;
use nessa_chat_artifacts::artifact_wire::{
    artifact_people, comments_told, name_artifacts, people_in, reply_told, version_told,
};
use nessa_chat_artifacts::ArtifactListing;
use nessa_contract_work::methods::{
    ArtifactsGet, ArtifactsGetError, ArtifactsListComments, ArtifactsListCommentsError,
    ArtifactsListReplies, ArtifactsListRepliesError, ArtifactsListVersions,
    ArtifactsListVersionsError,
};
use nessa_contract_work::shapes::{
    ArtifactsGetParams, ArtifactsGetResult, ArtifactsListCommentsParams,
    ArtifactsListRepliesParams, ArtifactsListRepliesResult, ArtifactsListVersionsParams,
    ArtifactsListVersionsResult,
};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_product_values::shapes::{ArtifactsListCommentsResult, SessionArtifact};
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

struct Listed {
    versions: Vec<SessionArtifact>,
    revision: u64,
    named: bool,
}

impl ContentsArea {
    async fn listed<M: Method<Error: Told>>(
        &self,
        caller: &Caller,
        chat: Option<&str>,
        (id, after): (&str, u64),
    ) -> Result<Listed, Refused<M::Error>> {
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
        Ok(Listed {
            versions: told,
            revision: artifact.change,
            named: artifact.renamed,
        })
    }
}

#[async_trait]
impl Handle<ArtifactsGet> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsGetParams,
    ) -> Result<ArtifactsGetResult, Refused<ArtifactsGetError>> {
        let Listed {
            versions, revision, ..
        } = self
            .listed::<ArtifactsGet>(
                caller,
                params.session_id.as_deref(),
                (&params.artifact_id, 0),
            )
            .await?;
        let artifact = versions
            .into_iter()
            .last()
            .ok_or_else(|| unread(Failed::Refused(ContentRule::ArtifactNotFound)))?;
        Ok(ArtifactsGetResult { artifact, revision })
    }
}

#[async_trait]
impl Handle<ArtifactsListVersions> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsListVersionsParams,
    ) -> Result<ArtifactsListVersionsResult, Refused<ArtifactsListVersionsError>> {
        let Listed {
            versions,
            revision,
            named,
        } = self
            .listed::<ArtifactsListVersions>(
                caller,
                params.session_id.as_deref(),
                (&params.artifact_id, params.after.unwrap_or(0)),
            )
            .await?;
        let (items, complete) = fit(versions, usize::MAX, LISTED_ROOM_BYTES);
        Ok(ArtifactsListVersionsResult {
            artifact_id: params.artifact_id,
            items,
            more: !complete,
            named,
            revision,
        })
    }
}

#[async_trait]
impl Handle<ArtifactsListComments> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsListCommentsParams,
    ) -> Result<ArtifactsListCommentsResult, Refused<ArtifactsListCommentsError>> {
        let contents = self.contents()?;
        let id = artifact(&params.artifact_id)?;
        let after = params.after.as_deref().map(cursor).transpose()?;
        let way = self
            .reading::<ArtifactsListComments>(caller, params.session_id.as_deref())
            .await?;
        let view = contents
            .comments(way.opens, way.reach, id, after)
            .await
            .map_err(unread)?;
        let people = people_in(view.threads.iter().map(|shown| &shown.thread));
        let names = self.names(caller, people).await;
        let next = view.next.map(|position| position.to_string());
        Ok(comments_told(&id, view.change, view.threads, next, &names))
    }
}

#[async_trait]
impl Handle<ArtifactsListReplies> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsListRepliesParams,
    ) -> Result<ArtifactsListRepliesResult, Refused<ArtifactsListRepliesError>> {
        let contents = self.contents()?;
        let id = artifact(&params.artifact_id)?;
        let thread = CommentId::parse(&params.comment_id).map_err(|_| malformed())?;
        let before = cursor(&params.after)?;
        let way = self
            .reading::<ArtifactsListReplies>(caller, params.session_id.as_deref())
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
        Ok(ArtifactsListRepliesResult {
            artifact_id: params.artifact_id,
            comment_id: params.comment_id,
            items: view
                .page
                .replies
                .iter()
                .map(|reply| reply_told(reply, &names))
                .collect(),
            next: view.page.earlier.map(|position| position.to_string()),
            revision: view.change,
        })
    }
}
