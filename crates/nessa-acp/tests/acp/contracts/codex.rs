//! The Codex profile against a handler speaking Codex's own shapes: what it
//! selects, what it refuses to proceed without, and what survives translation.
use super::support::*;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_domain::agent_execution::tools::ToolContent;
use nessa_agent_engine::agent_execution::providers::ApprovalMode;
use nessa_agent_engine::dto::{ModelMetadataDto, ReasoningDto};

#[tokio::test]
async fn codex_verified_presets_are_selected_on_open_and_resume() {
    let _process_slot = process_test_slot().await;
    for (model_id, fixture, choice) in [
        ("gpt-6-astra", "approval-auto", ApprovalMode::Auto),
        ("gpt-5.6-sol", "approval-auto", ApprovalMode::Auto),
        ("gpt-5.6-terra", "approval-auto", ApprovalMode::Auto),
        ("gpt-5.6-luna", "approval-auto", ApprovalMode::Auto),
        ("gpt-6-astra", "approval-full", ApprovalMode::Full),
        ("gpt-5.6-sol", "approval-full", ApprovalMode::Full),
        ("gpt-5.6-terra", "approval-full", ApprovalMode::Full),
        ("gpt-5.6-luna", "approval-full", ApprovalMode::Full),
    ] {
        let (root, config, fixture_model) = codex_configuration(fixture, 16);
        let mut metadata = ModelMetadataDto::from(&fixture_model);
        metadata.model_id = model_id.into();
        let model = ModelMetadataDto::into_metadata(
            metadata,
            &nessa_types::agents::AgentRegistry::compiled(),
        )
        .unwrap();
        let binding = AcpBinding::<Codex>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(RecordingAudit::default()),
        )
        .unwrap()
        .with_approval_mode(choice);
        if !cfg!(target_os = "macos") && model_id != "gpt-6-astra" {
            assert!(matches!(binding, Err(AgentError::Unsupported(_))));
            assert!(!root.path().join("pid").exists());
            continue;
        }
        let binding = binding.unwrap();
        let opened = binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .unwrap();
        let id = opened.session.id().clone();
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        let restored = binding
            .open(ProviderOpenRequest::without_startup_control(Some(
                id.clone(),
            )))
            .await
            .unwrap();
        restored
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(root.path().join("resumed")).unwrap(),
            id.as_str()
        );
        assert_gone(&root, "pid");
    }
}

#[tokio::test]
async fn codex_live_mode_is_verified_before_the_next_turn() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("live-approval", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    opened
        .session
        .set_approval_mode(ApprovalMode::Auto)
        .await
        .unwrap();
    opened
        .session
        .set_approval_mode(ApprovalMode::Ask)
        .await
        .unwrap();
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[test]
fn unverified_codex_models_cannot_select_elevated_presets() {
    for model_id in ["unknown-model", "gpt-5.6-luna-unverified"] {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto, ApprovalMode::Full] {
            let (_root, config, fixture_model) = codex_configuration("echo", 16);
            let mut metadata = ModelMetadataDto::from(&fixture_model);
            metadata.model_id = model_id.into();
            let model = ModelMetadataDto::into_metadata(
                metadata,
                &nessa_types::agents::AgentRegistry::compiled(),
            )
            .unwrap();
            let binding = AcpBinding::<Codex>::new(
                config,
                &model,
                TokenLimits::new(900, 100).unwrap(),
                Arc::new(RecordingAudit::default()),
            )
            .unwrap();
            let result = binding.with_approval_mode(mode);
            if mode == ApprovalMode::Ask {
                assert!(result.is_ok(), "{model_id}");
            } else {
                assert!(
                    matches!(result, Err(AgentError::Unsupported(_))),
                    "{model_id}"
                );
            }
        }
    }
}

#[tokio::test]
async fn a_session_is_opened_configured_and_prompted_through_the_shared_runtime() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("echo", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened.session.capabilities().model().model_id(),
        "exact-fixture-model"
    );
    assert_eq!(
        opened
            .session
            .execute(prompt("first"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("first"))
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Finished(ExecutionOutcome::Completed)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn instructions_reach_codex_through_its_own_configuration() {
    let _process_slot = process_test_slot().await;
    let (root, config, model) = codex_configuration("instructions", 16);
    let prompt_text = SystemPromptBuilder::new()
        .text(
            PromptSource::new(PromptSourceKind::Core, "fixture/core").unwrap(),
            "Core instructions.",
        )
        .text(
            PromptSource::new(PromptSourceKind::Plugin, "fixture/plugin").unwrap(),
            "\nPlugin instructions.",
        )
        .build()
        .unwrap();
    let binding = AcpBinding::<Codex>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap();
    assert!(binding.system_prompt().is_none());
    let binding = binding.with_system_prompt(prompt_text.clone()).unwrap();
    assert_eq!(binding.system_prompt(), Some(&prompt_text));
    // The launch configuration is asserted inside the handler; reaching a
    // completed prompt is how this side learns it was accepted.
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("hello"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn spec_catalog_035_an_existing_chat_is_sent_the_provider_id() {
    let _process_slot = process_test_slot().await;
    let (root, mut config, model) = codex_configuration("provider-model-id", 16);
    config.provider_settings.model_ids.insert(
        "exact-fixture-model".into(),
        "global.openai.exact-fixture-model".into(),
    );
    let binding = AcpBinding::<Codex>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap();
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("hello"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn spec_catalog_035_live_model_change_sends_newly_discovered_provider_id() {
    let _process_slot = process_test_slot().await;
    let (root, prior_config, prior_model) = codex_configuration("live-model-provider-id", 16);
    let limits = TokenLimits::new(900, 100).unwrap();
    let audit = Arc::new(RecordingAudit::default());
    let prior = AcpBinding::<Codex>::new(prior_config.clone(), &prior_model, limits, audit.clone())
        .unwrap();

    let mut target_config = prior_config;
    target_config.provider_settings.model_ids.insert(
        "second-fixture-model".into(),
        "global.openai.second-fixture-model".into(),
    );
    let mut target_dto = ModelMetadataDto::from(&prior_model);
    target_dto.model_id = "second-fixture-model".into();
    let target_model = ModelMetadataDto::into_metadata(
        target_dto,
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let target = AcpBinding::<Codex>::new(target_config, &target_model, limits, audit).unwrap();

    let change = ModelChange::between(&prior, &target).unwrap();
    let opened = prior
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let effect = opened
        .session
        .set_model(
            1,
            change,
            target.capabilities().clone(),
            target.served_model_id().map(str::to_owned),
        )
        .await
        .unwrap();
    assert_eq!(effect.identity().model_id(), "second-fixture-model");
    assert_eq!(
        opened
            .session
            .execute(prompt("hello"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn a_shell_command_arrives_with_its_output_and_without_its_terminal_pointer() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_codex_binding("terminal-command", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "run the tests").await;
    let ExecutionUpdate::Tool(started) = next(&mut opened).await else {
        panic!("expected the command");
    };
    assert_eq!(started.title().as_deref(), Some("npm test"));
    assert_eq!(started.content().as_deref(), None);
    // Each frame replaces the tool's content rather than adding to it, so every
    // frame has to carry the whole transcript so far. Carrying the delta alone
    // put one chunk of a command's output on screen and dropped the rest.
    for expected in ["compiling\n", "compiling\n2 passed\n"] {
        let ExecutionUpdate::Tool(streamed) = next(&mut opened).await else {
            panic!("expected streamed output");
        };
        assert_eq!(
            streamed.content().as_deref(),
            Some(&vec![ToolContent::text(String::from(expected))][..])
        );
    }
    let ExecutionUpdate::Tool(completed) = next(&mut opened).await else {
        panic!("expected the completion");
    };
    // The completion repeats the whole output, and replaces the accumulated
    // snapshot with it — the same text, shown once.
    assert_eq!(
        completed.content().as_deref(),
        Some(&vec![ToolContent::text(String::from("compiling\n2 passed\n"))][..])
    );
    assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
}

#[tokio::test]
async fn an_approval_with_no_arguments_still_reaches_the_host_with_what_codex_said() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("file-change-permission", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "edit the config").await;
    let ExecutionUpdate::PermissionRequested {
        id, input, options, ..
    } = next(&mut opened).await
    else {
        panic!("expected permission");
    };
    assert_eq!(input.name, "edit");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&input.arguments_json).unwrap(),
        serde_json::json!({"toolCall":{"toolCallId":"file-change-1","kind":"edit","status":"pending","locations":[{"path":"/workspace/config.txt"}]},"metadata":{"permission":{"version":1,"title":"Make edits?"}}})
    );
    // Codex's own always-allow is passed through with its option id. Nessa
    // does not replace it, and does not treat it as a project rule.
    assert_eq!(options.choices().len(), 3);
    assert!(options
        .choices()
        .iter()
        .any(|option| option.id().as_str() == "allow_always"));
    let allow = options
        .choices()
        .iter()
        .find(|option| {
            option.decision().clone()
                == PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request())
        })
        .unwrap()
        .id()
        .clone();
    opened
        .session
        .answer_permission(PermissionAnswer {
            key: None,
            attribution: attribution(),
            execution_id: ExecutionId::new("edit the config").unwrap(),
            id,
            option_id: allow.clone(),
        })
        .await
        .map_err(|failure| failure.into_error())
        .unwrap();
    assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(root.path().join("permission-outcome")).unwrap()
        )
        .unwrap(),
        serde_json::json!({"outcome":"selected","optionId":allow.as_str()})
    );
}

#[tokio::test]
async fn a_session_is_refused_rather_than_run_half_configured() {
    let _process_slot = process_test_slot().await;
    for (mode, expected) in [
        (
            "wrong-harness",
            "requires the Codex ACP adapter Nessa ships",
        ),
        (
            "wrong-version",
            "requires the Codex ACP adapter Nessa ships",
        ),
        (
            "model-not-offered",
            "provider does not offer the configured model",
        ),
        (
            "mode-refused",
            "provider is not in the configured approval mode",
        ),
    ] {
        let _process_slot = process_test_slot().await;
        let (root, binding) = test_codex_binding(mode, 16);
        assert_eq!(
            binding
                .open(ProviderOpenRequest::without_startup_control(None))
                .await
                .err()
                .map(|failure| failure.cause().clone()),
            Some(AgentError::Protocol(expected.into())),
            "{mode}"
        );
        wait_until_gone(&root, "pid").await;
    }
}

#[tokio::test]
async fn a_refused_model_stops_before_the_approval_mode_is_touched() {
    let _process_slot = process_test_slot().await;
    // The handler asserts the ordering itself: reaching the mode step without
    // having settled the model fails the fixture rather than this assertion.
    let (root, binding) = test_codex_binding("model-refused", 16);
    assert_eq!(
        binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .err()
            .map(|failure| failure.cause().clone())
            .unwrap(),
        AgentError::Provider {
            code: -32042,
            diagnostic: Some(ProviderDiagnostic::new("unknown model")),
        }
    );
    wait_until_gone(&root, "pid").await;
}

#[tokio::test]
async fn a_codex_nothing_has_signed_in_refuses_its_session_and_is_reported_as_codex_said() {
    let _process_slot = process_test_slot().await;
    // Where the one live run against a real Codex ended. Its adapter refuses
    // `session/new` outright when nothing has signed it in: the client sent no
    // ACP `authenticate` — this runtime is shared across vendors and signing in
    // is not something it does — and the launch named no default sign-in
    // request either.
    //
    // The binding's job on that path is to report what Codex said rather than
    // to dress it as a transport or configuration fault, and to leave nothing
    // running behind it. Covered here so it is a contract instead of something
    // only an authenticated machine could ever discover.
    for restore in [
        None,
        Some(ExecutionSessionId::new("previous-session").unwrap()),
    ] {
        let (root, binding) = test_codex_binding("not-signed-in", 16);
        assert_eq!(
            binding
                .open(ProviderOpenRequest::without_startup_control(restore))
                .await
                .err()
                .map(|failure| failure.cause().clone())
                .unwrap(),
            AgentError::AuthenticationRequired {
                diagnostic: Some(ProviderDiagnostic::new("Authentication required")),
            }
        );
        wait_until_gone(&root, "pid").await;
    }
}

#[tokio::test]
async fn a_binding_codex_cannot_honour_is_refused_before_a_process_starts() {
    let (_root, config, model) = codex_configuration("echo", 16);
    let limits = TokenLimits::new(900, 100).unwrap();
    let audit = Arc::new(RecordingAudit::default());
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let anthropic = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: "exact-fixture-model".into(),
            display_name: "Fixture".into(),
            input: text,
            output: text,
            tool_use: true,
            reasoning: Some(ReasoningDto {
                effort_levels: vec![],
            }),
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 200,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            image_input: None,
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    assert_eq!(
        AcpBinding::<Codex>::new(config.clone(), &anthropic, limits, audit.clone()).err(),
        Some(AgentError::Configuration(
            "Codex requires an OpenAI model".into()
        ))
    );
    // Codex brings its own tools and cannot be asked to run without them.
    let text_only = AcpConfig {
        tools_enabled: false,
        mcp_servers: crate::sessions::McpServerList::none(),
        ..config.clone()
    };
    assert_eq!(
        AcpBinding::<Codex>::new(text_only, &model, limits, audit.clone()).err(),
        Some(AgentError::Unsupported(
            "Codex always runs its own tools; a text-only Codex binding cannot be configured"
                .into()
        ))
    );
    assert!(AcpBinding::<Codex>::new(config, &model, limits, audit).is_ok());
}

#[tokio::test]
async fn codex_reporting_its_configuration_while_it_is_being_configured_is_not_a_failure() {
    // This profile applies its selections in order — model, then mode — and a
    // provider is free to report its options between the two. Held to the
    // finished state, that notification says the model is not the configured
    // one, because the request that selects it is the one still in flight, and
    // the session dies during startup over a provider telling the truth.
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("startup-update-configuring", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("after the update"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn codex_steers_natively_like_every_agent_that_offers_the_extension() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("echo", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    // The fixture advertises `_meta.steering.supported` because the pinned
    let capabilities = opened.session.operation_capabilities();
    assert!(capabilities.negotiated());
    assert_eq!(
        capabilities.incoming_elicitation(),
        IncomingElicitationCapability::Unsupported
    );
    assert!(capabilities.native_steering());
    assert!(capabilities.session_resume());
    // The fixture saw `features.hooks: false` and `notify: []` in `CODEX_CONFIG`
    // before it wrote its pid. That request is a session override. Legacy
    // managed configuration can restore either setting, and ACP exposes no
    // effective value, so a negotiated session reports suppression as
    // unsupported.
    assert_eq!(
        capabilities.native_hook_suppression(),
        NativeHookSuppressionCapability::Unsupported
    );
    // The fixture binding is given no image source, so this connection carries
    // none whatever the agent advertised.
    assert!(!capabilities.image_input());
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn codex_startup_and_restoration_continue_when_native_hook_suppression_is_unsupported() {
    // The fixture accepts the launch only after it has seen `features.hooks:
    // false` and `notify: []`. That request is not the effective setting.
    // The negotiated fact stays unsupported, and both the first open and the
    // restored open still run a prompt.
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("echo", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .expect("unsupported hook suppression must not refuse the first open");
    let capabilities = opened.session.operation_capabilities();
    assert!(capabilities.negotiated());
    assert_eq!(
        capabilities.native_hook_suppression(),
        NativeHookSuppressionCapability::Unsupported
    );
    assert_eq!(
        opened
            .session
            .execute(prompt("with hooks unproven"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .expect("a prompt must run while hook suppression is unsupported"),
        ExecutionOutcome::Completed
    );
    let id = opened.session.id().clone();
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();

    let restored = binding
        .open(ProviderOpenRequest::without_startup_control(Some(id)))
        .await
        .expect("unsupported hook suppression must not refuse restoration");
    let restored_capabilities = restored.session.operation_capabilities();
    assert!(restored_capabilities.negotiated());
    assert_eq!(
        restored_capabilities.native_hook_suppression(),
        NativeHookSuppressionCapability::Unsupported
    );
    assert_eq!(
        restored
            .session
            .execute(prompt("restored with hooks unproven"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .expect("a restored prompt must run while hook suppression is unsupported"),
        ExecutionOutcome::Completed
    );
    restored
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
    assert!(root.path().join("resumed").is_file());
}

#[tokio::test]
async fn a_restored_codex_session_is_configured_again_before_it_is_used() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("echo", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("before"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    let id = opened.session.id().clone();
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();

    // The path every Codex conversation takes on every gateway restart, and the
    // one place the two-step configuration is applied over a provider state
    // this runtime did not just create.
    let restored = binding
        .open(ProviderOpenRequest::without_startup_control(Some(id)))
        .await
        .unwrap();
    assert_eq!(
        restored
            .session
            .execute(prompt("after"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    restored
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");

    // Resumed rather than opened again: both answer a prompt, and only one of
    // them is the path a gateway restart takes.
    assert!(root.path().join("resumed").is_file());
    // Twice: once for the session that was opened, once for the one that was
    // resumed. The fixture itself holds the order — a model settled before the
    // approval mode — and writes a line only after both have arrived.
    let configured = std::fs::read_to_string(root.path().join("configured")).unwrap();
    assert_eq!(
        configured.lines().collect::<Vec<_>>(),
        [r#"["model", "mode"]"#, r#"["model", "mode"]"#],
    );
}

#[tokio::test]
async fn a_refused_codex_approval_is_the_answer_codex_is_given() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_codex_binding("file-change-permission", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "edit the config").await;
    let ExecutionUpdate::PermissionRequested { id, options, .. } = next(&mut opened).await else {
        panic!("expected permission");
    };
    // The refusal Codex itself offered, chosen by what it means rather than by
    // the name Codex gave it: `reject_once` is Codex's spelling, and what this
    // binding answers with has to be the option Codex sent.
    let refuse = options
        .choices()
        .iter()
        .find(|option| {
            option.decision().clone()
                == PermissionDecision::new(PermissionEffect::Deny, PermissionScope::request())
        })
        .unwrap()
        .id()
        .clone();
    opened
        .session
        .answer_permission(PermissionAnswer {
            key: None,
            attribution: attribution(),
            execution_id: ExecutionId::new("edit the config").unwrap(),
            id,
            option_id: refuse.clone(),
        })
        .await
        .map_err(|failure| failure.into_error())
        .unwrap();
    // A refusal is an answer, so the turn finishes rather than failing.
    assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(root.path().join("permission-outcome")).unwrap()
        )
        .unwrap(),
        serde_json::json!({"outcome":"selected","optionId":refuse.as_str()})
    );
}

#[tokio::test]
async fn a_codex_approval_the_audit_cannot_record_is_never_given_to_codex() {
    let _process_slot = process_test_slot().await;
    let (root, config, model) = codex_configuration("file-change-permission", 16);
    // Every record refused, which for this run is the answer itself: nothing
    // else is written before it.
    let audit = Arc::new(RecordingAudit {
        reject: true,
        ..Default::default()
    });
    let binding =
        AcpBinding::<Codex>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap();
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "edit the config").await;
    let ExecutionUpdate::PermissionRequested { id, options, .. } = next(&mut opened).await else {
        panic!("expected permission");
    };
    let allow = options
        .choices()
        .iter()
        .find(|option| {
            option.decision().clone()
                == PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request())
        })
        .unwrap()
        .id()
        .clone();
    let failure = opened
        .session
        .answer_permission(PermissionAnswer {
            key: None,
            attribution: attribution(),
            execution_id: ExecutionId::new("edit the config").unwrap(),
            id,
            option_id: allow,
        })
        .await
        .unwrap_err();
    assert_eq!(failure.error(), &AgentError::AuditFailure);
    assert_eq!(running.await.unwrap(), Err(rejected_audits(3)));
    // The point of refusing: Codex is never told to proceed on a decision
    // nothing could record. What it is told, if anything, is that the request
    // was cancelled — which is the session being torn down around it, not an
    // approval.
    if let Ok(told) = std::fs::read_to_string(root.path().join("permission-outcome")) {
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&told).unwrap(),
            serde_json::json!({"outcome": "cancelled"}),
        );
    }
    assert_eq!(
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result(),
        Err(rejected_audits(3))
    );
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn sparse_mcp_approval_preserves_input_and_attribution_in_both_answer_stages() {
    let _process_slot = process_test_slot().await;
    for effect in [PermissionEffect::Allow, PermissionEffect::Deny] {
        let (root, config, model) = codex_configuration("mcp-sparse-permission", 16);
        let audit = Arc::new(RecordingAudit::default());
        let binding = AcpBinding::<Codex>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            audit.clone(),
        )
        .unwrap();
        let mut opened = binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .unwrap();
        let running = start(&opened, "review MCP").await;
        assert!(matches!(next(&mut opened).await, ExecutionUpdate::Tool(_)));
        let ExecutionUpdate::PermissionRequested {
            id, input, options, ..
        } = next(&mut opened).await
        else {
            panic!("expected review");
        };
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&input.arguments_json).unwrap(),
            serde_json::json!({"server":"probe","tool":"record_probe","arguments":{"marker":"fixture"}})
        );
        let option = options
            .choices()
            .iter()
            .find(|option| {
                option.decision().clone()
                    == PermissionDecision::new(effect, PermissionScope::request())
            })
            .unwrap()
            .id()
            .clone();
        opened
            .session
            .answer_permission(PermissionAnswer {
                key: None,
                attribution: attribution(),
                execution_id: ExecutionId::new("review MCP").unwrap(),
                id: id.clone(),
                option_id: option.clone(),
            })
            .await
            .map_err(|failure| failure.into_error())
            .unwrap();
        assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
        let records = audit.answers.lock().unwrap().clone();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
        assert_eq!(records[1].delivery(), &PermissionAnswerDelivery::Written);
        for record in records {
            assert_eq!(record.resolution().input(), &input);
            assert_eq!(record.resolution().attribution(), &attribution());
            assert_eq!(record.resolution().request().id(), &id);
            assert_eq!(
                record.resolution().request().execution_id().as_str(),
                "review MCP"
            );
        }
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(
                &std::fs::read_to_string(root.path().join("permission-outcome")).unwrap()
            )
            .unwrap(),
            serde_json::json!({"outcome":"selected","optionId":option.as_str()})
        );
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
    }
}

struct WrappedAboveTested;

impl ReportedVersion for WrappedAboveTested {
    fn check(
        &self,
        reported: Option<&str>,
    ) -> Result<VersionFit, nessa_types::agents::runtimes::RuntimeRefusal> {
        assert_eq!(reported, None);
        Ok(VersionFit::AboveTested {
            agent: "codex".into(),
            version: "0.155.0".into(),
            max_tested: "0.154.0".into(),
        })
    }
}

#[tokio::test]
async fn spec_hostrt_021_wrapped_cli_above_tested_audited() {
    let _process_slot = process_test_slot().await;
    let (_root, mut config, model) = codex_configuration("echo", 16);
    config.executable = checked_program(
        config.executable.executable().to_owned(),
        Arc::new(WrappedAboveTested),
    );
    let audit = Arc::new(RecordingAudit::default());
    let opened = AcpBinding::<Codex>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        audit.clone(),
    )
    .unwrap()
    .open(ProviderOpenRequest::without_startup_control(None))
    .await
    .expect("a CLI the catalog lets run above its tested version opens");
    {
        let untested = audit.untested.lock().unwrap();
        assert_eq!(untested.len(), 1);
        assert_eq!(untested[0].agent(), "codex");
        assert_eq!(untested[0].version(), "0.155.0");
        assert_eq!(untested[0].max_tested(), "0.154.0");
    }
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
}

#[tokio::test]
async fn spec_turn_015_a_codex_failure_is_a_failed_turn_not_a_reply() {
    let _process_slot = process_test_slot().await;
    let raw = r#"{"type":"error","error":{"type":"invalid_request_error","message":"The provided model identifier is invalid."}}"#;
    for (mode, expected) in [
        (
            "failure-bad-request",
            AgentError::Provider {
                code: -32603,
                diagnostic: Some(ProviderDiagnostic::new(raw)),
            },
        ),
        (
            "failure-rate-limit",
            AgentError::Provider {
                code: -32603,
                diagnostic: Some(ProviderDiagnostic::new("Rate limit reached.")),
            },
        ),
        (
            "failure-sign-in",
            AgentError::AuthenticationRequired {
                diagnostic: Some(ProviderDiagnostic::new("Unauthorized")),
            },
        ),
    ] {
        let (root, binding) = test_codex_binding(mode, 16);
        let mut opened = binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .unwrap();
        let ProviderExecutionReply::Finished(settlement) = opened
            .session
            .execute(prompt("first"), Arc::new(|| Ok(())))
            .await
        else {
            panic!("{mode}: the prompt was dispatched")
        };
        assert_eq!(settlement.provider_result(), Some(&Err(expected)), "{mode}");
        let usage = settlement.usage().expect(mode);
        assert_eq!(
            (usage.input(), usage.output()),
            (Some(120), Some(7)),
            "{mode}"
        );
        assert_no_reply(&mut opened, mode).await;
        let _ = opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await;
        wait_until_gone(&root, "pid").await;
    }
    let (root, binding) = test_codex_binding("failure-usage-limit", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let ProviderExecutionReply::Finished(settlement) = opened
        .session
        .execute(prompt("first"), Arc::new(|| Ok(())))
        .await
    else {
        panic!("the prompt was dispatched")
    };
    assert!(
        matches!(
            settlement.provider_result(),
            Some(Err(AgentError::UsageLimitReached(_)))
        ),
        "{:?}",
        settlement.provider_result()
    );
    assert_no_reply(&mut opened, "failure-usage-limit").await;
    let _ = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await;
    wait_until_gone(&root, "pid").await;

    let (root, binding) = test_codex_binding("failure-warning", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("first"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("answered"))
    );
    let _ = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await;
    wait_until_gone(&root, "pid").await;
}

async fn assert_no_reply(opened: &mut OpenedProviderSession, mode: &str) {
    while let Ok(Ok(Some(event))) = timeout(Duration::from_millis(500), opened.events.next()).await
    {
        assert!(
            !matches!(event.update(), ExecutionUpdate::Message(_)),
            "{mode}: {:?}",
            event.update()
        );
    }
}
