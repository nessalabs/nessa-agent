use std::collections::{BTreeMap, BTreeSet};

use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{Artifact, ArtifactVersion};
use nessa_artifacts::domain::{CommentAuthor, CommentAuthorKind, CommentReply, CommentThread};
use nessa_auth::domain::{PersonName, PrincipalId};
use nessa_product_values::shapes::{ArtifactActor, ArtifactActorKind, ConversationArtifact};
use nessa_product_values::shapes::{
    ArtifactAnchor, ArtifactComment, ArtifactCommentReply, ArtifactCommentsResult,
};

use crate::application::{artifact_view, ShownThread};

pub fn people_in<'a>(threads: impl Iterator<Item = &'a CommentThread>) -> Vec<PrincipalId> {
    threads
        .flat_map(|thread| {
            std::iter::once(&thread.author).chain(thread.replies.iter().map(|reply| &reply.author))
        })
        .filter_map(|author| PrincipalId::new(&author.person).ok())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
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
        app: author.app().map(|app| app.as_str().to_owned()),
    }
}

pub fn comments_told(
    artifact: &ArtifactId,
    change: u64,
    threads: Vec<ShownThread>,
    next: Option<String>,
    names: &BTreeMap<PrincipalId, PersonName>,
) -> ArtifactCommentsResult {
    let told = |shown| thread_told(shown, artifact, names);
    ArtifactCommentsResult {
        artifact_id: artifact.to_string(),
        comments: threads.into_iter().map(told).collect(),
        next,
        change,
    }
}

pub fn thread_told(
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
            .map(|reply| reply_told(reply, names))
            .collect(),
        reply_count: thread.reply_count as u64,
        earlier: thread.earlier().map(|position| position.to_string()),
        resolved: thread.resolved,
    }
}

pub fn reply_told(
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

pub fn version_told(
    artifact: &Artifact,
    version: &ArtifactVersion,
) -> Option<ConversationArtifact> {
    let viewed = artifact_view(artifact, version);
    serde_json::to_value(viewed)
        .and_then(serde_json::from_value::<ConversationArtifact>)
        .ok()
}

pub fn artifact_people(artifacts: &[ConversationArtifact]) -> impl Iterator<Item = &str> {
    artifacts
        .iter()
        .filter(|artifact| matches!(artifact.actor.kind, ArtifactActorKind::Person))
        .map(|artifact| artifact.actor.person.as_str())
}

pub fn name_artifacts(
    artifacts: &mut [ConversationArtifact],
    names: &BTreeMap<PrincipalId, PersonName>,
) {
    for artifact in artifacts {
        if !matches!(artifact.actor.kind, ArtifactActorKind::Person) {
            continue;
        }
        artifact.actor.person_name = PrincipalId::new(&artifact.actor.person)
            .ok()
            .and_then(|person| names.get(&person))
            .map(|name| name.as_str().to_owned());
    }
}
