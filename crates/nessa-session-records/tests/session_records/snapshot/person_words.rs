use super::*;
use crate::snapshot::{
    checkpoint::{history_fixture, Snapshot, SnapshotRef},
    decode::preflight_checkpoint,
};
use nessa_agent_domain::agent_execution::executions::{AgentSource, Initiation as TurnInitiation};
use nessa_agent_ports::agent_execution::sessions::{validation, SessionSnapshot};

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
    let snapshot = serde_json::from_str::<Snapshot>(text)
        .map_err(corrupt)?
        .decode()?;
    validation::validate(&snapshot)?;
    Ok(snapshot)
}

fn passed_on(turn: &str, text: &str) -> PersonWords {
    PersonWords::new(
        ExecutionId::new(turn).unwrap(),
        PromptText::new(text).unwrap(),
    )
    .unwrap()
}

fn carrying(by_agent: bool, words: Vec<PersonWords>) -> SessionSnapshot {
    let mut snapshot = history_fixture(1);
    let record = &mut snapshot.invocations[0];
    record.request.user_message = UserMessage::text_only(PromptText::new("over to you").unwrap());
    if by_agent {
        let source = AgentSource::new(
            "00000000-0000-4000-8000-000000000009",
            ExecutionId::new("lead-turn").unwrap(),
        )
        .unwrap();
        record.initiation = TurnInitiation::agent(source.clone());
        record.request.user_message = record
            .request
            .user_message
            .clone()
            .sent_by(MessageSender::Agent(source));
    }
    record.request.user_message = record
        .request
        .user_message
        .clone()
        .passing_on(words)
        .unwrap();
    snapshot
}

#[test]
fn spec_words_004_an_agents_message_keeps_the_persons_words_it_passes_on() {
    assert!(!checkpoint(&carrying(true, Vec::new())).contains("user_person_words"));
    let snapshot = carrying(
        true,
        vec![
            passed_on("turn-1", " Keep the old names.\n"),
            passed_on("turn-2", &"w".repeat(PersonWords::MAX_TEXT_BYTES - 64)),
        ],
    );
    assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
}

#[test]
fn spec_words_003_saved_words_no_agent_could_have_passed_on_are_corrupt() {
    let by_person = carrying(false, vec![passed_on("turn-1", "mine")]);
    assert!(matches!(
        decode(&checkpoint(&by_person)),
        Err(StorageError::Corrupt(_))
    ));
    let text = checkpoint(&carrying(true, vec![passed_on("turn-1", "mine")]));
    let saved = r#"{"turn":"turn-1","text":"mine"}"#;
    assert_eq!(text.matches(saved).count(), 1);
    let long = "w".repeat(PersonWords::MAX_TEXT_BYTES + 1);
    for to in [
        r#"{"turn":"","text":"mine"}"#.to_owned(),
        r#"{"turn":"turn-1","text":""}"#.to_owned(),
        r#"{"turn":"turn-1","text":"mine","extra":1}"#.to_owned(),
        r#"{"turn":"turn-1"}"#.to_owned(),
        format!(r#"{{"turn":"turn-1","text":"{long}"}}"#),
        [saved; UserMessage::MAX_PERSON_WORDS + 1].join(","),
    ] {
        assert!(
            matches!(
                decode(&text.replacen(saved, &to, 1)),
                Err(StorageError::Corrupt(_))
            ),
            "{}",
            &to[..to.len().min(80)]
        );
    }
}
