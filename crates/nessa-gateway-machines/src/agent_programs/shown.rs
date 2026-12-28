use std::sync::Arc;

use nessa_catalog::application::CatalogSnapshot;
use nessa_contract_machines::shapes::{
    AgentCatalogStatus, AgentLaunchSource, AgentLaunchSourceChoice, AgentsListResult,
    AgentsNativeHooks,
};
use nessa_product_values::shapes::NativeHooksChoice;
use tokio::sync::watch;

use super::changes::ListingChanges;
use super::told;
use crate::agents::application::{
    CatalogWire, GatewayCatalog, LaunchSourceChoice, NativeHooksSelection, SharedHostRuntimes,
};
use crate::agents::infrastructure::{LaunchSourcePreferences, NativeHooksPreferences};

pub trait AgentsListing: Send + Sync {
    fn list(&self, snapshot: &CatalogSnapshot) -> Result<AgentsListResult, String>;
}

impl AgentsListing for AgentsListResult {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        serde_json::to_value(self)
            .and_then(serde_json::from_value)
            .map_err(|error| error.to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotListed {
    NoneConfigured,
    NotNow,
}

#[derive(Clone, Default)]
pub struct ShownAgents {
    pub runtimes: SharedHostRuntimes,
    pub gateway_catalog: GatewayCatalog,
    pub listing: Option<Arc<dyn AgentsListing>>,
    pub native_hooks: Option<Arc<NativeHooksPreferences>>,
    pub launch_sources: Option<Arc<LaunchSourcePreferences>>,
}

impl ShownAgents {
    pub(super) fn composed(&self) -> Result<AgentsListResult, NotListed> {
        self.composed_of().map(|(_, listed)| listed)
    }

    fn composed_of(&self) -> Result<(Arc<CatalogSnapshot>, AgentsListResult), NotListed> {
        let listing = self.listing.as_ref().ok_or(NotListed::NoneConfigured)?;
        let snapshot = self.gateway_catalog.current();
        match listing.list(&snapshot) {
            Ok(listed) => Ok((snapshot, listed)),
            Err(error) => {
                tracing::error!(%error, snapshot = snapshot.id().get(), "the agent catalog could not be listed from the current catalog snapshot");
                Err(NotListed::NotNow)
            }
        }
    }

    pub fn now(&self) -> Result<AgentsListResult, NotListed> {
        let (snapshot, composed) = self.composed_of()?;
        let hooks = self.native_hooks.as_ref();
        let hooks = hooks.map_or_else(NativeHooksSelection::off, |hooks| hooks.selection());
        let sources = self.launch_sources.as_ref();
        let sources = sources.map(|sources| sources.selection());
        let wire = self.gateway_catalog.wire_of(&snapshot);
        Ok(AgentsListResult {
            native_hooks: native_hooks(hooks),
            launch_sources: sources
                .unwrap_or_default()
                .choices()
                .map(|(agent, choice)| AgentLaunchSourceChoice {
                    agent: agent.name().into(),
                    source: match choice {
                        LaunchSourceChoice::Default => AgentLaunchSource::Default,
                        LaunchSourceChoice::Mock => AgentLaunchSource::Mock,
                    },
                })
                .collect(),
            runtimes: self
                .runtimes
                .0
                .statuses()
                .iter()
                .map(told::status)
                .collect(),
            catalog: catalog_status(&wire),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
            ..composed
        })
    }

    pub fn changes(&self) -> ListingChanges {
        ListingChanges::of(self)
    }

    pub(super) fn choice_changes(&self) -> Vec<watch::Receiver<u64>> {
        let hooks = self.native_hooks.as_ref().map(|hooks| hooks.changes());
        let sources = self.launch_sources.as_ref();
        hooks
            .into_iter()
            .chain(sources.map(|sources| sources.changes()))
            .collect()
    }
}

fn native_hooks(selection: NativeHooksSelection) -> AgentsNativeHooks {
    let choices = selection.choices().map(|(agent, enabled)| {
        let choice = if enabled {
            NativeHooksChoice::On
        } else {
            NativeHooksChoice::Off
        };
        (agent.name().to_owned(), choice.as_str().into())
    });
    serde_json::from_value(serde_json::Value::Object(choices.collect()))
        .expect("the contract names every agent whose own hooks can be allowed")
}

pub fn catalog_status(wire: &CatalogWire) -> AgentCatalogStatus {
    AgentCatalogStatus {
        revision: wire.revision,
        source: wire.source.into(),
        override_state: wire.override_state.into(),
        override_problem: wire.override_problem.clone(),
    }
}
