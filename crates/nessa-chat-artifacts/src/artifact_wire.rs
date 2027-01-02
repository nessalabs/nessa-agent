use std::collections::{BTreeMap, BTreeSet};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{Artifact, ArtifactVersion};
use nessa_artifacts::domain::{
    CommentAnchor, CommentAuthor, CommentAuthorKind, CommentReply, CommentThread, CommentValueError,
};
use nessa_auth_ports::domain::{PersonName, PrincipalId};
use nessa_product_values::shapes::{ArtifactActor, ArtifactActorKind, SessionArtifact};
use nessa_product_values::shapes::{
    ArtifactAnchor, ArtifactComment, ArtifactCommentReply, ArtifactsListCommentsResult,
};

use crate::{artifact_view, ShownThread};

pub fn decode_anchor(anchor: &ArtifactAnchor) -> Result<CommentAnchor, CommentValueError> {
    let parsed = CommentAnchor::new(&anchor.quote, &anchor.prefix, &anchor.suffix)?;
    match (&anchor.start_relpos, &anchor.end_relpos) {
        (None, None) => Ok(parsed),
        (Some(start), Some(end)) => {
            let start = STANDARD
                .decode(start)
                .map_err(|_| CommentValueError::RelativePosition)?;
            let end = STANDARD
                .decode(end)
                .map_err(|_| CommentValueError::RelativePosition)?;
            parsed.with_relative_positions(start, end)
        }
        (Some(_), None) | (None, Some(_)) => Err(CommentValueError::RelativePosition),
    }
}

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
        turn_id: author.execution.clone(),
        plugin: author.app().map(|app| app.as_str().to_owned()),
    }
}

pub fn comments_told(
    artifact: &ArtifactId,
    change: u64,
    threads: Vec<ShownThread>,
    next: Option<String>,
    names: &BTreeMap<PrincipalId, PersonName>,
) -> ArtifactsListCommentsResult {
    let told = |shown| thread_told(shown, artifact, names);
    ArtifactsListCommentsResult {
        artifact_id: artifact.to_string(),
        items: threads.into_iter().map(told).collect(),
        next,
        revision: change,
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
        anchor: thread.anchor.as_ref().map(|anchor| {
            let (start_relpos, end_relpos) = match anchor.relative_positions() {
                Some((start, end)) => (Some(STANDARD.encode(start)), Some(STANDARD.encode(end))),
                None => (None, None),
            };
            ArtifactAnchor {
                quote: anchor.quote().to_owned(),
                prefix: anchor.prefix().to_owned(),
                suffix: anchor.suffix().to_owned(),
                start_relpos,
                end_relpos,
            }
        }),
        outdated,
        author: actor(&thread.author, names),
        text: thread.text.as_str().to_owned(),
        created_at_ms: thread.created_at_ms,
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
        created_at_ms: reply.created_at_ms,
    }
}

pub fn version_told(artifact: &Artifact, version: &ArtifactVersion) -> Option<SessionArtifact> {
    let viewed = artifact_view(artifact, version);
    serde_json::to_value(viewed)
        .and_then(serde_json::from_value::<SessionArtifact>)
        .ok()
}

pub fn artifact_people(artifacts: &[SessionArtifact]) -> impl Iterator<Item = &str> {
    artifacts
        .iter()
        .filter(|artifact| matches!(artifact.actor.kind, ArtifactActorKind::Person))
        .map(|artifact| artifact.actor.person.as_str())
}

pub fn name_artifacts(
    artifacts: &mut [SessionArtifact],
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_artifacts::domain::{ArtifactCommentLimits, CommentId, CommentText};

    #[test]
    fn decode_anchor_roundtrips_relpos_and_rejects_malformed_half_paired_or_oversized() {
        let start_bytes = vec![1u8, 2, 3, 4];
        let end_bytes = vec![5u8, 6, 7, 8, 9];
        let wire = ArtifactAnchor {
            quote: "hello".into(),
            prefix: "".into(),
            suffix: " world".into(),
            start_relpos: Some(STANDARD.encode(&start_bytes)),
            end_relpos: Some(STANDARD.encode(&end_bytes)),
        };
        let domain = decode_anchor(&wire).unwrap();
        assert_eq!(
            domain.relative_positions(),
            Some((start_bytes.as_slice(), end_bytes.as_slice()))
        );

        let thread = CommentThread {
            id: CommentId::from_bytes([7; 16]),
            position: 1,
            version: 1,
            anchor: Some(domain),
            author: CommentAuthor {
                kind: CommentAuthorKind::Person,
                person: "alice".into(),
                surface: "desktop".into(),
                execution: None,
            },
            text: CommentText::new("note").unwrap(),
            created_at_ms: 100,
            replies: Vec::new(),
            reply_count: 0,
            resolved: false,
        };
        let told = thread_told(
            ShownThread {
                thread,
                outdated: false,
            },
            &ArtifactId::from_bytes([9; 16]),
            &BTreeMap::new(),
        );
        assert_eq!(
            told.anchor.as_ref().unwrap().start_relpos,
            wire.start_relpos
        );
        assert_eq!(told.anchor.as_ref().unwrap().end_relpos, wire.end_relpos);

        let plain = ArtifactAnchor {
            quote: "hello".into(),
            prefix: "".into(),
            suffix: "".into(),
            start_relpos: None,
            end_relpos: None,
        };
        assert_eq!(decode_anchor(&plain).unwrap().relative_positions(), None);

        for invalid in [
            ArtifactAnchor {
                quote: "hello".into(),
                prefix: "".into(),
                suffix: "".into(),
                start_relpos: Some(STANDARD.encode(&start_bytes)),
                end_relpos: None,
            },
            ArtifactAnchor {
                quote: "hello".into(),
                prefix: "".into(),
                suffix: "".into(),
                start_relpos: None,
                end_relpos: Some(STANDARD.encode(&end_bytes)),
            },
            ArtifactAnchor {
                quote: "hello".into(),
                prefix: "".into(),
                suffix: "".into(),
                start_relpos: Some("!!!not-base64!!!".into()),
                end_relpos: Some(STANDARD.encode(&end_bytes)),
            },
            ArtifactAnchor {
                quote: "hello".into(),
                prefix: "".into(),
                suffix: "".into(),
                start_relpos: Some(STANDARD.encode(vec![
                    0u8;
                    ArtifactCommentLimits::MAX_RELPOS_BYTES
                        + 1
                ])),
                end_relpos: Some(STANDARD.encode(&end_bytes)),
            },
        ] {
            assert_eq!(
                decode_anchor(&invalid),
                Err(CommentValueError::RelativePosition)
            );
        }
    }
}
