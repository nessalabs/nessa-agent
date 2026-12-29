use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    AgentsApplyLaunchSources, AgentsCheckRuntimes, AgentsList, AgentsListDetails,
    AgentsListRuntimes, AgentsSetEnabled, AgentsSetExecutablePath, AgentsSetLaunchSource,
    AgentsSetNativeHooks, AgentsUpdateRuntimes,
};
use nessa_contract_machines::methods::{
    AgentsApplyLaunchSourcesError, AgentsCheckRuntimesError, AgentsListDetailsError,
    AgentsListError, AgentsListRuntimesError, AgentsSetEnabledError, AgentsSetExecutablePathError,
    AgentsSetLaunchSourceError, AgentsSetNativeHooksError, AgentsUpdateRuntimesError,
};
use nessa_contract_machines::{
    limits::{
        MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES, MAX_NATIVE_HOOKS_REQUEST_ID_BYTES,
        MAX_RUNTIME_REQUEST_ID_BYTES,
    },
    shapes::{
        AgentLaunchSource, AgentRuntimeGeneration, AgentsApplyLaunchSourcesParams,
        AgentsApplyLaunchSourcesResult, AgentsCheckRuntimesParams, AgentsCheckRuntimesResult,
        AgentsListDetailsResult, AgentsListResult, AgentsListRuntimesResult,
        AgentsSetEnabledParams, AgentsSetEnabledResult, AgentsSetExecutablePathParams,
        AgentsSetExecutablePathResult, AgentsSetLaunchSourceParams, AgentsSetLaunchSourceResult,
        AgentsSetNativeHooksParams, AgentsSetNativeHooksResult, AgentsUpdateRuntimesParams,
        AgentsUpdateRuntimesResult,
    },
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_types::agents::runtimes::RuntimeState;
use nessa_types::agents::AgentId;
use tokio::sync::Mutex;

use crate::agents::application::{
    pin_executable, AgentReadinessCache, CallerKindSource, CommandInitiator, EnablementCommand,
    EnablementCommands, ExecutablePin, LaunchSourceChange, LaunchSourceChoice, LaunchSourceSetting,
    NativeHooksAgent, NativeHooksChange, RecheckCommands, StandardSignIns, UpdateCommand,
    UpdateCommands,
};

mod changes;
mod describe;
mod follow;
mod readings;
mod refusals;
mod restart;
mod shown;
mod told;

pub use changes::ListingChanges;
pub use describe::describe;
pub use follow::{Agents, AgentsFollow};
pub use restart::{GatewayRestart, RestartEnded, RestartHold};
pub use shown::{catalog_status, AgentsListing, NotListed, ShownAgents};

pub struct AgentProgramsParts {
    pub shown: ShownAgents,
    pub readiness: Arc<AgentReadinessCache>,
    pub standard_sign_ins: Option<Arc<StandardSignIns>>,
    pub enablements: Option<Arc<EnablementCommands>>,
    pub updates: Option<Arc<UpdateCommands>>,
    pub restart: Option<Arc<dyn GatewayRestart>>,
    pub caller_kinds: Arc<dyn CallerKindSource>,
}

pub struct AgentProgramsArea {
    parts: AgentProgramsParts,
    rechecks: Arc<RecheckCommands>,
    applying: Mutex<()>,
}

impl AgentProgramsArea {
    pub fn new(parts: AgentProgramsParts) -> Self {
        let rechecks = RecheckCommands::default();
        if let Some(sign_ins) = &parts.standard_sign_ins {
            rechecks.follow(sign_ins.clone());
        }
        Self {
            parts,
            rechecks: Arc::new(rechecks),
            applying: Mutex::new(()),
        }
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AgentsList, _>(&area)
            .on::<AgentsListDetails, _>(&area)
            .on::<AgentsListRuntimes, _>(&area)
            .on::<AgentsCheckRuntimes, _>(&area)
            .on::<AgentsUpdateRuntimes, _>(&area)
            .on::<AgentsSetExecutablePath, _>(&area)
            .on::<AgentsSetEnabled, _>(&area)
            .on::<AgentsSetNativeHooks, _>(&area)
            .on::<AgentsSetLaunchSource, _>(&area)
            .on::<AgentsApplyLaunchSources, _>(&area)
    }

    fn initiator(&self, caller: &Caller) -> CommandInitiator {
        let context = caller.session().context();
        let principal = context.principal_id().as_str();
        CommandInitiator {
            organization_id: context.organization_id().as_str().to_owned(),
            principal_id: principal.to_owned(),
            surface_id: context.credential_id().as_str().to_owned(),
            caller_kind: self.parts.caller_kinds.caller_kind(principal).to_owned(),
        }
    }

    fn launch_change(
        &self,
        caller: &Caller,
        agent: AgentId,
        request_id: String,
        setting: LaunchSourceSetting,
        asked: Option<String>,
    ) -> LaunchSourceChange {
        let by = self.initiator(caller);
        LaunchSourceChange {
            agent,
            setting,
            asked,
            request_id,
            organization_id: by.organization_id,
            principal_id: by.principal_id,
            surface_id: by.surface_id,
            caller_kind: by.caller_kind,
        }
    }
}

const fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn known<E>(agent: &str) -> Result<AgentId, Refused<E>> {
    AgentId::parse(agent).ok_or(invalid())
}

fn within<E>(request_id: &str, most: usize) -> Result<(), Refused<E>> {
    if request_id.is_empty() || request_id.len() > most {
        return Err(invalid());
    }
    Ok(())
}

async fn unblocked<T, E, R>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, Refused<R>>
where
    T: Send + 'static,
    E: Send + 'static,
    Refused<R>: From<E>,
{
    match nessa_telemetry::blocking(work).await {
        Ok(answered) => Ok(answered?),
        Err(_) => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
    }
}

#[async_trait]
impl Handle<AgentsList> for AgentProgramsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AgentsListResult, Refused<AgentsListError>> {
        Ok(self.parts.shown.now()?)
    }
}

#[async_trait]
impl Handle<AgentsListDetails> for AgentProgramsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AgentsListDetailsResult, Refused<AgentsListDetailsError>> {
        Ok(describe(&self.parts.shown.gateway_catalog))
    }
}

#[async_trait]
impl Handle<AgentsListRuntimes> for AgentProgramsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AgentsListRuntimesResult, Refused<AgentsListRuntimesError>> {
        self.parts.readiness.refresh();
        if let Some(sign_ins) = &self.parts.standard_sign_ins {
            sign_ins.status_read();
        }
        let wire = self.parts.shown.gateway_catalog.wire();
        let statuses = self.parts.shown.runtimes.0.statuses();
        Ok(AgentsListRuntimesResult {
            items: statuses.iter().map(told::status).collect(),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
        })
    }
}

#[async_trait]
impl Handle<AgentsCheckRuntimes> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsCheckRuntimesParams,
    ) -> Result<AgentsCheckRuntimesResult, Refused<AgentsCheckRuntimesError>> {
        within(&params.request_id, MAX_RUNTIME_REQUEST_ID_BYTES)?;
        let agent = params.agent.as_deref().map(known).transpose()?;
        let principal = caller.session().context().principal_id();
        let principal = principal.as_str().to_owned();
        let (runtimes, rechecks) = (self.parts.shown.runtimes.0.clone(), self.rechecks.clone());
        let started = unblocked(move || {
            let now = nessa_timer::clock::now();
            rechecks.recheck(
                runtimes.as_ref(),
                &principal,
                &params.request_id,
                agent,
                now,
            )
        })
        .await?;
        Ok(AgentsCheckRuntimesResult {
            generations: generations(started),
            gateway_epoch: self.parts.shown.gateway_catalog.wire().gateway_epoch,
        })
    }
}

fn generations(started: Vec<(AgentId, u64)>) -> Vec<AgentRuntimeGeneration> {
    let named = |(agent, generation): (AgentId, u64)| AgentRuntimeGeneration {
        agent: agent.name().into(),
        generation,
    };
    started.into_iter().map(named).collect()
}

#[async_trait]
impl Handle<AgentsUpdateRuntimes> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsUpdateRuntimesParams,
    ) -> Result<AgentsUpdateRuntimesResult, Refused<AgentsUpdateRuntimesError>> {
        within(&params.request_id, MAX_RUNTIME_REQUEST_ID_BYTES)?;
        let agent = params.agent.as_deref().map(known).transpose()?;
        let updates = self.parts.updates.clone();
        let updates = updates.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let gateway_epoch = self.parts.shown.gateway_catalog.wire().gateway_epoch;
        let command = UpdateCommand {
            agent,
            request_id: params.request_id,
            initiator: self.initiator(caller),
            gateway_epoch: gateway_epoch.clone(),
        };
        let runtimes = self.parts.shown.runtimes.0.clone();
        let started = unblocked(move || updates.start(&runtimes, &command)).await?;
        Ok(AgentsUpdateRuntimesResult {
            generations: generations(started),
            gateway_epoch,
        })
    }
}

#[async_trait]
impl Handle<AgentsSetExecutablePath> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsSetExecutablePathParams,
    ) -> Result<AgentsSetExecutablePathResult, Refused<AgentsSetExecutablePathError>> {
        within(&params.request_id, MAX_RUNTIME_REQUEST_ID_BYTES)?;
        let agent = known(&params.agent)?;
        let asked = params.path.as_deref().map(Path::new);
        let pin = asked.map(|path| ExecutablePin::new(path).ok_or(invalid()));
        let pin = pin.transpose()?;
        let catalog = self.parts.shown.gateway_catalog.clone();
        let snapshot = catalog.current();
        let described = snapshot.agents().described(agent);
        if pin.is_some() && described.is_some_and(|entry| entry.standard().is_some()) {
            return Err(invalid());
        }
        let runtimes = self.parts.shown.runtimes.0.clone();
        let Some(sources) = self.parts.shown.launch_sources.clone() else {
            let managed = runtimes.status(agent).state == RuntimeState::Managed;
            return Err(if managed {
                Refused::Because(AgentsSetExecutablePathError::AgentRuntimeManaged)
            } else {
                Refused::Shared(SharedRefusal::NotSupported)
            });
        };
        let cleared = LaunchSourceSetting::Pin(None);
        let change = self.launch_change(caller, agent, params.request_id, cleared, params.path);
        let (status, wire) = unblocked(move || {
            let to = |pin| LaunchSourceChange {
                setting: LaunchSourceSetting::Pin(pin),
                ..change.clone()
            };
            pin_executable(runtimes.as_ref(), sources.as_ref(), agent, pin.as_ref(), to)
                .map(|status| (status, catalog.wire()))
        })
        .await?;
        Ok(AgentsSetExecutablePathResult {
            status: told::status(&status),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
        })
    }
}

fn is_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[async_trait]
impl Handle<AgentsSetEnabled> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsSetEnabledParams,
    ) -> Result<AgentsSetEnabledResult, Refused<AgentsSetEnabledError>> {
        within(&params.request_id, MAX_RUNTIME_REQUEST_ID_BYTES)?;
        let agent = known(&params.agent)?;
        let digest = params.if_launch_digest;
        if !digest.as_deref().map_or(!params.enabled, is_digest) {
            return Err(invalid());
        }
        let enablements = self.parts.enablements.clone();
        let enablements = enablements.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let command = EnablementCommand {
            agent,
            enabled: params.enabled,
            launch_digest: digest.filter(|_| params.enabled),
            gateway_epoch: self.parts.shown.gateway_catalog.wire().gateway_epoch,
            request_id: params.request_id,
            initiator: self.initiator(caller),
        };
        let outcome = unblocked(move || enablements.set(&command)).await?;
        Ok(AgentsSetEnabledResult {
            agent: outcome.agent.name().into(),
            enabled: outcome.enabled,
            snapshot_id: outcome.snapshot,
            gateway_epoch: outcome.gateway_epoch,
        })
    }
}

#[async_trait]
impl Handle<AgentsSetNativeHooks> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsSetNativeHooksParams,
    ) -> Result<AgentsSetNativeHooksResult, Refused<AgentsSetNativeHooksError>> {
        within(&params.request_id, MAX_NATIVE_HOOKS_REQUEST_ID_BYTES)?;
        let hooks = self.parts.shown.native_hooks.as_ref();
        let hooks = hooks.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let agent = NativeHooksAgent::named(params.agent.as_str()).ok_or(invalid())?;
        let by = self.initiator(caller);
        let change = NativeHooksChange {
            agent,
            enabled: params.enabled,
            request_id: params.request_id.clone(),
            organization_id: by.organization_id,
            principal_id: by.principal_id,
            surface_id: by.surface_id,
            caller_kind: by.caller_kind,
        };
        let selection = hooks.set(change).await?;
        Ok(AgentsSetNativeHooksResult {
            request_id: params.request_id,
            agent: params.agent,
            enabled: selection.get(agent),
        })
    }
}

#[async_trait]
impl Handle<AgentsSetLaunchSource> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsSetLaunchSourceParams,
    ) -> Result<AgentsSetLaunchSourceResult, Refused<AgentsSetLaunchSourceError>> {
        within(&params.request_id, MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES)?;
        let sources = self.parts.shown.launch_sources.clone();
        let sources = sources.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let agent = known(&params.agent)?;
        let source = match params.source {
            AgentLaunchSource::Default => LaunchSourceChoice::Default,
            AgentLaunchSource::Mock => LaunchSourceChoice::Mock,
        };
        let change = self.launch_change(caller, agent, params.request_id, source.into(), None);
        let applied = unblocked(move || sources.set(change)).await?;
        Ok(AgentsSetLaunchSourceResult { applied })
    }
}

#[async_trait]
impl Handle<AgentsApplyLaunchSources> for AgentProgramsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentsApplyLaunchSourcesParams,
    ) -> Result<AgentsApplyLaunchSourcesResult, Refused<AgentsApplyLaunchSourcesError>> {
        within(&params.request_id, MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES)?;
        let restarting = self.apply_launch_sources(caller, params.request_id).await?;
        Ok(AgentsApplyLaunchSourcesResult { restarting })
    }
}
