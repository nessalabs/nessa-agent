use crate::support::*;
use nessa_agent_domain::{
    agent_execution::{
        executions::MessageKind,
        sessions::{ExecutionSessionId, SessionId},
    },
    effective_capabilities::value_objects::{BindingRestrictions, EffectiveCapabilities},
    model_metadata::value_objects::{Modalities, ModelFeatures},
};
use nessa_agent_ports::agent_execution::{
    executions::ExecutionUpdate,
    providers::{
        contract_tests::{agent_program_contract, ProgramHarness},
        stand_in::{Conduct, StandInAgent, WORKING},
        AgentProvider, ExecutionEventStream, HarnessHostIdentity, OpenedProviderSession,
        ProviderIdentity, ProviderObservationFuture, ProviderOpenControl, ProviderOpenFuture,
        ProviderOpenRequest,
    },
};
use nessa_agent_ports::dto::{ModalitiesDto, ModelMetadataDto};
use nessa_away::{application::Place, infrastructure::AwayProvider};
use std::sync::Arc;
use tokio::sync::watch;

fn capabilities() -> EffectiveCapabilities {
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
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 200_000,
            max_output_tokens: 1_000,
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
            ModelFeatures::new(text, text, true, false, false),
            model.limits(),
        ),
        model.limits(),
    )
    .unwrap()
}

struct WithoutSteps {
    provider: AwayProvider,
    _world: World,
}

fn is_step(update: &ExecutionUpdate) -> bool {
    match update {
        ExecutionUpdate::Tool(_) => true,
        ExecutionUpdate::Message(chunk) => chunk.kind() == MessageKind::Thought,
        _ => false,
    }
}

struct Said(Box<dyn ExecutionEventStream>);

impl ExecutionEventStream for Said {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async {
            loop {
                match self.0.next().await {
                    Ok(Some(event)) if is_step(event.update()) => {}
                    other => return other,
                }
            }
        })
    }
}

impl AgentProvider for WithoutSteps {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.provider.harness_host_identity()
    }
    fn identity(&self) -> ProviderIdentity {
        self.provider.identity()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.provider.capabilities()
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            let opened = self.provider.open(request).await?;
            Ok(OpenedProviderSession {
                session: opened.session,
                events: Box::new(Said(opened.events)),
            })
        })
    }
}

struct Elsewhere;

impl ProgramHarness for Elsewhere {
    fn program(&self, conduct: Conduct) -> Arc<dyn AgentProvider> {
        let world = World::without_moves();
        let does = match conduct {
            Conduct::Answers => Does::Echoes,
            Conduct::Stalls => Does::Runs,
            Conduct::Dies => Does::Fails("it is gone"),
            Conduct::Malformed => Does::Garbage,
            Conduct::LosesAnswer => Does::FailsAfter(WORKING),
        };
        *world.cloud.far.always.lock().unwrap() = Some(does);
        let aways = world.aways.clone();
        let ask = world.ask(THREAD, Place::New);
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(aways.admit(ask))
        })
        .unwrap();
        Arc::new(WithoutSteps {
            provider: AwayProvider::new(
                Arc::new(StandInAgent::new(capabilities())),
                aways,
                THREAD.into(),
                "claude".into(),
            ),
            _world: world,
        })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_program_004_away_thread() {
    agent_program_contract(&Elsewhere).await;
}

#[tokio::test]
async fn spec_away_003_a_thread_elsewhere_can_be_closed_and_opened_again() {
    let world = World::without_moves();
    let ask = world.ask(THREAD, Place::New);
    world.aways.admit(ask).await.unwrap();
    let agent = Arc::new(StandInAgent::new(capabilities()));
    let provider = AwayProvider::new(agent, world.aways.clone(), THREAD.into(), "claude".into());
    let (_stop, stopped) = watch::channel(None);
    let opens = |restore: Option<ExecutionSessionId>| {
        let provider = &provider;
        let asked = ProviderOpenRequest::new(
            SessionId::new(THREAD).unwrap(),
            restore,
            ProviderOpenControl::new(stopped.clone()),
        );
        async move {
            provider
                .open(asked)
                .await
                .map(|opened| opened.session)
                .unwrap()
        }
    };
    let first = opens(None).await;
    assert!(first.operation_capabilities().session_resume());
    let id = first.id().clone();
    drop(first);
    assert_eq!(opens(Some(id.clone())).await.id(), &id);
}
