use super::*;
use nessa_agent_engine::agent_execution::subagents::{
    ChildFactory, PrepareFailure, PrepareRequest, PreparedChild,
};

pub async fn attached_agent(
    provider: Arc<dyn AgentProvider>,
    manager: SessionManager,
) -> Result<Agent, AgentError> {
    let agent = Agent::prepare(provider, manager, Arc::new(AcceptingAudit))
        .await
        .map_err(|error| error.cause().clone())?;
    let authorization =
        agent.authorize_attachment(AttachmentRequest::CallerRequested(close_action()))?;
    agent.start_attachment(authorization)?.wait().await?;
    Ok(agent)
}

pub struct NoChildFactory;

#[async_trait::async_trait]
impl ChildFactory for NoChildFactory {
    async fn prepare(&self, _: PrepareRequest) -> Result<PreparedChild, PrepareFailure> {
        panic!("this root fixture never prepares a child")
    }
}

pub fn capabilities() -> EffectiveCapabilities {
    capabilities_within(TokenLimits::new(1000, 100).unwrap())
}

pub fn capabilities_within(limits: TokenLimits) -> EffectiveCapabilities {
    capabilities_of("fixture", limits, None)
}

pub fn capabilities_thinking(model: &str) -> EffectiveCapabilities {
    let efforts = ReasoningDto {
        effort_levels: vec!["low".into(), "high".into()],
    };
    capabilities_of(model, TokenLimits::new(1000, 100).unwrap(), Some(efforts))
}

fn capabilities_of(
    model: &str,
    limits: TokenLimits,
    reasoning: Option<ReasoningDto>,
) -> EffectiveCapabilities {
    let thinks = reasoning.is_some();
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: model.into(),
            display_name: model.into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning,
            fast_mode: false,
            max_context_window_tokens: limits.max_context_window(),
            max_output_tokens: limits.max_output(),
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let text = Modalities::new(true, false, false).unwrap();
    EffectiveCapabilities::new(
        &model,
        BindingRestrictions::new(
            ModelFeatures::new(text, text, true, thinks, false),
            model.limits(),
        ),
        model.limits(),
    )
    .unwrap()
}

pub fn capabilities_ref() -> &'static EffectiveCapabilities {
    static CAPABILITIES: std::sync::OnceLock<EffectiveCapabilities> = std::sync::OnceLock::new();
    CAPABILITIES.get_or_init(capabilities)
}
