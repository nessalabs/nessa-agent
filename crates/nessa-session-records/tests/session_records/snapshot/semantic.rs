use super::*;
use nessa_agent_domain::agent_execution::{
    executions::{GrantInitiator, Initiation, MessageChunk, MessageId},
    permissions::{
        RefusalOutcome, ReviewDecline, ReviewDeclineId, ReviewDeclineReason, ReviewDeclineStage,
    },
    prompts::{
        AppModelContext, ImageReference, McpAppSource, MessageSender, PromptText, UserMessage,
    },
    tools::{McpTool, ToolCallId},
};
use nessa_agent_domain::common::value_objects::{ImageMediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::queued_turn;
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionEvent, ExecutionRequest, ExecutionUpdate, SubmissionMode},
    permissions::{ActionContext, ApprovalRuleReference, DeclinedReview},
    providers::ProviderIdentity,
    sessions::{InvocationRecord, SubmissionAcknowledgement},
};

fn encode_one(change: &SessionChange) -> Result<Vec<u8>, StorageError> {
    encode_batch(std::slice::from_ref(change))
}
fn decode_one(bytes: &[u8], context: &ProviderContext) -> Result<SessionChange, StorageError> {
    let mut changes = decode_batch(bytes, context)?;
    assert_eq!(
        changes.len(),
        1,
        "single-unit fixture must contain one change"
    );
    Ok(changes.remove(0))
}

#[test]
fn admission_round_trip_reuses_the_existing_metadata_mapping() {
    let id = ExecutionId::new("one").unwrap();
    let record = queued_turn::waiting(InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: id,
            user_message: UserMessage::text_only(PromptText::new("hello").unwrap()),
            estimated_input_tokens: 7,
            reserved_output_tokens: 8,
        },
        actor: ActionContext::new("user", "phone", "send").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: Vec::new(),
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    });
    let change = SessionChange::InputAccepted(Box::new(record.clone()));
    let bytes = encode_one(&change).unwrap();
    let decoded = decode_one(&bytes, &ProviderContext::Absent).unwrap();
    assert!(matches!(decoded, SessionChange::InputAccepted(next) if *next == record));
}

#[test]
fn observation_requires_the_recorded_provider_context() {
    let id = ExecutionId::new("one").unwrap();
    let event = ExecutionEvent::new(id, ExecutionUpdate::Message(MessageChunk::text("chunk")));
    let bytes = encode_one(&SessionChange::ProviderObservation(event.clone())).unwrap();
    assert!(matches!(
        decode_one(&bytes, &ProviderContext::Absent),
        Err(StorageError::Corrupt(_))
    ));
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    assert!(matches!(
        decode_one(&bytes, &context).unwrap(),
        SessionChange::ProviderObservation(next) if next == event
    ));
}

#[test]
fn a_tool_observation_keeps_its_mcp_identity_and_structured_result_through_storage() {
    use nessa_agent_domain::agent_execution::tools::{
        McpCallArguments, McpTool, ToolCallId, ToolCallUpdate, ToolContent,
        MAX_MCP_ARGUMENTS_BYTES, MAX_MCP_NAME_BYTES,
    };
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    let tool = |update| {
        ExecutionEvent::new(
            ExecutionId::new("one").unwrap(),
            ExecutionUpdate::Tool(update),
        )
    };
    let round_trip = |event: &ExecutionEvent| {
        let bytes = encode_one(&SessionChange::ProviderObservation(event.clone())).unwrap();
        let decoded = decode_one(&bytes, &context).unwrap();
        assert!(matches!(decoded, SessionChange::ProviderObservation(next) if next == *event));
        String::from_utf8(bytes).unwrap()
    };
    let bare = || ToolCallUpdate::new(ToolCallId::new("t").unwrap(), None, None, None, None, None);
    let named = tool(
        bare()
            .with_content(vec![
                ToolContent::text("rows: 2"),
                ToolContent::structured(r#"{"rows":2}"#).unwrap(),
            ])
            .with_mcp_tool(McpTool::new("charts", "show").unwrap()),
    );
    let text = round_trip(&named);
    assert!(!round_trip(&tool(bare())).contains("mcp_tool"));
    let with_arguments =
        tool(bare().with_mcp_arguments(McpCallArguments::new(r#"{"city":"Oslo"}"#).unwrap()));
    let arguments_text = round_trip(&with_arguments);
    assert!(arguments_text.contains(r#""mcp_arguments":"{\"city\":\"Oslo\"}""#));
    assert!(!round_trip(&tool(bare())).contains("mcp_arguments"));
    let over = arguments_text.replacen("Oslo", &"x".repeat(MAX_MCP_ARGUMENTS_BYTES), 1);
    assert_ne!(over, arguments_text);
    assert!(
        decode_one(over.as_bytes(), &context)
            .unwrap_err()
            .to_string()
            .contains("exceeds decoded string limit"),
        "{over}"
    );
    let not_an_object = arguments_text.replacen(r#"{\"city\":\"Oslo\"}"#, "[1]", 1);
    assert!(
        decode_one(not_an_object.as_bytes(), &context)
            .unwrap_err()
            .to_string()
            .contains("InvalidMcpCallArguments"),
        "{not_an_object}"
    );
    let subagent = ExecutionEvent::new(
        ExecutionId::new("one").unwrap(),
        ExecutionUpdate::SubagentTool {
            parent_id: ToolCallId::new("parent").unwrap(),
            update: bare(),
        },
    );
    let subagent_text = round_trip(&subagent);
    assert!(subagent_text.contains(r#""parent_id":"parent""#));
    let self_parent = subagent_text.replacen(r#""parent_id":"parent""#, r#""parent_id":"t""#, 1);
    assert!(decode_one(self_parent.as_bytes(), &context).is_err());
    let oversized_parent = subagent_text.replacen(
        r#""parent_id":"parent""#,
        &format!(r#""parent_id":"{}""#, "p".repeat(257)),
        1,
    );
    assert!(decode_one(oversized_parent.as_bytes(), &context).is_err());
    for (to, refusal) in [
        (r#""server":"two words""#.to_owned(), "InvalidMcpToolName"),
        (
            format!(r#""server":"{}""#, "s".repeat(MAX_MCP_NAME_BYTES + 1)),
            "exceeds decoded string limit",
        ),
        (
            r#""server":"charts","ui":"x""#.to_owned(),
            "unknown field for its schema",
        ),
    ] {
        let corrupt = text.replacen(r#""server":"charts""#, &to, 1);
        assert_ne!(corrupt, text);
        match decode_one(corrupt.as_bytes(), &context) {
            Err(StorageError::Corrupt(message)) => {
                assert!(message.contains(refusal), "{to}: {message}")
            }
            other => panic!("{to}: {other:?}"),
        }
    }
    let not_json = text.replacen(r#"{\"rows\":2}"#, "not json", 1);
    assert_ne!(not_json, text);
    match decode_one(not_json.as_bytes(), &context) {
        Err(StorageError::Corrupt(message)) => {
            assert!(message.contains("InvalidStructuredResult"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    let oversize = text.replacen(
        r#"{\"rows\":2}"#,
        &"a".repeat(nessa_agent_domain::agent_execution::tools::MAX_STRUCTURED_RESULT_BYTES + 1),
        1,
    );
    assert_ne!(oversize, text);
    match decode_one(oversize.as_bytes(), &context) {
        Err(StorageError::Corrupt(message)) => {
            assert!(
                message.contains("exceeds decoded string limit"),
                "{message}"
            )
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn semantic_observation_refuses_an_empty_message_identity() {
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    let event = ExecutionEvent::new(
        ExecutionId::new("one").unwrap(),
        ExecutionUpdate::Message(
            MessageChunk::text("chunk").with_message_id(MessageId::new("valid").unwrap()),
        ),
    );
    let bytes = encode_one(&SessionChange::ProviderObservation(event)).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["changes"][0]["ProviderObservation"]["message_id"] = "".into();
    assert!(matches!(
        decode_one(&serde_json::to_vec(&value).unwrap(), &context),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn semantic_admission_restores_image_references_through_domain_rules() {
    let id = ExecutionId::new("one").unwrap();
    let image =
        ImageReference::new(Sha256Digest::from_bytes([1; 32]), ImageMediaType::Png, 1).unwrap();
    let record = queued_turn::waiting(InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: id,
            user_message: UserMessage::new(None, vec![image], Vec::new(), Vec::new()).unwrap(),
            estimated_input_tokens: 7,
            reserved_output_tokens: 8,
        },
        actor: ActionContext::new("user", "phone", "send").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: Vec::new(),
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    });
    let bytes = encode_one(&SessionChange::InputAccepted(Box::new(record.clone()))).unwrap();
    assert!(matches!(
        decode_one(&bytes, &ProviderContext::Absent).unwrap(),
        SessionChange::InputAccepted(next) if *next == record
    ));
    let valid: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for (field, replacement) in [
        ("digest", serde_json::Value::from("sha256:00")),
        (
            "digest",
            serde_json::Value::from(format!("sha256:{}", "AB".repeat(32))),
        ),
        ("media_type", serde_json::Value::from("image/svg+xml")),
        ("size", serde_json::Value::from(0)),
    ] {
        let mut invalid = valid.clone();
        invalid["changes"][0]["InputAccepted"]["metadata"]["user_images"][0][field] = replacement;
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&invalid).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{field}"
        );
    }
}

#[test]
fn stored_file_input_roundtrips_without_a_placement_path_and_rejects_corrupt_names() {
    use nessa_agent_domain::agent_execution::prompts::UploadedFileReference;
    use nessa_agent_domain::common::value_objects::MediaType;
    let file = UploadedFileReference::new(
        Sha256Digest::from_bytes([4; 32]),
        MediaType::parse("application/pdf").unwrap(),
        12,
        "report.pdf".into(),
    )
    .unwrap();
    let record = InvocationRecord {
        target_event_offset: None,
        resumed_from: None,
        decline: None,
        cancellation_delivery: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: ExecutionId::new("file-turn").unwrap(),
            user_message: UserMessage::new(None, vec![], vec![], vec![file]).unwrap(),
            estimated_input_tokens: 7,
            reserved_output_tokens: 8,
        },
        actor: ActionContext::new("user", "phone", "send").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: vec![],
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: vec![],
        scheduling: vec![],
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    };
    let bytes = encode_one(&SessionChange::InputAccepted(Box::new(record.clone()))).unwrap();
    assert!(
        matches!(decode_one(&bytes, &ProviderContext::Absent).unwrap(), SessionChange::InputAccepted(next) if *next == record)
    );
    let mut stopped = record.clone();
    stopped.stop_asked = Some(
        nessa_agent_ports::agent_execution::sessions::InvocationCancellationEvent {
            cause: nessa_agent_domain::agent_execution::executions::SchedulingCause::TurnStopped,
            actor: None,
        },
    );
    let asked = encode_one(&SessionChange::InputAccepted(Box::new(stopped.clone()))).unwrap();
    assert!(
        matches!(decode_one(&asked, &ProviderContext::Absent).unwrap(), SessionChange::InputAccepted(next) if *next == stopped)
    );
    let original: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let upload = &original["changes"][0]["InputAccepted"]["metadata"]["user_uploads"][0];
    assert_eq!(upload["name"], "report.pdf");
    assert!(upload.get("path").is_none());
    for (field, invalid) in [
        ("name", serde_json::json!("../escape")),
        ("size", serde_json::json!(0)),
        ("digest", serde_json::json!("sha256:00")),
        ("media_type", serde_json::json!("PDF")),
    ] {
        let mut changed = original.clone();
        changed["changes"][0]["InputAccepted"]["metadata"]["user_uploads"][0][field] = invalid;
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&changed).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{field}"
        );
    }
}

#[test]
fn semantic_admission_restores_who_started_the_turn() {
    let record = |initiation| InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: ExecutionId::new("one").unwrap(),
            user_message: UserMessage::text_only(PromptText::new("hello").unwrap()),
            estimated_input_tokens: 7,
            reserved_output_tokens: 8,
        },
        actor: ActionContext::new("user", "phone", "send").unwrap(),
        initiation,
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: Vec::new(),
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    };
    let saved = |record: &InvocationRecord| {
        let bytes = encode_one(&SessionChange::InputAccepted(Box::new(record.clone()))).unwrap();
        assert!(matches!(
            decode_one(&bytes, &ProviderContext::Absent).unwrap(),
            SessionChange::InputAccepted(next) if *next == *record
        ));
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
    };
    let owner = saved(&record(Initiation::owner()));
    assert_eq!(
        owner["changes"][0]["InputAccepted"]["metadata"]["initiation"],
        serde_json::json!({"initiator": "Owner", "tools": "NotChecked"})
    );
    let grant = saved(&record(Initiation::grant(
        GrantInitiator::new("grant-1", 4).unwrap(),
    )));
    assert_eq!(
        grant["changes"][0]["InputAccepted"]["metadata"]["initiation"],
        serde_json::json!({
            "initiator": {"Grant": {"grant": "grant-1", "policy_revision": 4}},
            "tools": "NotChecked"
        })
    );
    let checked = saved(&record(Initiation::checked_grant(
        GrantInitiator::new("grant-1", 4).unwrap(),
    )));
    assert_eq!(
        checked["changes"][0]["InputAccepted"]["metadata"]["initiation"],
        serde_json::json!({
            "initiator": {"Grant": {"grant": "grant-1", "policy_revision": 4}},
            "tools": "Checked"
        })
    );
    let shared = saved(&record(Initiation::shared(
        nessa_agent_domain::agent_execution::executions::SharedInitiator::new("kai").unwrap(),
    )));
    assert_eq!(
        shared["changes"][0]["InputAccepted"]["metadata"]["initiation"],
        serde_json::json!({
            "initiator": {"Shared": {"person": "kai"}},
            "tools": "Checked"
        })
    );
    let grant = |grant: serde_json::Value| {
        serde_json::json!({
            "initiator": {"Grant": {"grant": grant, "policy_revision": 4}},
            "tools": "NotChecked"
        })
    };
    let invalid = [
        Some(grant(" ".into())),
        Some(grant(
            "x".repeat(GrantInitiator::MAX_GRANT_BYTES + 1).into(),
        )),
        Some(serde_json::json!({"initiator": "Guest", "tools": "NotChecked"})),
        Some(serde_json::json!({"initiator": "Owner", "tools": "Checked"})),
        Some(serde_json::json!({"initiator": "Owner", "tools": "Unchecked"})),
        Some(serde_json::json!({"initiator": "Owner"})),
        Some(serde_json::json!({"initiator": "Owner", "tools": "NotChecked", "by": 1})),
        Some(serde_json::json!({
            "initiator": {"Grant": {"grant": "g", "role": "Drive", "policy_revision": 4}},
            "tools": "NotChecked"
        })),
        Some(serde_json::json!({
            "initiator": {"Grant": {"grant": "g", "policy_revision": -1}},
            "tools": "NotChecked"
        })),
        Some(serde_json::json!({
            "initiator": {
                "Grant": {"grant": "g", "policy_revision": 1, "more": 1}
            },
            "tools": "NotChecked"
        })),
        None,
    ];
    for replacement in invalid {
        let mut changed = owner.clone();
        let metadata = changed["changes"][0]["InputAccepted"]["metadata"]
            .as_object_mut()
            .unwrap();
        match &replacement {
            Some(value) => {
                metadata.insert("initiation".into(), value.clone());
            }
            None => {
                metadata.remove("initiation");
            }
        }
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&changed).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{replacement:?}"
        );
    }
}

#[test]
fn semantic_admission_restores_who_wrote_it_and_what_apps_gave_with_it() {
    let app = |tool_id: &str| {
        McpAppSource::new(
            ExecutionId::new("turn-0").unwrap(),
            ToolCallId::new(tool_id).unwrap(),
            McpTool::new("charts", "plot").unwrap(),
        )
        .unwrap()
    };
    let message = UserMessage::text_only(PromptText::new("plot May").unwrap())
        .sent_by(MessageSender::App(app("call-1")))
        .with_app_model_context(vec![
            AppModelContext::new(app("call-1"), "update-1", Some("zoomed".into()), None)
                .unwrap()
                .unwrap(),
            AppModelContext::new(
                app("call-2"),
                "update-1",
                None,
                Some(r#"{"month":5}"#.into()),
            )
            .unwrap()
            .unwrap(),
        ])
        .unwrap();
    let record = queued_turn::waiting(InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: ExecutionId::new("one").unwrap(),
            user_message: message,
            estimated_input_tokens: 7,
            reserved_output_tokens: 8,
        },
        actor: ActionContext::new("user", "phone", "send").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: Vec::new(),
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    });
    let bytes = encode_one(&SessionChange::InputAccepted(Box::new(record.clone()))).unwrap();
    assert!(matches!(
        decode_one(&bytes, &ProviderContext::Absent).unwrap(),
        SessionChange::InputAccepted(next) if *next == record
    ));
    let valid: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for (path, replacement) in [
        (
            &["user_app", "server"][..],
            serde_json::Value::from("two words"),
        ),
        (&["user_app", "tool_id"][..], serde_json::Value::from(" ")),
        (&["user_app", "extra"][..], serde_json::Value::from("x")),
        (
            &["user_app_model_context", "1", "structured_content"][..],
            "[5]".into(),
        ),
        (
            &["user_app_model_context", "0", "text"][..],
            serde_json::Value::Null,
        ),
        (&["user_app_model_context", "1", "text"][..], "".into()),
        (&["user_app_model_context", "0", "update"][..], " ".into()),
        (
            &["user_app_model_context", "0", "text"][..],
            "x".repeat(AppModelContext::MAX_BYTES + 1).into(),
        ),
    ] {
        let mut invalid = valid.clone();
        let mut at = &mut invalid["changes"][0]["InputAccepted"]["metadata"];
        for key in path {
            at = match key.parse::<usize>() {
                Ok(index) => &mut at[index],
                Err(_) => &mut at[*key],
            };
        }
        *at = replacement;
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&invalid).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{path:?}"
        );
    }
    let mut five = valid.clone();
    let contexts = five["changes"][0]["InputAccepted"]["metadata"]["user_app_model_context"]
        .as_array_mut()
        .unwrap();
    let first = contexts[0].clone();
    contexts.extend([first.clone(), first.clone(), first]);
    assert!(matches!(
        decode_one(
            &serde_json::to_vec(&five).unwrap(),
            &ProviderContext::Absent
        ),
        Err(StorageError::Corrupt(message))
            if message.contains("journal collection exceeds decoding limit")
    ));
    for part in ["text", "structured_content"] {
        let mut partial = valid.clone();
        partial["changes"][0]["InputAccepted"]["metadata"]["user_app_model_context"][1]
            .as_object_mut()
            .unwrap()
            .remove(part);
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&partial).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{part}"
        );
    }
    for field in ["user_app", "user_internal", "user_app_model_context"] {
        let mut older = valid.clone();
        older["changes"][0]["InputAccepted"]["metadata"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&older).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{field}"
        );
    }
    let mut ambiguous = valid.clone();
    ambiguous["changes"][0]["InputAccepted"]["metadata"]["user_internal"] = true.into();
    assert!(matches!(
        decode_one(
            &serde_json::to_vec(&ambiguous).unwrap(),
            &ProviderContext::Absent
        ),
        Err(StorageError::Corrupt(_))
    ));
    let mut internal = record.clone();
    internal.request.user_message =
        UserMessage::text_only(PromptText::new("actual task output").unwrap())
            .sent_by(MessageSender::Internal);
    let bytes = encode_one(&SessionChange::InputAccepted(Box::new(internal.clone()))).unwrap();
    assert!(
        matches!(decode_one(&bytes, &ProviderContext::Absent).unwrap(), SessionChange::InputAccepted(next) if *next == internal)
    );
    let source = nessa_agent_domain::agent_execution::executions::AgentSource::new(
        "8b547a4b-6974-49a4-b878-d13a9c031f16",
        ExecutionId::new("source-turn").unwrap(),
    )
    .unwrap();
    let mut agent = record.clone();
    agent.initiation = Initiation::agent(source.clone());
    agent.request.user_message = UserMessage::text_only(PromptText::new("agent words").unwrap())
        .sent_by(MessageSender::Agent(source));
    let bytes = encode_one(&SessionChange::InputAccepted(Box::new(agent.clone()))).unwrap();
    assert!(
        matches!(decode_one(&bytes, &ProviderContext::Absent).unwrap(), SessionChange::InputAccepted(next) if *next == agent)
    );
    let valid_agent: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for field in ["user_internal", "user_app"] {
        let mut ambiguous = valid_agent.clone();
        ambiguous["changes"][0]["InputAccepted"]["metadata"][field] = match field {
            "user_internal" => true.into(),
            _ => valid["changes"][0]["InputAccepted"]["metadata"]["user_app"].clone(),
        };
        assert!(
            matches!(
                decode_one(
                    &serde_json::to_vec(&ambiguous).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "agent origin with {field}"
        );
    }
    let person = UserMessage::text_only(PromptText::new("mine").unwrap());
    let mut record = record;
    record.request.user_message = person;
    let bytes = encode_one(&SessionChange::InputAccepted(Box::new(record.clone()))).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        saved["changes"][0]["InputAccepted"]["metadata"]["user_app"],
        serde_json::Value::Null
    );
    assert!(matches!(
        decode_one(&bytes, &ProviderContext::Absent).unwrap(),
        SessionChange::InputAccepted(next) if *next == record
    ));
}

#[test]
fn semantic_decline_stages_preserve_identity_and_order() {
    let id = ExecutionId::new("one").unwrap();
    let mut events = Vec::new();
    for (decline_id, terminal) in [
        ("1", ReviewDeclineStage::WriteConfirmed),
        ("2", ReviewDeclineStage::WriteUnconfirmed),
    ] {
        let selected = DeclinedReview::selected(
            ReviewDeclineId::new(decline_id).unwrap(),
            ReviewDecline::new(
                Some("Read"),
                ReviewDeclineReason::ToolNotReviewable,
                RefusalOutcome::Continue,
            ),
            None,
        )
        .unwrap();
        events.push(ExecutionEvent::new(
            id.clone(),
            ExecutionUpdate::ReviewDeclined(selected.clone()),
        ));
        events.push(ExecutionEvent::new(
            id.clone(),
            ExecutionUpdate::ReviewDeclined(selected.advance(terminal).unwrap()),
        ));
    }
    let changes: Vec<_> = events
        .iter()
        .cloned()
        .map(SessionChange::ProviderObservation)
        .collect();
    let bytes = encode_batch(&changes).unwrap();
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    let restored = decode_batch(&bytes, &context).unwrap();
    let restored: Vec<_> = restored
        .into_iter()
        .map(|change| match change {
            SessionChange::ProviderObservation(event) => event,
            _ => panic!("decoded fact remains an observation"),
        })
        .collect();
    assert_eq!(restored, events);
}

fn stopping_rule() -> ApprovalRuleReference {
    ApprovalRuleReference::new(
        "refuse-shell",
        "1",
        ActionContext::new("host", "policy", "grant").unwrap(),
    )
    .unwrap()
}

fn declined_event(review: DeclinedReview) -> ExecutionEvent {
    ExecutionEvent::new(
        ExecutionId::new("one").unwrap(),
        ExecutionUpdate::ReviewDeclined(review),
    )
}

#[test]
fn a_stopping_rule_round_trips_and_a_disagreement_is_corrupt() {
    let stopped = DeclinedReview::selected(
        ReviewDeclineId::new("4").unwrap(),
        ReviewDecline::new(
            Some("Bash"),
            ReviewDeclineReason::ToolNotReviewable,
            RefusalOutcome::EndTurn,
        ),
        Some(stopping_rule()),
    )
    .unwrap();
    let event = declined_event(stopped);
    let bytes = encode_one(&SessionChange::ProviderObservation(event.clone())).unwrap();
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    let SessionChange::ProviderObservation(restored) = decode_one(&bytes, &context).unwrap() else {
        panic!("decoded fact remains an observation");
    };
    let ExecutionUpdate::ReviewDeclined(review) = restored.update() else {
        panic!("restored event is the declined review");
    };
    let rule = review.rule().expect("a restored stop names its rule");
    assert_eq!(rule.rule_id(), "refuse-shell");
    assert_eq!(rule.revision(), "1");
    assert_eq!(rule.granted_by().principal_id(), "host");
    assert_eq!(rule.granted_by().surface_id(), "policy");
    assert_eq!(rule.granted_by().request_id(), "grant");
    assert_eq!(restored, event);

    let mut stripped: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    stripped["changes"][0]["ProviderObservation"]["update"]["ReviewDeclined"]
        .as_object_mut()
        .unwrap()
        .remove("rule");
    assert!(matches!(
        decode_one(&serde_json::to_vec(&stripped).unwrap(), &context),
        Err(StorageError::Corrupt(_))
    ));

    let continued = declined_event(
        DeclinedReview::selected(
            ReviewDeclineId::new("5").unwrap(),
            ReviewDecline::new(
                Some("Read"),
                ReviewDeclineReason::UnreadableRequest,
                RefusalOutcome::Continue,
            ),
            None,
        )
        .unwrap(),
    );
    let continued_bytes = encode_one(&SessionChange::ProviderObservation(continued)).unwrap();
    let mut attached: serde_json::Value = serde_json::from_slice(&continued_bytes).unwrap();
    attached["changes"][0]["ProviderObservation"]["update"]["ReviewDeclined"]["rule"] = serde_json::json!({
        "rule_id": "refuse-shell",
        "revision": "1",
        "granted_by": {
            "principal_id": "host",
            "surface_id": "policy",
            "request_id": "grant"
        }
    });
    assert!(matches!(
        decode_one(&serde_json::to_vec(&attached).unwrap(), &context),
        Err(StorageError::Corrupt(_))
    ));

    let mut oversized = attached;
    oversized["changes"][0]["ProviderObservation"]["update"]["ReviewDeclined"]["outcome"] =
        "EndTurn".into();
    oversized["changes"][0]["ProviderObservation"]["update"]["ReviewDeclined"]["rule"]["rule_id"] =
        "r".repeat(257).into();
    assert!(matches!(
        decode_one(&serde_json::to_vec(&oversized).unwrap(), &context),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn unknown_required_wire_fields_are_refused() {
    let change = SessionChange::Opened {
        id: SessionId::new("conversation").unwrap(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    };
    let bytes = encode_one(&change).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["changes"][0]["Opened"]["unrecognized"] = true.into();
    let changed = serde_json::to_vec(&value).unwrap();
    assert!(matches!(
        decode_one(&changed, &ProviderContext::Absent),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn oversized_observation_text_is_refused_by_shared_preflight() {
    let body = serde_json::json!({
        "ProviderObservation": {
            "message_id": null,
            "execution_id": "one",
            "update": {"Text": "x".repeat(nessa_agent_ports::agent_execution::executions::ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES + 1)}
        }
    });
    let bytes = serde_json::to_vec(&serde_json::json!({
        "schemaVersion": StorageError::SCHEMA_VERSION,
        "changes": [body]
    }))
    .unwrap();
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    assert!(matches!(
        decode_one(&bytes, &context),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn a_provider_identity_change_round_trips() {
    let change = SessionChange::ProviderIdentityChanged {
        before: ProviderIdentity::new("fixture", "model", "workspace:one").unwrap(),
        after: ProviderIdentity::new("fixture", "model", "workspace:two").unwrap(),
    };
    let bytes = encode_batch(std::slice::from_ref(&change)).unwrap();
    assert_eq!(
        decode_batch(&bytes, &ProviderContext::Absent).unwrap(),
        [change]
    );
}

#[test]
fn grouped_changes_update_context_before_decoding_later_observations() {
    let provider = ProviderIdentity::new("fixture", "model", "workspace").unwrap();
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("provider").unwrap(), 0);
    let event = ExecutionEvent::new(
        ExecutionId::new("one").unwrap(),
        ExecutionUpdate::Message(MessageChunk::text("chunk")),
    );
    let changes = vec![
        SessionChange::Opened {
            id: SessionId::new("conversation").unwrap(),
            provider,
            context: ProviderContext::Absent,
        },
        SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: context,
        },
        SessionChange::ProviderObservation(event.clone()),
    ];
    let bytes = encode_batch(&changes).unwrap();
    let decoded = decode_batch(&bytes, &ProviderContext::Absent).unwrap();
    assert!(matches!(
        &decoded[2],
        SessionChange::ProviderObservation(next) if next == &event
    ));
    let bare = serde_json::to_vec(&WireChange::from(&changes[0])).unwrap();
    assert_eq!(
        decode_batch(&bare, &ProviderContext::Absent),
        Err(StorageError::AnotherVersion { found: None })
    );
}

#[test]
fn model_and_later_settings_round_trip_with_exact_actor_and_before_state() {
    use nessa_agent_ports::agent_execution::providers::{
        ApprovalMode, ModelChange, ModelChangeRecord, ModelChangeTiming, ModelConfiguration,
        SessionConfigurationKind, SessionConfigurationRecord,
    };
    let before = ProviderIdentity::new("fixture", "model", "workspace").unwrap();
    let after = ProviderIdentity::new("fixture", "another", "workspace-with-other-limits").unwrap();
    let actor = ActionContext::new("person", "window", "switch-model").unwrap();
    let configuration = ModelConfiguration::new(Some(ApprovalMode::Ask), None);
    let model = ModelChangeRecord::new(
        ModelChange::restore(
            before.clone(),
            after.clone(),
            "same-workspace".into(),
            ModelConfiguration::new(Some(ApprovalMode::Ask), None),
            ModelConfiguration::new(Some(ApprovalMode::Ask), None),
        )
        .unwrap(),
        actor.clone(),
        configuration.clone(),
        Some(ModelChangeTiming::NextTurn),
    );
    let changed = SessionChange::ModelChanged(model.clone());
    assert_eq!(
        decode_one(&encode_one(&changed).unwrap(), &ProviderContext::Absent).unwrap(),
        changed
    );
    let initial = nessa_agent_ports::agent_execution::sessions::records::fold_changes(
        None,
        &[opened_change()],
    )
    .unwrap();
    let selected = nessa_agent_ports::agent_execution::sessions::records::fold_changes(
        Some(&initial),
        std::slice::from_ref(&changed),
    )
    .unwrap();
    assert_eq!(selected.provider, after);
    assert_eq!(selected.model_change.as_ref(), Some(&model));
    let mode_actor = ActionContext::new("person", "window", "change-mode").unwrap();
    let mode = SessionConfigurationRecord::new(
        Some(configuration),
        ModelConfiguration::new(Some(ApprovalMode::Auto), None),
        mode_actor.clone(),
        SessionConfigurationKind::ApprovalMode,
    );
    let changed_mode = SessionChange::ConfigurationChanged(mode.clone());
    assert_eq!(
        decode_one(
            &encode_one(&changed_mode).unwrap(),
            &ProviderContext::Absent
        )
        .unwrap(),
        changed_mode
    );
    let latest = nessa_agent_ports::agent_execution::sessions::records::fold_changes(
        Some(&selected),
        std::slice::from_ref(&changed_mode),
    )
    .unwrap();
    assert_eq!(latest.model_change.as_ref(), Some(&model));
    assert_eq!(latest.current_configuration.as_ref(), Some(&mode));
    assert_eq!(
        latest.current_configuration.as_ref().unwrap().actor(),
        &mode_actor
    );
    assert!(
        nessa_agent_ports::agent_execution::sessions::records::fold_changes(
            Some(&latest),
            &[changed_mode]
        )
        .is_err()
    );
    assert!(
        nessa_agent_ports::agent_execution::sessions::records::fold_changes(
            Some(&selected),
            &[changed]
        )
        .is_err()
    );
    let bytes = serde_json::to_vec(&super::super::checkpoint::SnapshotRef(&latest)).unwrap();
    let saved: super::super::checkpoint::Snapshot = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved.decode().unwrap(), latest);
}

#[test]
fn configuration_relationships_match_semantic_fold_and_checkpoint_restore() {
    use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
    use nessa_agent_ports::agent_execution::providers::{
        ApprovalMode, ModelChange, ModelChangeRecord, ModelConfiguration, SessionConfigurationKind,
        SessionConfigurationRecord,
    };
    use nessa_agent_ports::agent_execution::sessions::records::fold_changes;
    let configuration = |mode, effort: &str| {
        ModelConfiguration::new(Some(mode), Some(EffortLevel::new(effort.into()).unwrap()))
    };
    let ask_high = configuration(ApprovalMode::Ask, "high");
    let ask_low = configuration(ApprovalMode::Ask, "low");
    let auto_high = configuration(ApprovalMode::Auto, "high");
    let actor = ActionContext::new("person", "window", "model").unwrap();
    let other = ActionContext::new("person", "window", "later-setting").unwrap();
    let initial = fold_changes(None, &[opened_change()]).unwrap();
    let model = ModelChangeRecord::new(
        ModelChange::restore(
            initial.provider.clone(),
            ProviderIdentity::new("fixture", "other", "context").unwrap(),
            "workspace".into(),
            ask_high.clone(),
            ask_high.clone(),
        )
        .unwrap(),
        actor.clone(),
        ask_high.clone(),
        None,
    );
    let selected = fold_changes(
        Some(&initial),
        &[SessionChange::ModelChanged(model.clone())],
    )
    .unwrap();
    let cases = [
        (
            "approval changes effort",
            SessionConfigurationKind::ApprovalMode,
            Some(ask_high.clone()),
            ask_low.clone(),
            other.clone(),
            false,
        ),
        (
            "effort changes approval",
            SessionConfigurationKind::EffortLevel,
            Some(ask_high.clone()),
            auto_high.clone(),
            other.clone(),
            false,
        ),
        (
            "missing prior",
            SessionConfigurationKind::ApprovalMode,
            None,
            auto_high.clone(),
            other.clone(),
            false,
        ),
        (
            "model actor differs",
            SessionConfigurationKind::Model,
            Some(ask_high.clone()),
            ask_high.clone(),
            other.clone(),
            false,
        ),
        (
            "model prior differs",
            SessionConfigurationKind::Model,
            Some(ask_low.clone()),
            ask_high.clone(),
            actor.clone(),
            false,
        ),
        (
            "model after differs",
            SessionConfigurationKind::Model,
            Some(ask_high.clone()),
            ask_low.clone(),
            actor.clone(),
            false,
        ),
        (
            "valid model",
            SessionConfigurationKind::Model,
            Some(ask_high.clone()),
            ask_high.clone(),
            actor.clone(),
            true,
        ),
        (
            "valid later approval",
            SessionConfigurationKind::ApprovalMode,
            Some(ask_high.clone()),
            auto_high,
            other.clone(),
            true,
        ),
        (
            "valid later effort",
            SessionConfigurationKind::EffortLevel,
            Some(ask_high),
            ask_low,
            other,
            true,
        ),
    ];
    for (name, kind, before, after, actor, valid) in cases {
        let record = SessionConfigurationRecord::new(before, after, actor, kind);
        let mut snapshot = selected.clone();
        snapshot.current_configuration = Some(record.clone());
        let later = SessionConfigurationRecord::new(
            Some(record.after().clone()),
            record.after().clone(),
            record.actor().clone(),
            SessionConfigurationKind::ApprovalMode,
        );
        assert_eq!(
            fold_changes(
                Some(&snapshot),
                &[SessionChange::ConfigurationChanged(later)]
            )
            .is_ok(),
            valid,
            "malformed prior cannot be hidden by later control: {name}"
        );
        let bytes = serde_json::to_vec(&super::super::checkpoint::SnapshotRef(&snapshot)).unwrap();
        let checkpoint: super::super::checkpoint::Snapshot =
            serde_json::from_slice(&bytes).unwrap();
        assert_eq!(checkpoint.decode().is_ok(), valid, "checkpoint: {name}");
        if kind != SessionConfigurationKind::Model {
            assert_eq!(
                fold_changes(
                    Some(&selected),
                    &[SessionChange::ConfigurationChanged(record)]
                )
                .is_ok(),
                valid,
                "semantic fold: {name}"
            );
        }
    }
    for missing_model in [true, false] {
        let mut snapshot = selected.clone();
        if missing_model {
            snapshot.model_change = None;
        } else {
            snapshot.current_configuration = None;
        }
        let bytes = serde_json::to_vec(&super::super::checkpoint::SnapshotRef(&snapshot)).unwrap();
        let checkpoint: super::super::checkpoint::Snapshot =
            serde_json::from_slice(&bytes).unwrap();
        assert!(
            checkpoint.decode().is_err(),
            "missing model/current relationship: {missing_model}"
        );
    }
}

fn opened_change() -> SessionChange {
    SessionChange::Opened {
        id: SessionId::new("conversation").unwrap(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    }
}

#[test]
fn a_saved_batch_writes_the_current_schema_version() {
    let change = opened_change();
    let bytes = encode_one(&change).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["schemaVersion"], StorageError::SCHEMA_VERSION);
    assert_eq!(
        decode_one(&bytes, &ProviderContext::Absent).unwrap(),
        change
    );
}

#[test]
fn a_turn_carrying_its_grants_role_is_corrupt() {
    let saved = crate::ROLE_COPYING_SESSION_BATCH;
    assert!(matches!(
        decode_batch(saved, &ProviderContext::Absent),
        Err(StorageError::Corrupt(_))
    ));
    let current = String::from_utf8(saved.to_vec())
        .unwrap()
        .replacen(r#""role":"Drive","#, "", 1);
    let changes = decode_batch(current.as_bytes(), &ProviderContext::Absent).unwrap();
    assert_eq!(changes[0], opened_change());
    assert!(matches!(
        &changes[1],
        SessionChange::InputAccepted(record)
            if record.initiation
                == Initiation::grant(GrantInitiator::new("receiver", 1).unwrap())
    ));
}

#[test]
fn an_unmarked_or_other_version_is_not_read() {
    assert_eq!(
        decode_batch(crate::UNMARKED_SESSION_BATCH, &ProviderContext::Absent),
        Err(StorageError::AnotherVersion { found: None })
    );
    let bytes = encode_one(&opened_change()).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for found in [0, 1, 2, StorageError::SCHEMA_VERSION + 1] {
        let mut other = saved.clone();
        other["schemaVersion"] = serde_json::json!(found);
        other["notInThisShape"] = serde_json::json!(true);
        assert_eq!(
            decode_batch(
                &serde_json::to_vec(&other).unwrap(),
                &ProviderContext::Absent
            ),
            Err(StorageError::AnotherVersion { found: Some(found) })
        );
    }
    let current = StorageError::SCHEMA_VERSION;
    let later = current + 1;
    let doubled = String::from_utf8(bytes.clone()).unwrap().replacen(
        &format!("\"schemaVersion\":{current}"),
        &format!("\"schemaVersion\":{current},\"schemaVersion\":{later}"),
        1,
    );
    assert_eq!(
        decode_batch(doubled.as_bytes(), &ProviderContext::Absent),
        Err(StorageError::AnotherVersion { found: Some(later) })
    );
    let stopped = String::from_utf8(bytes).unwrap().replacen(
        &format!("\"schemaVersion\":{current}"),
        &format!("\"schemaVersion\":{later},\"schemaVersion\":{current}"),
        1,
    );
    assert_eq!(
        decode_batch(stopped.as_bytes(), &ProviderContext::Absent),
        Err(StorageError::AnotherVersion { found: Some(later) })
    );
}

#[test]
fn a_duplicate_json_field_is_not_read_as_its_last_value() {
    let kept = encode_batch(&[opened_change()]).unwrap();
    let other = SessionChange::Opened {
        id: SessionId::new("other-conversation").unwrap(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    };
    let last = encode_batch(&[other]).unwrap();
    let last_text = String::from_utf8(last).unwrap();
    let changes_at = last_text.find("\"changes\":").unwrap();
    let repeated_changes = {
        let mut text = String::from_utf8(kept.clone()).unwrap();
        text.pop();
        text.push(',');
        text.push_str(&last_text[changes_at..last_text.len() - 1]);
        text.push('}');
        text.into_bytes()
    };
    let collapsed: serde_json::Value = serde_json::from_slice(&repeated_changes).unwrap();
    assert_eq!(
        collapsed["changes"][0]["Opened"]["id"],
        "other-conversation"
    );
    assert!(matches!(
        read_batch(&repeated_changes, &ProviderContext::Absent),
        BatchRead::Whole { .. }
    ));

    let nested = String::from_utf8(kept.clone()).unwrap().replacen(
        "\"id\":",
        "\"id\":\"conversation\",\"id\":",
        1,
    );
    let collapsed: serde_json::Value = serde_json::from_slice(nested.as_bytes()).unwrap();
    assert_eq!(collapsed["changes"][0]["Opened"]["id"], "conversation");
    assert!(matches!(
        read_batch(nested.as_bytes(), &ProviderContext::Absent),
        BatchRead::Whole { .. }
    ));

    let escaped = String::from_utf8(kept).unwrap().replacen(
        "\"id\":\"conversation\"",
        "\"id\":\"first\",\"\\u0069d\":\"conversation\"",
        1,
    );
    let collapsed: serde_json::Value = serde_json::from_slice(escaped.as_bytes()).unwrap();
    assert_eq!(collapsed["changes"][0]["Opened"]["id"], "conversation");
    assert!(matches!(
        read_batch(escaped.as_bytes(), &ProviderContext::Absent),
        BatchRead::Whole { .. }
    ));
}

#[test]
fn a_marker_that_is_not_an_unsigned_integer_is_corrupt() {
    let bytes = encode_one(&opened_change()).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for marker in [
        serde_json::json!("1"),
        serde_json::json!(-1),
        serde_json::json!(1.5),
        serde_json::json!(null),
        serde_json::json!(true),
        serde_json::json!([]),
        serde_json::json!({}),
    ] {
        let mut changed = saved.clone();
        changed["schemaVersion"] = marker;
        assert!(
            matches!(
                decode_batch(
                    &serde_json::to_vec(&changed).unwrap(),
                    &ProviderContext::Absent
                ),
                Err(StorageError::Corrupt(_))
            ),
            "{changed}"
        );
    }
    let mut nested = saved.clone();
    nested["changes"][0]["Opened"]["schemaVersion"] = serde_json::json!(99);
    assert!(matches!(
        decode_batch(
            &serde_json::to_vec(&nested).unwrap(),
            &ProviderContext::Absent
        ),
        Err(StorageError::Corrupt(_))
    ));
    assert!(matches!(
        decode_batch(b"[]", &ProviderContext::Absent),
        Err(StorageError::Corrupt(_))
    ));
    let mut broken = saved;
    broken["changes"] = serde_json::json!("not a list");
    assert!(matches!(
        decode_batch(
            &serde_json::to_vec(&broken).unwrap(),
            &ProviderContext::Absent
        ),
        Err(StorageError::Corrupt(_))
    ));
}
