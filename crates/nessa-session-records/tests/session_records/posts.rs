use super::*;
use crate::snapshot::{
    checkpoint::{history_fixture, Snapshot, SnapshotRef},
    decode::preflight_checkpoint,
    semantic::{decode_batch, encode_batch},
};
use nessa_agent_domain::agent_execution::executions::{
    InvocationKind, InvocationStage, SchedulingCause,
};
use nessa_agent_ports::agent_execution::sessions::{
    posts::{admit_saved, last_since, may_show_only_posts, next},
    InvocationSchedulingEvent, PostRecordError, ProviderContext, SessionChange, SessionSnapshot,
};

fn text(value: &str) -> PostText {
    PostText::new(value).unwrap()
}

fn post(turn: usize, value: &str) -> PostRecord {
    PostRecord {
        turn: ExecutionId::new(format!("input-{turn}")).unwrap(),
        after_events: 0,
        after_message: None,
        text: text(value),
    }
}

fn posts_only(turns: usize, posts: Vec<PostRecord>) -> SessionSnapshot {
    let mut snapshot = history_fixture(turns);
    snapshot.posts = Some(posts);
    snapshot
}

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

fn send_into(snapshot: &mut SessionSnapshot, message: usize, turn: ExecutionId) {
    let steered = &mut snapshot.invocations[message];
    steered.target_event_offset = Some(0);
    steered.scheduling.push(InvocationSchedulingEvent {
        kind: InvocationKind::Steering,
        target: Some(turn),
        before: None,
        stage: InvocationStage::Queued,
        cause: SchedulingCause::Submitted,
        actor: None,
        steering_failure: None,
        at_ms: None,
    });
}

#[test]
fn a_post_and_the_setting_round_trip_through_the_semantic_stream() {
    let changes = vec![
        SessionChange::PostsOnly,
        SessionChange::Post(post(0, "Done.")),
        SessionChange::Post(PostRecord {
            after_message: Some(post(1, "a").turn),
            ..post(0, "Again.")
        }),
    ];
    let encoded = encode_batch(&changes).unwrap();
    assert_eq!(
        decode_batch(&encoded, &ProviderContext::Absent).unwrap(),
        changes
    );
}

#[test]
fn a_checkpoint_says_whether_only_posts_show_and_keeps_them() {
    let everything = history_fixture(1);
    assert!(!checkpoint(&everything).contains("posts"));
    assert_eq!(decode(&checkpoint(&everything)).unwrap().posts, None);
    for snapshot in [
        posts_only(1, Vec::new()),
        posts_only(2, vec![post(0, "a"), post(1, "b"), post(1, "c")]),
    ] {
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
    }
}

#[test]
fn saved_posts_that_break_the_rules_are_corrupt() {
    let late = PostRecord {
        after_events: 1,
        ..post(0, "a")
    };
    let stray = PostRecord {
        after_message: Some(post(9, "a").turn),
        ..post(0, "a")
    };
    for posts in [
        vec![post(9, "a")],
        vec![late],
        vec![stray],
        (0..=PostRecord::MAX_PER_TURN)
            .map(|at| post(0, &at.to_string()))
            .collect(),
    ] {
        assert!(matches!(
            decode(&checkpoint(&posts_only(1, posts))),
            Err(StorageError::Corrupt(_))
        ));
    }
    let wire = serde_json::to_value(WirePost::from(&post(0, "a"))).unwrap();
    for (key, value) in [
        ("turn", serde_json::json!("")),
        ("text", serde_json::json!(" ")),
        (
            "text",
            serde_json::json!("x".repeat(PostText::MAX_BYTES + 1)),
        ),
        ("after_events", serde_json::json!(-1)),
        ("after_message", serde_json::json!("")),
        ("extra", serde_json::json!(1)),
    ] {
        let mut changed = wire.clone();
        changed[key] = value;
        let batch = serde_json::json!({
            "schemaVersion": StorageError::SCHEMA_VERSION,
            "changes": [{ "Post": changed }]
        })
        .to_string();
        assert!(
            decode_batch(batch.as_bytes(), &ProviderContext::Absent).is_err(),
            "{key}"
        );
    }
}

#[test]
fn a_post_is_added_once_within_its_turns_room() {
    let mut snapshot = posts_only(2, Vec::new());
    let add = |snapshot: &mut SessionSnapshot, turn: usize, value: &str| {
        let made = next(snapshot, snapshot.invocations.get(turn), text(value))?;
        if let Some(record) = &made {
            admit_saved(snapshot, snapshot.invocations.get(turn), record).unwrap();
            snapshot.posts.as_mut().unwrap().push(record.clone());
        }
        Ok::<_, PostRecordError>(made.is_some())
    };
    assert!(add(&mut snapshot, 0, "a").unwrap());
    assert!(!add(&mut snapshot, 0, "a").unwrap());
    assert!(add(&mut snapshot, 1, "a").unwrap());
    assert!(!add(&mut snapshot, 0, "a").unwrap());
    for at in 1..PostRecord::MAX_PER_TURN {
        assert!(add(&mut snapshot, 0, &at.to_string()).unwrap());
    }
    assert!(matches!(
        add(&mut snapshot, 0, "one more"),
        Err(PostRecordError::TooMany)
    ));
    assert!(add(&mut snapshot, 1, "b").unwrap());
    assert!(matches!(
        add(&mut snapshot, 5, "a"),
        Err(PostRecordError::UnknownTurn)
    ));
}

#[test]
fn the_same_words_after_a_message_sent_into_the_turn_are_another_post() {
    let mut snapshot = posts_only(2, vec![post(0, "Done.")]);
    let into = snapshot.invocations[0].request.execution_id.clone();
    let again = |snapshot: &SessionSnapshot| {
        next(snapshot, snapshot.invocations.first(), text("Done.")).unwrap()
    };
    assert_eq!(again(&snapshot), None);
    send_into(&mut snapshot, 1, into);
    let made = again(&snapshot).unwrap();
    admit_saved(&snapshot, snapshot.invocations.first(), &made).unwrap();
    assert_eq!(made.after_message, Some(post(1, "a").turn));
    snapshot.posts.as_mut().unwrap().push(made);
    assert_eq!(again(&snapshot), None);
}

#[test]
fn a_message_finds_the_newest_post_made_since_in_its_turn() {
    let id = |turn: usize| post(turn, "a").turn;
    let after = |turn: usize, message: usize, value: &str| PostRecord {
        after_message: Some(id(message)),
        ..post(turn, value)
    };
    let mut snapshot = posts_only(5, vec![post(0, "first")]);
    send_into(&mut snapshot, 1, id(0));
    send_into(&mut snapshot, 2, id(0));
    send_into(&mut snapshot, 4, id(3));
    let since = |snapshot: &SessionSnapshot, message: usize| {
        last_since(snapshot, &id(message)).map(|post| post.text.as_str().to_owned())
    };
    assert_eq!(since(&snapshot, 0).as_deref(), Some("first"));
    assert_eq!(since(&snapshot, 1), None);
    let posts = snapshot.posts.as_mut().unwrap();
    posts.extend([after(0, 1, "second"), after(3, 4, "other turn")]);
    assert_eq!(since(&snapshot, 1).as_deref(), Some("second"));
    assert_eq!(since(&snapshot, 2), None);
    snapshot.posts.as_mut().unwrap().push(after(0, 2, "third"));
    for message in 0..=2 {
        assert_eq!(since(&snapshot, message).as_deref(), Some("third"));
    }
    assert_eq!(since(&snapshot, 4).as_deref(), Some("other turn"));
    assert_eq!(since(&snapshot, 9), None);
}

#[test]
fn only_a_conversation_with_no_turn_can_be_set_to_show_only_posts() {
    assert!(may_show_only_posts(&history_fixture(0)));
    assert!(!may_show_only_posts(&history_fixture(1)));
    assert!(!may_show_only_posts(&posts_only(0, Vec::new())));
    assert!(matches!(
        next(&history_fixture(1), None, text("a")),
        Err(PostRecordError::ShowsEverything)
    ));
}

#[test]
fn a_posts_message_counts_toward_what_a_snapshot_holds() {
    let mut snapshot = posts_only(2, vec![post(0, "Done.")]);
    let before = snapshot.retained_bytes();
    let message = post(1, "a").turn;
    snapshot.posts.as_mut().unwrap()[0].after_message = Some(message.clone());
    assert_eq!(snapshot.retained_bytes() - before, message.as_str().len());
}
