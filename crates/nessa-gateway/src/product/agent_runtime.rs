use super::socket::{failure, failure_with_details, success, LaunchSourceCaller};
use super::state::ProductRouteState;
use crate::agents::application::{
    CandidateRefusal, ExecutablePin, HostRuntimes, LaunchSourceChange, LaunchSourceSetting,
    RuntimeCommandRefusal,
};
use crate::agents::infrastructure::{LaunchSourceError, LaunchSourcePreferences};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    AgentRuntimeGeneration, AgentRuntimeInvalidReason, AgentRuntimeState, AgentRuntimeStatus,
    AgentsRecheckRuntimesParams, AgentsRecheckRuntimesResult, AgentsRuntimeStatusResult,
    AgentsSetExecutablePathParams, AgentsSetExecutablePathResult, MAX_EXECUTABLE_PATH_BYTES,
    MAX_RUNTIME_REQUEST_ID_BYTES,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::agents::runtimes::{self, InvalidReason, RuntimeState};
use nessa_types::agents::AgentId;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

pub(super) fn runtime_status(state: &ProductRouteState, frame: RequestFrame) -> OutgoingMessage {
    if frame.params != json!({}) {
        return failure(&frame.id, "invalid_request");
    }
    let wire = state.agents.gateway_catalog.wire();
    success(
        &frame.id,
        &AgentsRuntimeStatusResult {
            agents: state
                .agents
                .runtimes
                .0
                .statuses()
                .iter()
                .map(wire_status)
                .collect(),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
        },
    )
}

pub(super) fn recheck_runtimes(state: &ProductRouteState, frame: RequestFrame) -> OutgoingMessage {
    if frame
        .params
        .get("agent")
        .is_some_and(serde_json::Value::is_null)
    {
        return failure(&frame.id, "invalid_request");
    }
    let Ok(params) = serde_json::from_value::<AgentsRecheckRuntimesParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    if !request_id_fits(&params.request_id) {
        return failure(&frame.id, "invalid_request");
    }
    let agent = match params.agent.as_deref().map(AgentId::parse) {
        None => None,
        Some(Some(agent)) => Some(agent),
        Some(None) => return failure(&frame.id, "invalid_request"),
    };
    let runtimes = &state.agents.runtimes.0;
    let covered: Vec<AgentId> = agent.map_or_else(|| AgentId::ALL.to_vec(), |agent| vec![agent]);
    if covered
        .iter()
        .all(|agent| runtimes.status(*agent).state == RuntimeState::Managed)
    {
        return failure(&frame.id, RuntimeCommandRefusal::Managed.code());
    }
    if let Err(wait) = state
        .agents
        .recheck_budget
        .take(nessa_timer::clock::now())
    {
        return failure_with_details(
            &frame.id,
            "rate_limited",
            json!({ "retryAfterMs": u64::try_from(wait.as_millis()).unwrap_or(u64::MAX) }),
        );
    }
    match runtimes.recheck(agent) {
        Ok(generations) => success(
            &frame.id,
            &AgentsRecheckRuntimesResult {
                generations: generations
                    .into_iter()
                    .map(|(agent, generation)| AgentRuntimeGeneration {
                        agent: agent.name().into(),
                        generation,
                    })
                    .collect(),
                gateway_epoch: state.agents.gateway_catalog.wire().gateway_epoch,
            },
        ),
        Err(refusal) => failure(&frame.id, refusal.code()),
    }
}

enum PinRefusal {
    Invalid(InvalidReason),
    Managed,
    Unavailable,
    Unrepresentable,
    Stored(LaunchSourceError),
}

pub(super) async fn set_executable_path(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<AgentsSetExecutablePathParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let path_fits = params.path.as_ref().is_none_or(|path| {
        !path.is_empty()
            && path.len() <= MAX_EXECUTABLE_PATH_BYTES
            && path.starts_with('/')
            && !path.contains('\0')
    });
    let agent = AgentId::parse(&params.agent);
    let (true, true, Some(agent)) = (request_id_fits(&params.request_id), path_fits, agent) else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(sources) = state.agents.launch_sources.clone() else {
        return failure(&frame.id, "conversations_not_configured");
    };
    let runtimes = state.agents.runtimes.0.clone();
    if runtimes.status(agent).state == RuntimeState::Managed {
        return failure(&frame.id, RuntimeCommandRefusal::Managed.code());
    }
    let caller = LaunchSourceCaller::of(state, session);
    let change = move |pin| LaunchSourceChange {
        agent,
        setting: LaunchSourceSetting::Pin(pin),
        request_id: params.request_id,
        organization_id: caller.organization_id,
        principal_id: caller.principal_id,
        surface_id: caller.surface_id,
        caller_kind: caller.caller_kind,
    };
    let path = params.path;
    let stored = tokio::task::spawn_blocking(move || {
        pin_executable(runtimes.as_ref(), &sources, agent, path.as_deref(), change)
            .map(|()| runtimes.status(agent))
    })
    .await;
    match stored {
        Ok(Ok(status)) => {
            let wire = state.agents.gateway_catalog.wire();
            success(
                &frame.id,
                &AgentsSetExecutablePathResult {
                    status: wire_status(&status),
                    snapshot_id: wire.snapshot_id,
                    gateway_epoch: wire.gateway_epoch,
                },
            )
        }
        Ok(Err(PinRefusal::Invalid(reason))) => failure_with_details(
            &frame.id,
            "agent_executable_invalid",
            json!({ "reason": wire_reason(reason) }),
        ),
        Ok(Err(PinRefusal::Managed)) => failure(&frame.id, RuntimeCommandRefusal::Managed.code()),
        Ok(Err(PinRefusal::Unrepresentable)) => failure(&frame.id, "invalid_request"),
        Ok(Err(PinRefusal::Stored(LaunchSourceError::RequestReused))) => {
            failure(&frame.id, "request_reused")
        }
        Ok(Err(PinRefusal::Stored(LaunchSourceError::Storage))) => {
            failure(&frame.id, "agent_runtime_storage_failed")
        }
        Ok(Err(PinRefusal::Stored(LaunchSourceError::Audit))) => {
            failure(&frame.id, "agent_runtime_audit_failed")
        }
        Ok(Err(PinRefusal::Stored(LaunchSourceError::NotOffered))) => {
            failure(&frame.id, "invalid_request")
        }
        Ok(Err(PinRefusal::Unavailable)) | Err(_) => {
            failure(&frame.id, RuntimeCommandRefusal::Unavailable.code())
        }
    }
}

fn pin_executable(
    runtimes: &dyn HostRuntimes,
    sources: &Arc<LaunchSourcePreferences>,
    agent: AgentId,
    path: Option<&str>,
    change: impl FnOnce(Option<ExecutablePin>) -> LaunchSourceChange,
) -> Result<(), PinRefusal> {
    let pin = match path {
        None => None,
        Some(path) => {
            let facts = runtimes
                .validate_candidate(agent, Path::new(path))
                .map_err(|refusal| match refusal {
                    CandidateRefusal::Invalid(reason) => PinRefusal::Invalid(reason),
                    CandidateRefusal::Managed => PinRefusal::Managed,
                    CandidateRefusal::Unavailable => PinRefusal::Unavailable,
                })?;
            Some(ExecutablePin::new(&facts.executable).ok_or(PinRefusal::Unrepresentable)?)
        }
    };
    let stored = sources.set(change(pin));
    if !matches!(
        stored,
        Err(LaunchSourceError::RequestReused | LaunchSourceError::NotOffered)
    ) {
        runtimes.after_pin_change(agent);
    }
    stored.map(|_| ()).map_err(PinRefusal::Stored)
}

fn request_id_fits(request_id: &str) -> bool {
    !request_id.is_empty() && request_id.len() <= MAX_RUNTIME_REQUEST_ID_BYTES
}

pub(super) fn wire_status(status: &runtimes::AgentRuntimeStatus) -> AgentRuntimeStatus {
    AgentRuntimeStatus {
        agent: status.agent.name().into(),
        state: wire_state(status.state),
        provisional: status.provisional,
        pinned: status.pinned,
        path: status.path.clone(),
        version: status.version.clone(),
        required: status.required.clone(),
        newer_path: status.newer_path.clone(),
        invalid_reason: status.invalid_reason.map(wire_reason),
        install_command: status.install_command.clone(),
        update_command: status.update_command.clone(),
        generation: status.generation,
    }
}

fn wire_state(state: RuntimeState) -> AgentRuntimeState {
    match state {
        RuntimeState::Resolving => AgentRuntimeState::Resolving,
        RuntimeState::Ready => AgentRuntimeState::Ready,
        RuntimeState::Missing => AgentRuntimeState::Missing,
        RuntimeState::Unresolved => AgentRuntimeState::Unresolved,
        RuntimeState::Outdated => AgentRuntimeState::Outdated,
        RuntimeState::Blocked => AgentRuntimeState::Blocked,
        RuntimeState::Shadowed => AgentRuntimeState::Shadowed,
        RuntimeState::Invalid => AgentRuntimeState::Invalid,
        RuntimeState::Managed => AgentRuntimeState::Managed,
    }
}

fn wire_reason(reason: InvalidReason) -> AgentRuntimeInvalidReason {
    match reason {
        InvalidReason::PinnedMissing => AgentRuntimeInvalidReason::PinnedMissing,
        InvalidReason::NotRegularFile => AgentRuntimeInvalidReason::NotRegularFile,
        InvalidReason::NotExecutable => AgentRuntimeInvalidReason::NotExecutable,
        InvalidReason::UnsafeFolder => AgentRuntimeInvalidReason::UnsafeFolder,
        InvalidReason::TemporaryFolder => AgentRuntimeInvalidReason::TemporaryFolder,
        InvalidReason::UnsupportedShim => AgentRuntimeInvalidReason::UnsupportedShim,
        InvalidReason::VersionUnreadable => AgentRuntimeInvalidReason::VersionUnreadable,
    }
}
