use super::{
    Artifact, ArtifactSource, ArtifactVersion, ConversationArtifact, ConversationArtifactActor,
    ConversationArtifactActorKind, ConversationArtifactSource, ConversationArtifactSourceKind,
};

pub fn artifact_view(artifact: &Artifact, version: &ArtifactVersion) -> ConversationArtifact {
    let execution_id = match &version.source {
        ArtifactSource::Lease { turn, .. } => turn.as_ref().map(|turn| turn.as_str().to_owned()),
        ArtifactSource::Person | ArtifactSource::App { .. } => None,
    };
    let (kind, lease, app, actor) = match &version.source {
        ArtifactSource::Lease { lease, .. } => (
            ConversationArtifactSourceKind::Lease,
            Some(lease.as_str().to_owned()),
            None,
            ConversationArtifactActorKind::Agent,
        ),
        ArtifactSource::Person => (
            ConversationArtifactSourceKind::Person,
            None,
            None,
            ConversationArtifactActorKind::Person,
        ),
        ArtifactSource::App { app } => (
            ConversationArtifactSourceKind::App,
            None,
            Some(app.as_str().to_owned()),
            ConversationArtifactActorKind::Person,
        ),
    };
    ConversationArtifact {
        artifact_id: artifact.id.to_string(),
        version: version.number,
        source: ConversationArtifactSource { kind, lease, app },
        actor: ConversationArtifactActor {
            kind: actor,
            person: version.author.principal_id().into(),
            surface: version.author.surface_id().into(),
            person_name: None,
            execution_id: match actor {
                ConversationArtifactActorKind::Agent => execution_id.clone(),
                ConversationArtifactActorKind::Person => None,
            },
        },
        recorded_at: version.recorded_at_ms,
        execution_id,
        turn_offset: None,
        name: artifact.name.as_str().into(),
        title: artifact.title().map(|title| title.as_str().into()),
        digest: version.file.digest().to_string(),
        mime_type: version.file.media_type().as_str().into(),
        size: version.file.size(),
        comment_id: version.comment.map(|comment| comment.to_string()),
    }
}

pub fn place_artifacts(
    messages: &[nessa_session_view::view::ConversationMessage],
    artifacts: &mut [ConversationArtifact],
) {
    for artifact in artifacts {
        let Some(turn_id) = artifact.execution_id.as_deref() else {
            continue;
        };
        let Some(message) = messages
            .iter()
            .find(|message| message.execution_id == turn_id)
        else {
            continue;
        };
        artifact.turn_offset = message
            .parts
            .iter()
            .rev()
            .find(|part| part.text.contains(&artifact.artifact_id))
            .map(|part| part.offset);
    }
}
