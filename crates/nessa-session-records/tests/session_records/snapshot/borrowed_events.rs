use super::*;
#[test]
fn borrowed_text_and_thought_use_the_same_owned_codec_bytes_and_roundtrip() {
    for (name, chunk) in [
        ("Text", MessageChunk::text("π \"line\\\n")),
        ("Thought", MessageChunk::thought("🙂\t")),
        ("Text", MessageChunk::text("")),
    ] {
        let event = ExecutionEvent::new(
            ExecutionId::new("output").unwrap(),
            ExecutionUpdate::Message(chunk),
        );
        let borrowed = Event::from(&event);
        let bytes = serde_json::to_vec(&borrowed).unwrap();
        let owned: Event = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(serde_json::to_vec(&owned).unwrap(), bytes);
        let ExecutionUpdate::Message(chunk) = event.update() else {
            unreachable!()
        };
        let expected = format!(
            r#"{{"message_id":null,"execution_id":"output","update":{{"{name}":{}}}}}"#,
            serde_json::to_string(chunk.as_str()).unwrap()
        );
        assert_eq!(bytes, expected.as_bytes());
        let decoded = owned
            .decode(
                CancellationContext::AtFact(
                    &nessa_agent_domain::agent_execution::sessions::ExecutionSessionId::new(
                        "remote",
                    )
                    .unwrap(),
                ),
                event.execution_id(),
            )
            .unwrap();
        assert_eq!(decoded, event);
    }
}

fn tool_event() -> ExecutionEvent {
    ExecutionEvent::new(
        ExecutionId::new("output").unwrap(),
        ExecutionUpdate::Tool(
            nessa_agent_domain::agent_execution::tools::ToolCallUpdate::new(
                nessa_agent_domain::agent_execution::tools::ToolCallId::new("tool-1").unwrap(),
                None,
                None,
                None,
                None,
                None,
            ),
        ),
    )
}

fn round_trip(event: &ExecutionEvent) -> (Vec<u8>, ExecutionEvent) {
    let bytes = serde_json::to_vec(&Event::from(event)).unwrap();
    let owned: Event = serde_json::from_slice(&bytes).unwrap();
    let decoded = owned
        .decode(
            CancellationContext::AtFact(
                &nessa_agent_domain::agent_execution::sessions::ExecutionSessionId::new("remote")
                    .unwrap(),
            ),
            event.execution_id(),
        )
        .unwrap();
    (bytes, decoded)
}

#[test]
fn a_tool_event_keeps_the_hooks_choice_it_was_launched_with() {
    for allowed in [false, true] {
        let event = tool_event().with_native_hooks(allowed);
        let (_, decoded) = round_trip(&event);
        assert_eq!(decoded.native_hooks(), Some(allowed));
        assert_eq!(decoded, event);
    }
    let (bytes, decoded) = round_trip(&tool_event());
    assert!(!String::from_utf8(bytes).unwrap().contains("native_hooks"));
    assert_eq!(decoded.native_hooks(), None);
}

#[test]
fn a_tool_event_keeps_the_time_it_was_received() {
    let event = tool_event().with_observed_at_ms(1_700_000_000_123);
    let (bytes, decoded) = round_trip(&event);
    assert!(String::from_utf8(bytes)
        .unwrap()
        .contains(r#""at_ms":1700000000123"#));
    assert_eq!(decoded.observed_at_ms(), Some(1_700_000_000_123));
    assert!(!decoded.session_arrival());
    assert_eq!(decoded, event);
    let arrived = tool_event().stamped_at_arrival(1_700_000_000_123);
    let (bytes, decoded) = round_trip(&arrived);
    let saved = String::from_utf8(bytes).unwrap();
    assert!(saved.contains(r#""at_ms":1700000000123"#));
    assert!(saved.contains(r#""session_arrival":true"#));
    assert!(decoded.session_arrival());
    assert_eq!(decoded, arrived);
    let (bytes, decoded) = round_trip(&tool_event());
    assert!(!String::from_utf8(bytes).unwrap().contains("at_ms"));
    assert_eq!(decoded.observed_at_ms(), None);
}

#[test]
fn a_deadline_and_its_answer_round_trip_and_a_corrupt_deadline_is_skipped() {
    use nessa_agent_domain::agent_execution::permissions::{
        PermissionDecision, PermissionEffect, PermissionId, PermissionOfferPolicy,
        PermissionOption, PermissionOptionId, PermissionOptions, PermissionReviewDeadline,
        PermissionScope, PermissionToolClass, STANDARD_ALLOW_REASON, STANDARD_DENY_REASON,
        STANDARD_STOP_REASON,
    };
    use nessa_agent_domain::agent_execution::tools::{ToolCallId, ToolObservation};
    use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
    use std::time::Duration;

    let deadline = PermissionReviewDeadline::new(
        PermissionToolClass::Other,
        Duration::from_secs(30),
        PermissionEffect::Deny,
        STANDARD_DENY_REASON,
    )
    .unwrap()
    .stopping()
    .promise(1_700_000_030_000)
    .unwrap();
    let options = PermissionOptions::new(
        vec![PermissionOption::new(
            PermissionOptionId::new("cancel").unwrap(),
            "Cancel",
            PermissionDecision::new(PermissionEffect::Deny, PermissionScope::request()),
        )
        .unwrap()],
        &PermissionOfferPolicy::once_only(),
    )
    .unwrap();
    let event = ExecutionEvent::new(
        ExecutionId::new("output").unwrap(),
        ExecutionUpdate::PermissionRequested {
            id: PermissionId::new("permission").unwrap(),
            tool_id: ToolCallId::new("tool").unwrap(),
            observation: ToolObservation::default(),
            input: ToolReviewInput {
                name: "Write".into(),
                arguments_json: "{}".into(),
            },
            options,
            deadline: Some(deadline.clone()),
        },
    );
    let borrowed = Event::from(&event);
    let bytes = serde_json::to_vec(&borrowed).unwrap();
    assert!(bytes.windows(8).any(|window| window == b"deadline"));
    assert!(std::str::from_utf8(&bytes).unwrap().contains("stops_turn"));
    let owned: Event = serde_json::from_slice(&bytes).unwrap();
    let decoded = owned
        .decode(
            CancellationContext::AtFact(
                &nessa_agent_domain::agent_execution::sessions::ExecutionSessionId::new("remote")
                    .unwrap(),
            ),
            event.execution_id(),
        )
        .unwrap();
    let ExecutionUpdate::PermissionRequested {
        deadline: restored, ..
    } = decoded.update()
    else {
        panic!("review");
    };
    let restored = restored
        .as_ref()
        .expect("save and restore keep the deadline");
    assert_eq!(restored.class(), PermissionToolClass::Other);
    assert_eq!(restored.wait(), Duration::from_secs(30));
    assert_eq!(restored.effect(), PermissionEffect::Deny);
    assert_eq!(restored.reason(), STANDARD_STOP_REASON);
    assert!(restored.stops_turn());
    assert_eq!(restored.due_at_ms(), Some(1_700_000_030_000));
    assert!(!restored.armed(), "a restored deadline is not a promise");
    assert!(deadline.armed());
    assert_eq!(decoded, event);

    let answered = ExecutionEvent::new(
        ExecutionId::new("output").unwrap(),
        ExecutionUpdate::DeadlineAnswered {
            id: PermissionId::new("permission").unwrap(),
            effect: PermissionEffect::Deny,
            reason: deadline.recorded_reason(),
        },
    );
    let answered_owned: Event =
        serde_json::from_slice(&serde_json::to_vec(&Event::from(&answered)).unwrap()).unwrap();
    assert_eq!(
        answered_owned
            .decode(
                CancellationContext::AtFact(
                    &nessa_agent_domain::agent_execution::sessions::ExecutionSessionId::new(
                        "remote"
                    )
                    .unwrap(),
                ),
                answered.execution_id(),
            )
            .unwrap(),
        answered
    );

    let blank = SavedDeadline {
        class: SavedClass::ReadOnly,
        wait_ms: 8_000,
        effect: SavedEffect::Allow,
        reason: " ".into(),
        stops_turn: false,
        due_at_ms: None,
    };
    assert!(restore_deadline(blank).is_none());
    let zero = SavedDeadline {
        class: SavedClass::Other,
        wait_ms: 0,
        effect: SavedEffect::Deny,
        reason: STANDARD_DENY_REASON.into(),
        stops_turn: false,
        due_at_ms: None,
    };
    assert!(restore_deadline(zero).is_none());
    let stopping_allow = SavedDeadline {
        class: SavedClass::ReadOnly,
        wait_ms: 8_000,
        effect: SavedEffect::Allow,
        reason: STANDARD_ALLOW_REASON.into(),
        stops_turn: true,
        due_at_ms: Some(1),
    };
    assert!(restore_deadline(stopping_allow).is_none());
    let kept = restore_deadline(saved_deadline(&deadline)).unwrap();
    assert_eq!(kept.reason(), STANDARD_STOP_REASON);
    assert!(!kept.armed());
}
