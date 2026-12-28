use super::super::agent::{
    catalog_provider, image_limits_for, launch_environment, offered_modes, AgentsConfig,
    StartedSources,
};
use super::super::keyed_profile::keyed;
use crate::agents::infrastructure::AgentLaunchFiles;
use crate::core::RunError;
use nessa_contract_machines::shapes::{AgentModelOption, AgentOption, AgentsListResult};
use nessa_product_values::shapes::{
    ApprovalMode as WireApprovalMode, ApprovalModeChoice as WireApprovalModeChoice,
};
use nessa_sdk::providers::{ApprovalMode, ApprovalModeChoice};
use nessa_sdk::EffortLevel;
use nessa_types::agents::AgentId;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub(super) fn launch_files(
    agents: Option<&AgentsConfig>,
    unavailable: &HashSet<AgentId>,
    captured: &nessa_gateway_machines::agents::application::Capture,
) -> HashMap<AgentId, AgentLaunchFiles> {
    agents
        .map(|agents| {
            agents
                .agents()
                .into_iter()
                .filter(|(id, _)| !unavailable.contains(id))
                .map(|(id, runtime)| {
                    (
                        id,
                        AgentLaunchFiles {
                            command: runtime.command.executable().to_owned(),
                            paths: runtime.paths(),
                            environment: launch_environment(id, captured),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) struct ComposedAgentsListing {
    gateway: nessa_gateway_machines::agents::application::GatewayCatalog,
    defaults: Vec<(AgentId, String, bool)>,
    selected: AgentId,
    started_sources: Arc<StartedSources>,
}

impl ComposedAgentsListing {
    pub(super) fn new(
        gateway: nessa_gateway_machines::agents::application::GatewayCatalog,
        config: &AgentsConfig,
        configured: &HashSet<AgentId>,
        selected: AgentId,
        keyed_models: &[(AgentId, String)],
        started_sources: Arc<StartedSources>,
    ) -> Result<Self, RunError> {
        let defaults = nessa_types::agents::vendors::ids()
            .filter(|agent| configured.contains(agent))
            .map(|agent| {
                let keyed_model = keyed_models
                    .iter()
                    .find(|(keyed_agent, _)| *keyed_agent == agent);
                let default_model = match keyed(agent) {
                    Some(spec) => keyed_model.map(|(_, model)| model.clone()).ok_or_else(|| {
                        RunError::Agent(format!("{} profile missing", spec.descriptor.display_name))
                    })?,
                    None => config
                        .runtime(agent)
                        .map(|runtime| runtime.model.clone())
                        .ok_or_else(|| RunError::Agent("agent runtime missing".into()))?,
                };
                let one_model =
                    keyed(agent).is_some_and(|spec| !spec.launch.model_per_conversation);
                Ok((agent, default_model, one_model))
            })
            .collect::<Result<Vec<_>, RunError>>()?;
        Ok(Self {
            gateway,
            defaults,
            selected,
            started_sources,
        })
    }

    pub(super) fn compiled_defaults(
        self,
        start: &nessa_catalog::application::CatalogSnapshot,
    ) -> Result<Self, RunError> {
        for (agent, default_model, _) in &self.defaults {
            let provider = catalog_provider(*agent, start);
            if start.added_by_override(provider, default_model) {
                return Err(RunError::Agent(format!(
                    "default model {default_model} is added by override.json; a configured default must be a compiled catalog model"
                )));
            }
        }
        Ok(self)
    }
}

impl nessa_gateway_machines::agent_programs::AgentsListing for ComposedAgentsListing {
    fn list(
        &self,
        snapshot: &nessa_catalog::application::CatalogSnapshot,
    ) -> Result<AgentsListResult, String> {
        let wire = self.gateway.wire_of(snapshot);
        let models = snapshot.models().models();
        let standard = snapshot.agents().listed().filter_map(|entry| {
            let enabled = entry.standard()?.enabled()?;
            Some((entry.id(), enabled.model.clone(), false))
        });
        let agents = self
            .defaults
            .iter()
            .filter(|(agent, _, _)| snapshot.agents().get(*agent).is_some())
            .cloned()
            .chain(standard)
            .map(|(agent, configured_model, one_model)| {
                let provider = catalog_provider(agent, snapshot);
                let default_model = &match snapshot.account_default(agent) {
                    Some(own)
                        if !snapshot.offered(provider, &configured_model)
                            || snapshot.unlisted(provider, &configured_model) =>
                    {
                        own.to_owned()
                    }
                    _ => configured_model,
                };
                let options = models
                    .iter()
                    .filter(|model| {
                        model.provider == provider
                            && (!one_model || &model.model_id == default_model)
                            && (&model.model_id == default_model
                                || snapshot.offered(provider, &model.model_id))
                    })
                    .map(|model| {
                        let modes = offered_modes(agent, snapshot, &model.model_id);
                        let effort_levels = model
                            .reasoning
                            .as_ref()
                            .map(|reasoning| reasoning.effort_levels.clone())
                            .unwrap_or_default();
                        AgentModelOption {
                            model_id: model.model_id.clone(),
                            display_name: model.display_name.clone(),
                            max_context_window_tokens: u64::from(model.max_context_window_tokens),
                            reasoning: model.reasoning.is_some(),
                            image_input: image_limits_for(snapshot, agent, &model.model_id)
                                .is_some(),
                            approval_modes: modes.into_iter().map(wire_mode_choice).collect(),
                            start_levels: effort_levels
                                .iter()
                                .filter(|level| {
                                    EffortLevel::new((*level).clone())
                                        .is_ok_and(|level| level.starts())
                                })
                                .cloned()
                                .collect(),
                            effort_levels,
                            fast_mode: model.fast_mode,
                            unlisted: snapshot.unlisted(provider, &model.model_id).then_some(true),
                        }
                    })
                    .collect::<Vec<_>>();
                if !options.iter().any(|model| &model.model_id == default_model) {
                    return Err(format!(
                        "default model {default_model} missing from {provider} catalog"
                    ));
                }
                Ok(AgentOption {
                    agent: agent.name().into(),
                    default_model: default_model.clone(),
                    models: options,
                    launch_source: wire_started_source(self.started_sources.get(agent)),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let default_agent = agents
            .iter()
            .find(|option| option.agent == self.selected.name())
            .or_else(|| agents.first())
            .map(|option| option.agent.clone())
            .ok_or_else(|| "the catalog lists no configured agent".to_owned())?;
        Ok(AgentsListResult {
            items: agents,
            default_agent,
            native_hooks: serde_json::from_value(
                crate::agents::application::NativeHooksAgent::all()
                    .map(|agent| {
                        (
                            nessa_types::agents::vendors::named_back(agent.name()),
                            serde_json::json!("off"),
                        )
                    })
                    .collect::<serde_json::Map<_, _>>()
                    .into(),
            )
            .map_err(|error| error.to_string())?,
            launch_sources: Vec::new(),
            runtimes: Vec::new(),
            catalog: nessa_gateway_machines::agent_programs::catalog_status(&wire),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
        })
    }
}

fn wire_started_source(
    started: crate::agents::application::StartedSource,
) -> nessa_contract_machines::shapes::AgentStartedSource {
    use crate::agents::application::StartedSource;
    use nessa_contract_machines::shapes::AgentStartedSource;
    match started {
        StartedSource::Default => AgentStartedSource::Default,
        StartedSource::Mock => AgentStartedSource::Mock,
        StartedSource::MockMissing => AgentStartedSource::MockMissing,
    }
}

fn wire_mode_choice(choice: ApprovalModeChoice) -> WireApprovalModeChoice {
    WireApprovalModeChoice {
        id: match choice.id {
            ApprovalMode::Ask => WireApprovalMode::Ask,
            ApprovalMode::Auto => WireApprovalMode::Auto,
            ApprovalMode::Full => WireApprovalMode::Full,
        },
        name: choice.name.into(),
        description: choice.description.into(),
    }
}
