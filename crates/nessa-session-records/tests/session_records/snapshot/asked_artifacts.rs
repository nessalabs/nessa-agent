use super::*;
use crate::snapshot::{
    checkpoint::{history_fixture, Snapshot, SnapshotRef},
    decode::preflight_checkpoint,
};
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;

fn checkpoint(snapshot: &SessionSnapshot) -> String {
    serde_json::to_string(&SnapshotRef(snapshot)).unwrap()
}

fn decode(text: &str) -> Result<SessionSnapshot, StorageError> {
    preflight_checkpoint(
        format!(
            r#"{{"schemaVersion":{},"snapshot":{text}}}"#,
            StorageError::SCHEMA_VERSION,
        )
        .as_bytes(),
    )?;
    serde_json::from_str::<Snapshot>(text)
        .map_err(corrupt)?
        .decode()
}

fn asking(ask: ArtifactAsk) -> SessionSnapshot {
    let mut snapshot = history_fixture(1);
    let request = &mut snapshot.invocations[0].request;
    request.user_message = request.user_message.clone().asking(Some(ask));
    snapshot
}

#[test]
fn a_turn_keeps_the_artifact_it_asked_about_and_only_that() {
    let plain = history_fixture(1);
    assert!(!checkpoint(&plain).contains("user_artifact"));
    let ask = ArtifactAsk::new(
        "0123456789abcdef0123456789abcdef",
        4,
        Some("One."),
        Some("fedcba9876543210fedcba9876543210"),
    )
    .unwrap();
    let snapshot = asking(ask.clone());
    let decoded = decode(&checkpoint(&snapshot)).unwrap();
    assert_eq!(decoded, snapshot);
    assert_eq!(
        decoded.invocations[0].request.user_message.artifact(),
        Some(&ask)
    );
    assert_eq!(
        decoded.invocations[0].request.user_message.artifact_shown(),
        None
    );
}

#[test]
fn a_saved_ask_the_domain_would_refuse_is_corrupt() {
    let text = checkpoint(&asking(
        ArtifactAsk::new("0123456789abcdef0123456789abcdef", 1, None, None).unwrap(),
    ));
    let saved = r#""artifact":"0123456789abcdef0123456789abcdef","version":1"#;
    assert_eq!(text.matches(saved).count(), 1);
    for to in [
        r#""artifact":"0123456789abcdef0123456789abcdef","version":0"#,
        r#""artifact":"0123456789ABCDEF0123456789abcdef","version":1"#,
        r#""artifact":"0123456789abcdef0123456789abcdef","version":1,"quote":"""#,
        r#""artifact":"0123456789abcdef0123456789abcdef","version":1,"extra":1"#,
    ] {
        let from = saved;
        assert!(
            matches!(
                decode(&text.replacen(from, to, 1)),
                Err(StorageError::Corrupt(_))
            ),
            "{to}"
        );
    }
}
