use super::socket::{failure, failure_with_details, success, LaunchSourceCaller};
use super::state::ProductRouteState;
use crate::agents::application::{
    pin_executable, ExecutablePin, LaunchSourceChange, LaunchSourceSetting, PinRefusal,
    PinStoreFailure, RecheckRefusal, RuntimeCommandRefusal,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    AgentRuntimeGeneration, AgentRuntimeInvalidReason, AgentRuntimeState, AgentRuntimeStatus,
    AgentsRecheckRuntimesParams, AgentsRecheckRuntimesResult, AgentsRuntimeStatusResult,
    AgentsSetExecutablePathParams, AgentsSetExecutablePathResult, MAX_RUNTIME_REQUEST_ID_BYTES,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::agents::runtimes::{self, InvalidReason, RuntimeState};
use nessa_types::agents::AgentId;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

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

pub(super) async fn recheck_runtimes(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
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
    let runtimes = state.agents.runtimes.0.clone();
    let rechecks = state.agents.rechecks.clone();
    let principal = session.context().principal_id().as_str().to_owned();
    let request_id = params.request_id;
    let answered = tokio::task::spawn_blocking(move || {
        rechecks.recheck(
            runtimes.as_ref(),
            &principal,
            &request_id,
            agent,
            nessa_timer::clock::now(),
        )
    })
    .await;
    match answered {
        Ok(Ok(generations)) => success(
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
        Ok(Err(RecheckRefusal::RateLimited(wait))) => failure_with_details(
            &frame.id,
            "rate_limited",
            json!({ "retryAfterMs": whole_milliseconds(wait) }),
        ),
        Ok(Err(RecheckRefusal::Managed)) => {
            failure(&frame.id, RuntimeCommandRefusal::Managed.code())
        }
        Ok(Err(RecheckRefusal::RequestReused)) => failure(&frame.id, "request_reused"),
        Ok(Err(RecheckRefusal::Unavailable)) | Err(_) => {
            failure(&frame.id, RuntimeCommandRefusal::Unavailable.code())
        }
    }
}

fn whole_milliseconds(wait: Duration) -> u64 {
    u64::try_from(wait.as_nanos().div_ceil(1_000_000))
        .unwrap_or(u64::MAX)
        .max(1)
}

pub(super) async fn set_executable_path(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<AgentsSetExecutablePathParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let path_fits = params
        .path
        .as_deref()
        .is_none_or(|path| ExecutablePin::new(Path::new(path)).is_some());
    let agent = AgentId::parse(&params.agent);
    let (true, true, Some(agent)) = (request_id_fits(&params.request_id), path_fits, agent) else {
        return failure(&frame.id, "invalid_request");
    };
    let runtimes = state.agents.runtimes.0.clone();
    let Some(sources) = state.agents.launch_sources.clone() else {
        return if runtimes.status(agent).state == RuntimeState::Managed {
            failure(&frame.id, RuntimeCommandRefusal::Managed.code())
        } else {
            failure(&frame.id, "conversations_not_configured")
        };
    };
    let caller = LaunchSourceCaller::of(state, session);
    let asked = params.path;
    let request_id = params.request_id;
    let catalog = state.agents.gateway_catalog.clone();
    let answered = tokio::task::spawn_blocking(move || {
        let change = |pin| LaunchSourceChange {
            agent,
            setting: LaunchSourceSetting::Pin(pin),
            asked: asked.clone(),
            request_id: request_id.clone(),
            organization_id: caller.organization_id.clone(),
            principal_id: caller.principal_id.clone(),
            surface_id: caller.surface_id.clone(),
            caller_kind: caller.caller_kind.clone(),
        };
        pin_executable(
            runtimes.as_ref(),
            sources.as_ref(),
            agent,
            asked.as_deref(),
            change,
        )
        .map(|answer| (answer, catalog.wire()))
    })
    .await;
    match answered {
        Ok(Ok((answer, wire))) => success(
            &frame.id,
            &AgentsSetExecutablePathResult {
                status: wire_status(&answer.status),
                snapshot_id: wire.snapshot_id,
                gateway_epoch: wire.gateway_epoch,
            },
        ),
        Ok(Err(PinRefusal::Invalid(reason))) => failure_with_details(
            &frame.id,
            "agent_executable_invalid",
            json!({ "reason": wire_reason(reason) }),
        ),
        Ok(Err(PinRefusal::Managed)) => failure(&frame.id, RuntimeCommandRefusal::Managed.code()),
        Ok(Err(PinRefusal::Unrepresentable)) => failure(&frame.id, "invalid_request"),
        Ok(Err(PinRefusal::Stored(PinStoreFailure::RequestReused))) => {
            failure(&frame.id, "request_reused")
        }
        Ok(Err(PinRefusal::Stored(PinStoreFailure::Storage))) => {
            failure(&frame.id, "agent_runtime_storage_failed")
        }
        Ok(Err(PinRefusal::Stored(PinStoreFailure::Audit))) => {
            failure(&frame.id, "agent_runtime_audit_failed")
        }
        Ok(Err(PinRefusal::Unavailable)) | Err(_) => {
            failure(&frame.id, RuntimeCommandRefusal::Unavailable.code())
        }
    }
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
