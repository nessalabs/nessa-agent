use super::{socket::bounded_success, state::ProductRouteState};
use crate::conversation::application::{
    ArtifactCommentsView, ArtifactRepliesView, CommentAnswer, CommentAsk, CommentReader,
    ConversationCaller, ConversationError, ConversationService, ShownThread,
};
use nessa_artifacts::domain::{
    ArtifactCommentLimits, CommentAnchor, CommentAuthor, CommentAuthorKind, CommentId,
    CommentReply, CommentText,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{PersonName, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{
    ArtifactActor, ArtifactActorKind, ArtifactAnchor, ArtifactComment, ArtifactCommentParams,
    ArtifactCommentReply, ArtifactCommentResult, ArtifactCommentsResult, ArtifactRepliesResult,
    ArtifactReplyParams, ArtifactResolveParams,
};
use nessa_protocol::protocol::OutgoingMessage;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn artifact(id: &str) -> Result<ArtifactId, ConversationError> {
    ArtifactId::parse(id).map_err(|_| ConversationError::InvalidInput)
}

fn comment(id: &str) -> Result<CommentId, ConversationError> {
    CommentId::parse(id).map_err(|_| ConversationError::InvalidInput)
}

fn text(value: String) -> Result<CommentText, ConversationError> {
    CommentText::new(value).map_err(|_| ConversationError::InvalidInput)
}

pub(super) fn thread_ask(params: &ArtifactCommentParams) -> Result<CommentAsk, ConversationError> {
    let anchor = params
        .anchor
        .as_ref()
        .map(|anchor| {
            CommentAnchor::new(&anchor.quote, &anchor.prefix, &anchor.suffix)
                .map_err(|_| ConversationError::InvalidInput)
        })
        .transpose()?;
    Ok(CommentAsk::Thread {
        version: u32::try_from(params.version).map_err(|_| ConversationError::InvalidInput)?,
        anchor,
        text: text(params.text.clone())?,
    })
}

pub(super) fn reply_ask(params: &ArtifactReplyParams) -> Result<CommentAsk, ConversationError> {
    Ok(CommentAsk::Reply {
        thread: comment(&params.comment_id)?,
        text: text(params.text.clone())?,
    })
}

pub(super) fn resolve_ask(params: &ArtifactResolveParams) -> Result<CommentAsk, ConversationError> {
    Ok(CommentAsk::Resolve {
        thread: comment(&params.comment_id)?,
        resolved: params.resolved,
    })
}

pub(super) struct CommentTarget {
    pub(super) conversation: ConversationId,
    pub(super) caller: ConversationCaller,
    pub(super) actor: ConversationCaller,
    pub(super) artifact: ArtifactId,
}

pub(super) async fn read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    service: &ConversationService,
    frame_id: &str,
    target: CommentTarget,
    reader: CommentReader,
    after: Option<u64>,
) -> Result<OutgoingMessage, ConversationError> {
    let CommentTarget {
        conversation,
        caller,
        artifact,
        ..
    } = target;
    let ArtifactCommentsView {
        threads,
        next,
        change,
    } = service
        .artifact_comments(conversation, caller, reader, artifact, after)
        .await?;
    let names = names(state, session, threads.iter().map(|shown| &shown.thread)).await;
    Ok(bounded_success(
        frame_id,
        &ArtifactCommentsResult {
            artifact_id: artifact.to_string(),
            comments: threads
                .into_iter()
                .map(|shown| wire(shown, &artifact, &names))
                .collect(),
            next: next.map(|position| position.to_string()),
            change,
        },
    ))
}

pub(super) async fn write(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    service: &ConversationService,
    frame_id: &str,
    target: CommentTarget,
    ask: CommentAsk,
) -> Result<OutgoingMessage, ConversationError> {
    let CommentTarget {
        conversation,
        caller,
        actor,
        artifact,
    } = target;
    let request_id = actor.action_id.clone();
    let CommentAnswer { thread, change } = service
        .write_artifact_comment(conversation, caller, actor, artifact, ask)
        .await?;
    let names = names(state, session, std::iter::once(&thread.thread)).await;
    Ok(bounded_success(
        frame_id,
        &ArtifactCommentResult {
            request_id,
            comment: wire(thread, &artifact, &names),
            change,
        },
    ))
}

async fn names<'a>(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    threads: impl Iterator<Item = &'a nessa_artifacts::domain::CommentThread>,
) -> BTreeMap<PrincipalId, PersonName> {
    registry_names(state, session, people_in(threads)).await
}

pub(super) fn people_in<'a>(
    threads: impl Iterator<Item = &'a nessa_artifacts::domain::CommentThread>,
) -> Vec<PrincipalId> {
    threads
        .flat_map(|thread| {
            std::iter::once(&thread.author).chain(thread.replies.iter().map(|reply| &reply.author))
        })
        .filter_map(|author| PrincipalId::new(&author.person).ok())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

async fn registry_names(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    people: Vec<PrincipalId>,
) -> BTreeMap<PrincipalId, PersonName> {
    match (people.is_empty(), state.accounts.people.as_ref()) {
        (false, Some(registry)) => registry
            .names(session.context().organization_id(), &people)
            .await
            .unwrap_or_default(),
        _ => BTreeMap::new(),
    }
}

fn actor(author: &CommentAuthor, names: &BTreeMap<PrincipalId, PersonName>) -> ArtifactActor {
    ArtifactActor {
        kind: match author.kind {
            CommentAuthorKind::Person => ArtifactActorKind::Person,
            CommentAuthorKind::Agent => ArtifactActorKind::Agent,
        },
        person: author.person.clone(),
        surface: author.surface.clone(),
        person_name: PrincipalId::new(&author.person)
            .ok()
            .and_then(|person| names.get(&person))
            .map(|name| name.as_str().to_owned()),
        execution_id: author.execution.clone(),
    }
}

pub(super) fn wire(
    shown: ShownThread,
    artifact: &ArtifactId,
    names: &BTreeMap<PrincipalId, PersonName>,
) -> ArtifactComment {
    let ShownThread { thread, outdated } = shown;
    ArtifactComment {
        comment_id: thread.id.to_string(),
        artifact_id: artifact.to_string(),
        version: u64::from(thread.version),
        anchor: thread.anchor.as_ref().map(|anchor| ArtifactAnchor {
            quote: anchor.quote().to_owned(),
            prefix: anchor.prefix().to_owned(),
            suffix: anchor.suffix().to_owned(),
        }),
        outdated,
        author: actor(&thread.author, names),
        text: thread.text.as_str().to_owned(),
        created_at: thread.created_at_ms,
        replies: thread
            .replies
            .iter()
            .map(|reply| wire_reply(reply, names))
            .collect(),
        reply_count: thread.reply_count as u64,
        earlier: thread.earlier().map(|position| position.to_string()),
        resolved: thread.resolved,
    }
}

fn wire_reply(
    reply: &CommentReply,
    names: &BTreeMap<PrincipalId, PersonName>,
) -> ArtifactCommentReply {
    ArtifactCommentReply {
        reply_id: reply.id.to_string(),
        author: actor(&reply.author, names),
        text: reply.text.as_str().to_owned(),
        created_at: reply.created_at_ms,
    }
}

pub(super) fn cursor(value: &str) -> Result<u64, ConversationError> {
    value
        .parse::<u64>()
        .ok()
        .filter(|position| *position <= ArtifactCommentLimits::PAST_NEWEST)
        .ok_or(ConversationError::InvalidInput)
}

pub(super) fn comment_id(id: &str) -> Result<CommentId, ConversationError> {
    comment(id)
}

pub(super) async fn replies(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    service: &ConversationService,
    frame_id: &str,
    target: CommentTarget,
    reader: CommentReader,
    (thread, before): (CommentId, u64),
) -> Result<OutgoingMessage, ConversationError> {
    let CommentTarget {
        conversation,
        caller,
        artifact,
        ..
    } = target;
    let ArtifactRepliesView { page, change } = service
        .artifact_replies(conversation, caller, reader, artifact, thread, before)
        .await?;
    let people: Vec<PrincipalId> = page
        .replies
        .iter()
        .filter_map(|reply| PrincipalId::new(&reply.author.person).ok())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let names = registry_names(state, session, people).await;
    Ok(bounded_success(
        frame_id,
        &ArtifactRepliesResult {
            artifact_id: artifact.to_string(),
            comment_id: thread.to_string(),
            replies: page
                .replies
                .iter()
                .map(|reply| wire_reply(reply, &names))
                .collect(),
            earlier: page.earlier.map(|position| position.to_string()),
            change,
        },
    ))
}
