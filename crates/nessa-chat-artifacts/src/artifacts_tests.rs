use super::*;
use nessa_session_view::view::{ConversationMessage, ConversationMessageStatus, ConversationPart};

fn sample_message(execution_id: &str, parts: Vec<ConversationPart>) -> ConversationMessage {
    ConversationMessage {
        authentication_required: None,
        required_work_failed: None,
        parts,
        starts_at: None,
        steering_offset: None,
        event_count: 0,
        retained_text: 0,
        execution_id: execution_id.into(),
        turn: 1,
        user_text: "hello".into(),
        retried: None,
        resumed_from: None,
        resume_attempt: None,
        retry_owed: None,
        not_sent: None,
        retry_at_ms: None,
        attachments: Vec::new(),
        files: Vec::new(),
        uploads: Vec::new(),
        artifact: None,
        person_words: Vec::new(),
        app: None,
        agent: None,
        plugin: None,
        steering_target: None,
        status: ConversationMessageStatus::Completed,
        error: None,
        usage_limit: None,
        budget_exhausted: None,
        turn_facts: None,
        plan: None,
        press: None,
        answered: None,
        views: Vec::new(),
    }
}

fn sample_part(offset: usize, text: &str) -> ConversationPart {
    ConversationPart {
        message_id: None,
        offset,
        kind: "tool_result".into(),
        text: text.into(),
        tool_id: "tool-1".into(),
        notice_id: String::new(),
        notice_kind: String::new(),
        skipped: None,
        answered: None,
    }
}

fn sample_artifact(id: &str, turn_id: Option<&str>) -> ConversationArtifact {
    ConversationArtifact {
        artifact_id: id.into(),
        version: 1,
        source: ConversationArtifactSource {
            kind: ConversationArtifactSourceKind::Lease,
            lease: Some("lease-1".into()),
            app: None,
        },
        actor: ConversationArtifactActor {
            kind: ConversationArtifactActorKind::Agent,
            person: "p1".into(),
            surface: "desktop".into(),
            person_name: None,
            execution_id: turn_id.map(str::to_owned),
        },
        recorded_at: 1000,
        execution_id: turn_id.map(str::to_owned),
        turn_offset: None,
        name: "report.md".into(),
        title: None,
        digest: "sha256:00".into(),
        mime_type: "text/markdown".into(),
        size: 10,
        comment_id: None,
    }
}

#[test]
fn place_artifacts_sets_turn_offset_from_matching_part_across_steering() {
    let mut steering = sample_message("turn-2", Vec::new());
    steering.steering_target = Some("turn-1".into());
    steering.steering_offset = Some(3);
    let main = sample_message(
        "turn-1",
        vec![
            sample_part(0, "thinking"),
            sample_part(2, r#"{"artifactId":"art-before-steer"}"#),
            sample_part(5, r#"{"artifactId":"art-after-steer"}"#),
        ],
    );
    let mut artifacts = vec![
        sample_artifact("art-before-steer", Some("turn-1")),
        sample_artifact("art-after-steer", Some("turn-1")),
        sample_artifact("art-unmatched", Some("turn-1")),
        sample_artifact("art-person", None),
    ];
    place_artifacts(&[main, steering], &mut artifacts);
    assert_eq!(artifacts[0].turn_offset, Some(2));
    assert_eq!(artifacts[1].turn_offset, Some(5));
    assert_eq!(artifacts[2].turn_offset, None);
    assert_eq!(artifacts[3].turn_offset, None);
}
