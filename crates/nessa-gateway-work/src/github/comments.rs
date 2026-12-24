use async_trait::async_trait;
use nessa_contract_work::methods::{
    GithubAddComment, GithubAddReaction, GithubGetFeed, GithubListComments, GithubRemoveReaction,
};
use nessa_contract_work::methods::{
    GithubAddCommentError, GithubAddReactionError, GithubGetFeedError, GithubListCommentsError,
    GithubRemoveReactionError,
};
use nessa_contract_work::shapes::{
    GithubAddCommentParams, GithubAddCommentResult, GithubAddReactionParams,
    GithubAddReactionResult, GithubGetFeedParams, GithubGetFeedResult, GithubListCommentsParams,
    GithubListCommentsResult, GithubRemoveReactionParams, GithubRemoveReactionResult,
};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_github::application::GithubReadFailure;
use nessa_github::domain::{GithubReadKind, GithubRepository, GithubWriteKind};
use nessa_github_access::{GithubReadError, GithubWriteOutcome};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde_json::{json, Value};

use super::area::{Desk, Github};
use super::feed::feed;
use super::refusals::{malformed, unread, unwritten, FromGithub};
use super::rows::{parse_comment, MAX_COMMENT_BODY_CHARS};

const MAX_COMMENTS: usize = 100;
const REACTIONS: [&str; 8] = [
    "+1", "-1", "laugh", "confused", "heart", "hooray", "rocket", "eyes",
];

fn repository<E>(full_name: &str) -> Result<GithubRepository, Refused<E>> {
    let (owner, name) = full_name.split_once('/').ok_or_else(malformed)?;
    GithubRepository::new(owner, name).map_err(|_| malformed())
}

fn some_id<E>(ids: &[u64]) -> Result<(), Refused<E>> {
    if ids.contains(&0) {
        return Err(malformed());
    }
    Ok(())
}

async fn write(
    github: &Github,
    repository: &GithubRepository,
    kind: GithubWriteKind,
    payload: Value,
) -> Result<GithubWriteOutcome, GithubReadError> {
    github
        .connections
        .write_repository(repository, kind, payload)
        .await
}

fn unreadable<E: FromGithub>() -> Refused<E> {
    Refused::Unknown(E::UNREACHABLE)
}

#[async_trait]
impl Handle<GithubGetFeed> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubGetFeedParams,
    ) -> Result<GithubGetFeedResult, Refused<GithubGetFeedError>> {
        let (github, unlock) = self.open()?;
        let read = feed(&github.connections, params, self.now()).await;
        self.read_within(unlock, read)
    }
}

#[async_trait]
impl Handle<GithubListComments> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubListCommentsParams,
    ) -> Result<GithubListCommentsResult, Refused<GithubListCommentsError>> {
        let (github, unlock) = self.open()?;
        let read = comments(github, params).await;
        self.read_within(unlock, read)
    }
}

async fn comments(
    github: &Github,
    params: GithubListCommentsParams,
) -> Result<GithubListCommentsResult, Refused<GithubListCommentsError>> {
    some_id(&[params.number])?;
    let on = repository(&params.repository)?;
    let (_stop, stop) = tokio::sync::watch::channel(false);
    let kind = GithubReadKind::IssueComments {
        number: params.number,
        page: 1,
    };
    let answer = github
        .connections
        .read_repository(&on, kind, stop)
        .await
        .map_err(unread)?;
    let items = answer
        .as_array()
        .ok_or(Refused::Because(GithubListCommentsError::GithubUnreachable))?;
    let read: Vec<_> = items
        .iter()
        .take(MAX_COMMENTS)
        .filter_map(|item| parse_comment(&params.repository, params.number, item))
        .collect();
    let (comments, all_fit) = fit(read, MAX_COMMENTS, LISTED_ROOM_BYTES);
    Ok(GithubListCommentsResult {
        items: comments,
        truncated: !all_fit || items.len() > MAX_COMMENTS,
    })
}

#[async_trait]
impl Handle<GithubAddComment> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubAddCommentParams,
    ) -> Result<GithubAddCommentResult, Refused<GithubAddCommentError>> {
        let (github, unlock) = self.open()?;
        let body = params.body.trim();
        some_id(&[params.number])?;
        if body.is_empty() || params.body.chars().count() > MAX_COMMENT_BODY_CHARS {
            return Err(malformed());
        }
        let on = repository(&params.repository)?;
        let kind = GithubWriteKind::IssueComment {
            number: params.number,
        };
        let written = write(github, &on, kind, json!({ "body": body })).await;
        let written = self.written_within(unlock, written.map_err(unwritten))?;
        let comment = parse_comment(&params.repository, params.number, &written.value)
            .ok_or_else(unreadable)?;
        Ok(GithubAddCommentResult { comment })
    }
}

#[async_trait]
impl Handle<GithubAddReaction> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubAddReactionParams,
    ) -> Result<GithubAddReactionResult, Refused<GithubAddReactionError>> {
        let (github, unlock) = self.open()?;
        some_id(&[params.comment_id])?;
        let on = repository(&params.repository)?;
        let content = params.content;
        if !REACTIONS.contains(&content.as_str()) {
            return Err(malformed());
        }
        let kind = GithubWriteKind::CommentReaction {
            comment_id: params.comment_id,
        };
        let written = write(github, &on, kind, json!({ "content": content })).await;
        let written = self.written_within(unlock, written.map_err(unwritten))?;
        let id = written.value["id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(unreadable)?;
        Ok(GithubAddReactionResult {
            id,
            content,
            created: written.created,
        })
    }
}

#[async_trait]
impl Handle<GithubRemoveReaction> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        params: GithubRemoveReactionParams,
    ) -> Result<GithubRemoveReactionResult, Refused<GithubRemoveReactionError>> {
        let (github, unlock) = self.open()?;
        some_id(&[params.comment_id, params.reaction_id])?;
        let on = repository(&params.repository)?;
        let kind = GithubWriteKind::DeleteCommentReaction {
            comment_id: params.comment_id,
            reaction_id: params.reaction_id,
        };
        let removed = match write(github, &on, kind, Value::Null).await {
            Ok(_) | Err(GithubReadError::Api(GithubReadFailure::NotFound)) => Ok(()),
            Err(error) => Err(unwritten(error)),
        };
        self.written_within(unlock, removed)?;
        Ok(GithubRemoveReactionResult { removed: true })
    }
}
