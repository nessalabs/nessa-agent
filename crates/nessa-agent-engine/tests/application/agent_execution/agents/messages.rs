//! Actual message bytes are validated independently of caller token estimates,
//! and a message's images are refused by type before anything is accepted.
use super::*;
use nessa_agent_domain::common::value_objects::{ImageMediaType, Sha256Digest};
use nessa_agent_domain::model_metadata::value_objects::OfferedEffortLevels;
use nessa_agent_engine::agent_execution::providers::HarnessHostIdentity;
use nessa_agent_engine::agent_execution::providers::NativeExecutionHandoff;
use nessa_agent_engine::dto::ImageInputLimitsDto;
use std::sync::OnceLock;

async fn submit(
    agent: &Agent,
    input: ExecutionRequest,
    operation: usize,
) -> Result<ExecutionOutcome, AgentError> {
    match operation {
        0 => agent.invoke(input, Submitter::owner(actor())).await,
        1 => {
            agent
                .enqueue(input, Submitter::owner(actor()))
                .await?
                .wait()
                .await
        }
        2 => {
            agent
                .enqueue_steering(input, Submitter::owner(actor()))
                .await?
                .wait()
                .await
        }
        _ => match agent.steer(input, Submitter::owner(actor())).await? {
            SteeringDelivery::Queued(receipt) => receipt.wait().await,
            SteeringDelivery::Injected { .. } => panic!("idle fixture cannot inject"),
        },
    }
}

#[tokio::test]
async fn message_byte_limit_precedes_every_admission_save() {
    for operation in 0..4 {
        for oversized in [false, true] {
            let storage = MemoryStorage::default();
            let provider = TestProvider::new();
            let agent = attached_agent(provider.clone(), storage.manager().await)
                .await
                .unwrap();
            let writes = storage.0.lock().unwrap().writes;
            let mut text = "é".repeat(ExecutionRequest::MAX_MESSAGE_BYTES / 2);
            if oversized {
                text.push('x');
            }
            let input = ExecutionRequest {
                user_message: UserMessage::text_only(PromptText::new(text).unwrap()),
                ..request("bytes")
            };
            let result = submit(&agent, input, operation).await;
            if oversized {
                assert!(matches!(result, Err(AgentError::InvalidInput(_))));
                assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
                assert_eq!(storage.0.lock().unwrap().writes, writes);
                assert!(storage.snapshot().invocations.is_empty());
            } else {
                assert_eq!(result, Ok(ExecutionOutcome::Completed));
                assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 1);
                assert_eq!(
                    storage.snapshot().invocations[0]
                        .request
                        .user_message
                        .text_str()
                        .len(),
                    ExecutionRequest::MAX_MESSAGE_BYTES
                );
            }
            agent.close(actor()).await.unwrap();
        }
    }
}

#[tokio::test]
async fn custom_storage_cannot_restore_oversized_input_before_provider_open() {
    let storage = MemoryStorage::default();
    let agent = attached_agent(TestProvider::new(), storage.manager().await)
        .await
        .unwrap();
    agent
        .invoke(request("saved"), Submitter::owner(actor()))
        .await
        .unwrap();
    agent.close(actor()).await.unwrap();
    drop(agent);
    storage
        .0
        .lock()
        .unwrap()
        .snapshot
        .as_mut()
        .unwrap()
        .invocations[0]
        .request
        .user_message = UserMessage::text_only(
        PromptText::new("x".repeat(ExecutionRequest::MAX_MESSAGE_BYTES + 1)).unwrap(),
    );
    let writes = storage.0.lock().unwrap().writes;
    let provider = TestProvider::new();
    assert!(matches!(
        attached_agent(provider.clone(), storage.manager().await).await,
        Err(AgentError::Storage(StorageError::Corrupt(_)))
    ));
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    assert_eq!(storage.0.lock().unwrap().writes, writes);
    assert_eq!(
        storage.snapshot().invocations[0]
            .request
            .user_message
            .text_str()
            .len(),
        ExecutionRequest::MAX_MESSAGE_BYTES + 1
    );
}

#[tokio::test]
async fn an_image_for_a_text_only_binding_is_refused_before_every_admission_save() {
    let image = image(ImageMediaType::Png, 64);
    for operation in 0..4 {
        for text in [Some("look at this"), None] {
            let storage = MemoryStorage::default();
            let provider = TestProvider::new();
            let agent = attached_agent(provider.clone(), storage.manager().await)
                .await
                .unwrap();
            let writes = storage.0.lock().unwrap().writes;
            let input = ExecutionRequest {
                user_message: UserMessage::new(
                    text.map(|text| PromptText::new(text).unwrap()),
                    vec![image],
                    Vec::new(),
                    Vec::new(),
                )
                .unwrap(),
                ..request("image")
            };
            // Refused, never sent as its text alone with the image dropped.
            // The attachment itself carries no image, which is its own typed
            // fact rather than a sentence about unmet capabilities.
            let result = submit(&agent, input, operation).await;
            assert_eq!(
                result,
                Err(AgentError::ImageInputRefused(ImageInputRefusal::NotOffered)),
                "operation {operation}"
            );
            assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
            assert_eq!(storage.0.lock().unwrap().writes, writes);
            assert!(storage.snapshot().invocations.is_empty());
            agent.close(actor()).await.unwrap();
        }
    }
}

fn image(media_type: ImageMediaType, size: u64) -> ImageReference {
    ImageReference::new(Sha256Digest::from_bytes([3; 32]), media_type, size).unwrap()
}

/// A provider whose model takes text and PNG images of at most six bytes
/// (eight as base64), or those images alone (`taking_no_text`), whose agent
/// answers `agent` about images, and whose backend refuses every input with
/// `refuses` when that is set.
struct ImageProvider {
    executions: Arc<AtomicUsize>,
    agent: ProviderOperationCapabilities,
    refuses: Option<AgentError>,
    capabilities: &'static EffectiveCapabilities,
}
struct ImageBackend {
    executions: Arc<AtomicUsize>,
    agent: ProviderOperationCapabilities,
    refuses: Option<AgentError>,
    sender: mpsc::UnboundedSender<ExecutionEvent>,
}
impl ImageProvider {
    fn new(agent: ProviderOperationCapabilities, refuses: Option<AgentError>) -> Arc<Self> {
        Arc::new(Self {
            executions: Arc::default(),
            agent,
            refuses,
            capabilities: image_capabilities_ref(true),
        })
    }
    /// The same provider over a model that takes images and no text.
    fn taking_no_text(agent: ProviderOperationCapabilities) -> Arc<Self> {
        Arc::new(Self {
            executions: Arc::default(),
            agent,
            refuses: None,
            capabilities: image_capabilities_ref(false),
        })
    }
}
fn image_capabilities(takes_text: bool) -> EffectiveCapabilities {
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: "fixture".into(),
            display_name: "Fixture".into(),
            input: ModalitiesDto {
                text: takes_text,
                image: true,
                audio: false,
            },
            image_input: Some(ImageInputLimitsDto {
                media_types: vec!["image/png".into()],
                max_encoded_bytes: 8,
                max_edge_px: 8000,
                many_images_max_edge_px: 2000,
                native_long_edge_px: 1568,
            }),
            output: text,
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 100,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let input = Modalities::new(takes_text, true, false).unwrap();
    let output = Modalities::new(true, false, false).unwrap();
    EffectiveCapabilities::new(
        &model,
        BindingRestrictions::new(
            ModelFeatures::new(input, output, true, false, false),
            model.limits(),
        ),
        model.limits(),
    )
    .unwrap()
}
fn image_capabilities_ref(takes_text: bool) -> &'static EffectiveCapabilities {
    static WITH_TEXT: OnceLock<EffectiveCapabilities> = OnceLock::new();
    static WITHOUT_TEXT: OnceLock<EffectiveCapabilities> = OnceLock::new();
    let capabilities = if takes_text {
        &WITH_TEXT
    } else {
        &WITHOUT_TEXT
    };
    capabilities.get_or_init(|| image_capabilities(takes_text))
}
impl AgentProvider for ImageProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("anthropic", "fixture", "workspace").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.capabilities
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        let (_, restore, _control) = request.into_parts();
        Box::pin(async move {
            let id =
                restore.unwrap_or_else(|| ExecutionSessionId::new("provider-context").unwrap());
            let (sender, receiver) = mpsc::unbounded_channel();
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    id,
                    Arc::new(ImageBackend {
                        executions: self.executions.clone(),
                        agent: self.agent,
                        refuses: self.refuses.clone(),
                        sender,
                    }),
                    self.capabilities.clone(),
                ),
                events: Box::new(TestEvents(receiver)),
            })
        })
    }
}
impl ProviderSessionBackend for ImageBackend {
    fn operation_capabilities(&self) -> ProviderOperationCapabilities {
        self.agent
    }
    fn validate_input(
        &self,
        _: &ExecutionRequest,
        _: &EffectiveCapabilities,
    ) -> Result<(), AgentError> {
        self.refuses.clone().map_or(Ok(()), Err)
    }
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let input = match input.await {
                Ok(input) => input,
                Err(error) => return ProviderExecutionReply::Rejected(error),
            };
            if let Err(error) = handoff() {
                return ProviderExecutionReply::Rejected(error);
            }

            self.executions.fetch_add(1, Ordering::SeqCst);
            let finished = ExecutionEvent::new(
                input.execution_id,
                ExecutionUpdate::Finished(ExecutionOutcome::Completed),
            );
            let result = self
                .sender
                .send(finished)
                .map(|()| ExecutionOutcome::Completed)
                .map_err(|_| AgentError::Backpressure);
            ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(result),
                None,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("this fixture asks nothing".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_permission(
        &self,
        _: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn cancel_permission(
        &self,
        _: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn close(&self, _: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async { CleanupReport::confirmed(CloseOutcome { forced: false }) })
    }
}

const AGENT_TAKES_IMAGES: ProviderOperationCapabilities = ProviderOperationCapabilities {
    negotiated: true,
    native_steering: false,
    session_resume: false,
    image_input: true,
    permission_denial: PermissionDenialCapability::Unknown,
    native_hook_suppression: NativeHookSuppressionCapability::Unknown,
    native_hooks_allowed: false,
    compaction_reporting: ProviderCompactionReportingCapability::Unknown,
    model_switch_reporting: ProviderModelSwitchReportingCapability::Unknown,
    permission_deferral: ProviderPermissionDeferralCapability::Unknown,
    elicitation_forwarding: ElicitationForwardingCapability::Unknown,
    turn_stop_cleanup: TurnStopCleanup::Unknown,
    session_close_ownership: SessionCloseOwnership::Unknown,
    supports_questions: false,
    effort_levels: OfferedEffortLevels::NONE,
};
const AGENT_TAKES_NO_IMAGES: ProviderOperationCapabilities = ProviderOperationCapabilities {
    image_input: false,
    ..AGENT_TAKES_IMAGES
};
const AGENT_NOT_YET_KNOWN: ProviderOperationCapabilities = ProviderOperationCapabilities {
    negotiated: false,
    ..AGENT_TAKES_NO_IMAGES
};

#[tokio::test]
async fn provider_advertisements_cannot_enable_missing_application_integrations() {
    let provider = ImageProvider::new(
        ProviderOperationCapabilities {
            negotiated: true,
            permission_denial: PermissionDenialCapability::SupportedForOfferedPermissionReviews,
            native_hook_suppression:
                NativeHookSuppressionCapability::SupportedForUserConfiguredHooks,
            compaction_reporting:
                ProviderCompactionReportingCapability::SupportedWithInvocationCorrelation,
            model_switch_reporting:
                ProviderModelSwitchReportingCapability::SupportedAfterValidatedSwitch,
            permission_deferral:
                ProviderPermissionDeferralCapability::SupportedWithNonterminalOutcome,
            elicitation_forwarding:
                ElicitationForwardingCapability::SupportedWithCorrelatedRoundTrip,
            ..ProviderOperationCapabilities::default()
        },
        None,
    );
    let storage = MemoryStorage::default();
    let agent = attached_agent(provider, storage.manager().await)
        .await
        .unwrap();
    let capabilities = agent.operation_capabilities();
    assert_eq!(
        capabilities.compaction_reporting(),
        CompactionReportingCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        capabilities.model_switch_reporting(),
        ModelSwitchReportingCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        capabilities.permission_deferral(),
        PermissionDeferralCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        capabilities.pre_tool_policy(),
        PreToolPolicyCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        capabilities.policy_end_turn(),
        PolicyEndTurnCapability::Unknown
    );
    assert_eq!(
        capabilities.policy_close_session(),
        PolicyCloseSessionCapability::Unknown
    );
    assert_eq!(
        capabilities.incoming_elicitation(),
        IncomingElicitationCapability::Unsupported
    );
}

/// Submit `input` every way an Agent accepts input and require the same
/// outcome each time, distinguishing application refusal from a durably admitted
/// input that only the opened provider can reject.
async fn every_entry(
    agent_answer: ProviderOperationCapabilities,
    refuses: Option<AgentError>,
    input: &ExecutionRequest,
    expected: Result<ExecutionOutcome, AgentError>,
    refusal_is_durably_admitted: bool,
) {
    for operation in 0..4 {
        let storage = MemoryStorage::default();
        let provider = ImageProvider::new(agent_answer, refuses.clone());
        let agent = attached_agent(provider.clone(), storage.manager().await)
            .await
            .unwrap();
        let writes = storage.0.lock().unwrap().writes;
        let result = submit(&agent, input.clone(), operation).await;
        assert_eq!(result, expected, "operation {operation}");
        let executions = provider.executions.load(Ordering::SeqCst);
        if expected.is_err() {
            assert_eq!(executions, 0, "operation {operation}");
            if refusal_is_durably_admitted {
                let snapshot = storage.snapshot();
                assert_eq!(snapshot.invocations.len(), 1, "operation {operation}");
                assert_eq!(
                    snapshot.invocations[0].result,
                    Some(result),
                    "operation {operation}"
                );
            } else {
                assert_eq!(storage.0.lock().unwrap().writes, writes);
                assert!(storage.snapshot().invocations.is_empty());
            }
        } else {
            assert_eq!(executions, 1, "operation {operation}");
        }
        agent.close(actor()).await.unwrap();
    }
}
fn with_images(id: &str, images: Vec<ImageReference>) -> ExecutionRequest {
    ExecutionRequest {
        user_message: UserMessage::new(
            Some(PromptText::new("look").unwrap()),
            images,
            Vec::new(),
            Vec::new(),
        )
        .unwrap(),
        ..request(id)
    }
}

#[tokio::test]
async fn an_agent_image_refusal_is_retained_without_provider_execution() {
    let input = with_images("image", vec![image(ImageMediaType::Png, 6)]);
    every_entry(
        AGENT_TAKES_NO_IMAGES,
        None,
        &input,
        Err(AgentError::ImageInputRefused(
            ImageInputRefusal::AgentDoesNotAccept,
        )),
        true,
    )
    .await;
    // The same agent still takes text: only the images were the problem.
    every_entry(
        AGENT_TAKES_NO_IMAGES,
        None,
        &request("text"),
        Ok(ExecutionOutcome::Completed),
        false,
    )
    .await;
}

#[tokio::test]
async fn an_agent_whose_answer_is_not_known_is_not_refused_at_admission() {
    // Not yet negotiated is not "no": the message is admitted and the adapter
    // answers for itself at dispatch. An agent that said yes is admitted too.
    let input = with_images("image", vec![image(ImageMediaType::Png, 6)]);
    for answer in [AGENT_NOT_YET_KNOWN, AGENT_TAKES_IMAGES] {
        every_entry(answer, None, &input, Ok(ExecutionOutcome::Completed), false).await;
    }
}

#[tokio::test]
async fn an_image_outside_the_models_limits_is_a_typed_refusal_before_every_admission_save() {
    for (images, refusal) in [
        (
            vec![image(ImageMediaType::Webp, 6)],
            ImageInputRefusal::MediaType(ImageMediaType::Webp),
        ),
        (
            // A good image first does not excuse the one after it.
            vec![image(ImageMediaType::Png, 6), image(ImageMediaType::Png, 7)],
            ImageInputRefusal::ImageTooLarge {
                size: 7,
                max_bytes: 6,
            },
        ),
    ] {
        every_entry(
            AGENT_TAKES_IMAGES,
            None,
            &with_images("image", images),
            Err(AgentError::ImageInputRefused(refusal)),
            false,
        )
        .await;
    }
}

#[tokio::test]
async fn backend_refusal_is_retained_without_provider_execution() {
    let refusal = AgentError::MessageTooLarge {
        encoded_bytes: 9000,
        max_bytes: 8192,
    };
    for input in [
        request("text"),
        with_images("image", vec![image(ImageMediaType::Png, 6)]),
    ] {
        every_entry(
            AGENT_TAKES_IMAGES,
            Some(refusal.clone()),
            &input,
            Err(refusal.clone()),
            true,
        )
        .await;
    }
}

/// An app no earlier MCP tool call drew ("The app a message names", A2) is
/// refused at every entry before anything is saved or the provider sees it.
#[tokio::test]
async fn an_app_no_earlier_mcp_tool_call_drew_is_refused_at_every_entry() {
    use nessa_agent_domain::agent_execution::{
        prompts::{McpAppSource, MessageSender},
        tools::{McpTool, ToolCallId},
    };
    use nessa_agent_engine::agent_execution::sessions::UnknownApp;
    let input = ExecutionRequest {
        user_message: UserMessage::text_only(PromptText::new("plot").unwrap()).sent_by(
            MessageSender::App(
                McpAppSource::new(
                    ExecutionId::new("turn-0").unwrap(),
                    ToolCallId::new("call-1").unwrap(),
                    McpTool::new("charts", "show").unwrap(),
                )
                .unwrap(),
            ),
        ),
        ..request("forged")
    };
    // Every entry, steering an idle agent included: nothing is saved.
    for operation in 0..4 {
        let storage = MemoryStorage::default();
        let provider = ImageProvider::new(AGENT_TAKES_IMAGES, None);
        let agent = attached_agent(provider.clone(), storage.manager().await)
            .await
            .unwrap();
        let writes = storage.0.lock().unwrap().writes;
        assert_eq!(
            submit(&agent, input.clone(), operation).await,
            Err(AgentError::UnknownApp(UnknownApp::NoMcpToolCall)),
            "operation {operation}"
        );
        assert_eq!(provider.executions.load(Ordering::SeqCst), 0);
        assert_eq!(storage.0.lock().unwrap().writes, writes);
        assert!(storage.snapshot().invocations.is_empty());
        agent.close(actor()).await.unwrap();
    }
}

/// The app of the tool call `call-1` that the turn `drawing` made to
/// `charts/show`, as [`agent_with_a_drawn_app`] records it.
fn drawn_app() -> nessa_agent_domain::agent_execution::prompts::McpAppSource {
    use nessa_agent_domain::agent_execution::{
        prompts::McpAppSource,
        tools::{McpTool, ToolCallId},
    };
    McpAppSource::new(
        ExecutionId::new("drawing").unwrap(),
        ToolCallId::new("call-1").unwrap(),
        McpTool::new("charts", "show").unwrap(),
    )
    .unwrap()
}

/// An agent of `provider` over `storage` whose conversation holds one
/// completed turn, `drawing`, that observed its tool call `call-1` as MCP
/// `charts/show` (`drawn_app`). The turn is run by a provider that takes
/// text, then its observation is added to the saved record and the
/// conversation restored with `provider`, which is the history admission
/// reads.
async fn agent_with_a_drawn_app(storage: &MemoryStorage, provider: Arc<ImageProvider>) -> Agent {
    use nessa_agent_domain::agent_execution::tools::{McpTool, ToolCallId, ToolCallUpdate};
    let agent = attached_agent(
        ImageProvider::new(AGENT_TAKES_IMAGES, None),
        storage.manager().await,
    )
    .await
    .unwrap();
    agent
        .invoke(request("drawing"), Submitter::owner(actor()))
        .await
        .unwrap();
    agent.close(actor()).await.unwrap();
    drop(agent);
    {
        let mut state = storage.0.lock().unwrap();
        let drawing = &mut state.snapshot.as_mut().unwrap().invocations[0];
        let id = drawing.request.execution_id.clone();
        drawing.events.insert(
            0,
            ExecutionEvent::new(
                id,
                ExecutionUpdate::Tool(
                    ToolCallUpdate::new(
                        ToolCallId::new("call-1").unwrap(),
                        None,
                        None,
                        None,
                        None,
                        None,
                    )
                    .with_mcp_tool(McpTool::new("charts", "show").unwrap()),
                ),
            ),
        );
    }
    attached_agent(provider, storage.manager().await)
        .await
        .unwrap()
}

/// An app an earlier turn's MCP tool call drew ("The app a message names",
/// A1) is admitted at every entry, immediate, queued and steered alike, and
/// saved as the message's writer.
#[tokio::test]
async fn an_app_an_earlier_mcp_tool_call_drew_is_admitted_at_every_entry() {
    use nessa_agent_domain::agent_execution::prompts::MessageSender;
    for operation in 0..4 {
        let storage = MemoryStorage::default();
        let provider = ImageProvider::new(AGENT_TAKES_IMAGES, None);
        let agent = agent_with_a_drawn_app(&storage, provider.clone()).await;
        let executions = provider.executions.load(Ordering::SeqCst);
        let input = ExecutionRequest {
            user_message: UserMessage::text_only(PromptText::new("plot").unwrap())
                .sent_by(MessageSender::App(drawn_app())),
            ..request("from-app")
        };
        assert_eq!(
            submit(&agent, input.clone(), operation).await,
            Ok(ExecutionOutcome::Completed),
            "operation {operation}"
        );
        assert_eq!(provider.executions.load(Ordering::SeqCst), executions + 1);
        let snapshot = storage.snapshot();
        assert_eq!(snapshot.invocations.len(), 2, "operation {operation}");
        assert_eq!(snapshot.invocations[1].request, input);
        agent.close(actor()).await.unwrap();
    }
}

/// A retry of a saved message that says an app wrote it, where the person
/// did, is another message under a used ID: `invoke` refuses the ID as
/// already belonging to a saved invocation (`InvalidInput`), and queued and
/// steered entries settle it as `SubmissionConflict`. Either way nothing is
/// written, nothing is sent, and the saved message stays the person's. The
/// app is one the conversation recorded, so the refusal is the retry's, not
/// the app's.
#[tokio::test]
async fn a_retry_that_changes_who_wrote_a_saved_message_is_refused_at_every_entry() {
    use nessa_agent_domain::agent_execution::prompts::MessageSender;
    for operation in 0..4 {
        let storage = MemoryStorage::default();
        let provider = ImageProvider::new(AGENT_TAKES_IMAGES, None);
        let agent = agent_with_a_drawn_app(&storage, provider.clone()).await;
        let person = request("same");
        assert_eq!(
            submit(&agent, person.clone(), operation).await,
            Ok(ExecutionOutcome::Completed),
            "operation {operation}"
        );
        let executions = provider.executions.load(Ordering::SeqCst);
        let writes = storage.0.lock().unwrap().writes;
        let from_app = ExecutionRequest {
            user_message: person
                .user_message
                .clone()
                .sent_by(MessageSender::App(drawn_app())),
            ..person.clone()
        };
        let refused = match operation {
            0 => Err(AgentError::InvalidInput(
                "execution ID already belongs to a saved invocation".into(),
            )),
            _ => Err(AgentError::SubmissionConflict),
        };
        assert_eq!(
            submit(&agent, from_app, operation).await,
            refused,
            "operation {operation}"
        );
        assert_eq!(provider.executions.load(Ordering::SeqCst), executions);
        assert_eq!(storage.0.lock().unwrap().writes, writes);
        let snapshot = storage.snapshot();
        assert_eq!(snapshot.invocations.len(), 2, "operation {operation}");
        assert_eq!(snapshot.invocations[1].request, person);
        assert_eq!(
            snapshot.invocations[1].request.user_message.sender(),
            &MessageSender::Person
        );
        agent.close(actor()).await.unwrap();
    }
}

/// B6 at every entry ("The values, saved and sent"): a message of images
/// alone carrying an app's context, sent to a model that takes images and
/// no text, is refused as a text message is, at the same point and with the
/// same effects, because the context reaches the agent as text. The app is
/// one the conversation recorded, so the refusal is the model's.
#[tokio::test]
async fn an_image_message_carrying_a_context_is_refused_by_a_model_without_text_at_every_entry() {
    use nessa_agent_domain::agent_execution::prompts::AppModelContext;
    let context = AppModelContext::new(drawn_app(), "update-1", Some("x".into()), None)
        .unwrap()
        .unwrap();
    let images = UserMessage::new(
        None,
        vec![image(ImageMediaType::Png, 6)],
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    let carrying = images.with_app_model_context(vec![context]).unwrap();
    let text = UserMessage::text_only(PromptText::new("plot").unwrap());
    for operation in 0..4 {
        // The result, whether the provider was asked, how many writes, and
        // the messages saved, for each message.
        let mut outcomes = Vec::new();
        for message in [&text, &carrying] {
            let storage = MemoryStorage::default();
            let provider = ImageProvider::taking_no_text(AGENT_TAKES_IMAGES);
            let agent = agent_with_a_drawn_app(&storage, provider.clone()).await;
            let writes = storage.0.lock().unwrap().writes;
            let input = ExecutionRequest {
                user_message: message.clone(),
                ..request("with-context")
            };
            let result = submit(&agent, input, operation).await;
            assert!(
                matches!(result, Err(AgentError::InvalidInput(_))),
                "operation {operation}: {result:?}"
            );
            let written = storage.0.lock().unwrap().writes - writes;
            outcomes.push((
                result,
                provider.executions.load(Ordering::SeqCst),
                written,
                storage.snapshot().invocations.len(),
            ));
            agent.close(actor()).await.unwrap();
        }
        assert_eq!(outcomes[0], outcomes[1], "operation {operation}");
        let (_, executions, writes, saved) = &outcomes[1];
        assert_eq!(*executions, 0, "operation {operation}");
        assert_eq!((*writes, *saved), (0, 1), "operation {operation}");
    }
}
